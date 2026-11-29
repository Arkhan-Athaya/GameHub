use std::{path::Path, time::Duration};

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
    Connection, SqliteConnection, SqlitePool,
};

use crate::models::{Error, Game, Result};

pub async fn open(path: &Path, demo: bool) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    // A separate startup connection lets the legacy table be rebuilt before serving requests.
    let mut setup = SqliteConnection::connect_with(&options.clone().foreign_keys(false)).await?;
    let mut tx = setup.begin_with("BEGIN IMMEDIATE").await?;
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *tx)
        .await?;
    let existing: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='users')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if version > 1 {
        return Err(Error::conflict(
            "Versi database lebih baru dari aplikasi ini.",
        ));
    }
    if version == 0 && existing {
        sqlx::raw_sql(ACCOUNT_MIGRATION).execute(&mut *tx).await?;
    }
    sqlx::raw_sql(SCHEMA).execute(&mut *tx).await?;
    if !existing {
        sqlx::raw_sql(STARTER_CATALOG).execute(&mut *tx).await?;
        if demo {
            sqlx::raw_sql(DEMO_SEED).execute(&mut *tx).await?;
        }
    }
    sqlx::query("DELETE FROM sessions WHERE expires_at <= unixepoch()")
        .execute(&mut *tx)
        .await?;
    if sqlx::query("PRAGMA foreign_key_check")
        .fetch_optional(&mut *tx)
        .await?
        .is_some()
    {
        return Err(Error::internal());
    }
    sqlx::query("PRAGMA user_version=1")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    setup.close().await?;
    Ok(SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?)
}

const ACCOUNT_MIGRATION: &str = r#"
CREATE TABLE users_new (
    id INTEGER PRIMARY KEY, handle TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL CHECK(role IN ('guest','member','gm','admin')),
    points INTEGER NOT NULL DEFAULT 0 CHECK(points >= 0),
    password_hash TEXT
);
INSERT INTO users_new(id,handle,role,points) SELECT id,handle,role,points FROM users;
DELETE FROM sessions;
DROP TABLE users;
ALTER TABLE users_new RENAME TO users;
"#;

const CATALOG: &str = "SELECT g.*, p.expires_at FROM games g LEFT JOIN promotions p ON p.id = (
    SELECT id FROM promotions WHERE game_id=g.id AND expires_at>unixepoch() ORDER BY id DESC LIMIT 1
)";

pub async fn games(db: &SqlitePool, query: &str, platform: &str) -> Result<Vec<Game>> {
    let statement = format!(
        "{CATALOG}
        WHERE (?='' OR g.platform=?) AND instr(lower(g.title || ' ' || g.genre), lower(?)) > 0
        ORDER BY (p.id IS NULL), p.id DESC, g.id"
    );
    Ok(sqlx::query_as(&statement)
        .bind(platform)
        .bind(platform)
        .bind(query)
        .fetch_all(db)
        .await?)
}

pub async fn game(db: &SqlitePool, id: i64) -> Result<Game> {
    let statement = format!("{CATALOG} WHERE g.id=?");
    sqlx::query_as(&statement)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::missing("Game tidak ditemukan."))
}

pub async fn featured(db: &SqlitePool) -> Result<Option<Game>> {
    let statement = format!("{CATALOG} WHERE p.id IS NOT NULL ORDER BY p.id DESC LIMIT 1");
    Ok(sqlx::query_as(&statement).fetch_optional(db).await?)
}

pub async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    actor: i64,
    action: &str,
    subject: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO audit(actor_id,action,subject) VALUES (?,?,?)")
        .bind(actor)
        .bind(action)
        .bind(subject)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY, handle TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL CHECK(role IN ('guest','member','gm','admin')),
    points INTEGER NOT NULL DEFAULT 0 CHECK(points >= 0),
    password_hash TEXT
);
CREATE TABLE IF NOT EXISTS sessions (
    token TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id),
    expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY, title TEXT NOT NULL, platform TEXT NOT NULL CHECK(platform IN ('Epic','Steam','GOG')),
    genre TEXT NOT NULL, description TEXT NOT NULL, art TEXT NOT NULL DEFAULT '',
    price INTEGER NOT NULL CHECK(price >= 0), ram INTEGER NOT NULL CHECK(ram > 0),
    vram INTEGER NOT NULL CHECK(vram >= 0), cores INTEGER NOT NULL CHECK(cores > 0),
    storage INTEGER NOT NULL CHECK(storage > 0), UNIQUE(title, platform)
);
CREATE TABLE IF NOT EXISTS promotions (
    id INTEGER PRIMARY KEY, game_id INTEGER NOT NULL REFERENCES games(id),
    expires_at INTEGER NOT NULL, published_at INTEGER NOT NULL DEFAULT (unixepoch()),
    author_id INTEGER REFERENCES users(id)
);
CREATE INDEX IF NOT EXISTS promotions_game ON promotions(game_id, id DESC);
CREATE TABLE IF NOT EXISTS surveys (
    id INTEGER PRIMARY KEY, sponsor TEXT NOT NULL, title TEXT NOT NULL, question TEXT NOT NULL,
    points INTEGER NOT NULL CHECK(points BETWEEN 1 AND 10000),
    active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
);
CREATE TABLE IF NOT EXISTS survey_answers (
    survey_id INTEGER NOT NULL REFERENCES surveys(id), user_id INTEGER NOT NULL REFERENCES users(id),
    answer TEXT NOT NULL, awarded INTEGER NOT NULL, submitted_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY(survey_id, user_id)
);
CREATE TABLE IF NOT EXISTS rewards (
    id INTEGER PRIMARY KEY, title TEXT NOT NULL UNIQUE,
    platform TEXT NOT NULL, cost INTEGER NOT NULL CHECK(cost > 0)
);
CREATE TABLE IF NOT EXISTS serial_keys (
    id INTEGER PRIMARY KEY, reward_id INTEGER NOT NULL REFERENCES rewards(id),
    code TEXT NOT NULL UNIQUE, owner_id INTEGER REFERENCES users(id),
    assigned_at INTEGER, UNIQUE (owner_id, reward_id)
);
CREATE INDEX IF NOT EXISTS serial_stock ON serial_keys(reward_id, owner_id);
CREATE TABLE IF NOT EXISTS giveaways (
    id INTEGER PRIMARY KEY, title TEXT NOT NULL UNIQUE, description TEXT NOT NULL,
    closes_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS giveaway_entries (
    id INTEGER PRIMARY KEY, giveaway_id INTEGER NOT NULL REFERENCES giveaways(id),
    user_id INTEGER NOT NULL REFERENCES users(id),
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
    decided_by INTEGER REFERENCES users(id), decided_at INTEGER, UNIQUE(giveaway_id, user_id)
);
CREATE TABLE IF NOT EXISTS audit (
    id INTEGER PRIMARY KEY, actor_id INTEGER NOT NULL REFERENCES users(id),
    action TEXT NOT NULL, subject TEXT NOT NULL, created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE TABLE IF NOT EXISTS oop_sync (
    id INTEGER PRIMARY KEY CHECK(id = 1), payload TEXT NOT NULL, synced_at INTEGER NOT NULL
);
"#;

const STARTER_CATALOG: &str = r#"
INSERT INTO games(id,title,platform,genre,description,art,price,ram,vram,cores,storage) VALUES
    (1,'Control Ultimate Edition','Epic','Action / Sci-Fi','Selidiki Federal Bureau of Control sebagai Jesse Faden dan kuasai kemampuan telekinesis.','control',359000,8,2,4,42),
    (2,'Death Stranding','Epic','Adventure','Hubungkan kembali permukiman yang terisolasi sambil mengantar kargo melintasi bentang alam berbahaya.','death-stranding',399000,8,3,4,80),
    (3,'GTA V','Steam','Action / Open World','Di Grand Theft Auto V, jelajahi Los Santos bersama Michael, Franklin, dan Trevor. Perkiraan di bawah memakai profil GTA V Legacy.','gta',299000,8,2,4,120),
    (4,'Cyberpunk 2077','GOG','Action RPG','Jelajahi Night City sebagai V. Spesifikasi menggunakan profil dasar setelah pembaruan 2.0.','cyberpunk',759000,12,6,6,70),
    (5,'Stardew Valley','Steam','Simulasi / RPG','Bangun kebun, jelajahi tambang, dan kenali warga Pelican Town.','stardew',115000,4,1,2,1),
    (6,'Hades II','Steam','Roguelike','Turun ke Dunia Bawah sebagai Melinoë dan gunakan sihir untuk melawan Titan Waktu.','hades',245000,8,2,2,10);
INSERT INTO rewards(id,title,platform,cost) VALUES
    (1,'Cyberpunk 2077 DLC · Phantom Liberty','GOG',450),
    (2,'VALORANT Skin · Kartu hadiah demo','Riot',300);
"#;

const DEMO_SEED: &str = r#"
INSERT INTO users(id, handle, role, points) VALUES
    (1, '@guest_demo', 'guest', 0), (2, '@rizky_fps', 'member', 1250),
    (3, '@gm_hana', 'gm', 0), (4, '@admin_bima', 'admin', 0);
INSERT INTO promotions(game_id,expires_at) VALUES (1,unixepoch()+604800);
INSERT INTO surveys(id,sponsor,title,question,points) VALUES
    (1,'LogiGear Indonesia','Survei Peripheral Gaming','Perangkat apa yang paling ingin kamu tingkatkan, dan mengapa?',150),
    (2,'Nusantara Fiber','Survei Koneksi Gaming','Masalah koneksi apa yang paling sering kamu alami saat bermain?',200);
INSERT INTO serial_keys(reward_id,code) VALUES
    (1,'DEMO-CP77-PL01'),(1,'DEMO-CP77-PL02'),(1,'DEMO-CP77-PL03'),
    (2,'DEMO-VALO-S001'),(2,'DEMO-VALO-S002');
INSERT INTO giveaways(id,title,description,closes_at) VALUES
    (1,'Undian Steam Key Mingguan','Daftar untuk mengikuti undian komunitas. Game Master memeriksa pendaftaran sebelum peserta masuk undian.',unixepoch()+259200),
    (2,'Giveaway Indie Weekend','Undian akhir pekan untuk penggemar game indie. Satu pendaftaran per akun.',unixepoch()+432000);
"#;
