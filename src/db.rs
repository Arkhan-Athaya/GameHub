use std::str::FromStr;

use sqlx::{
    mysql::{MySqlConnectOptions, MySqlPoolOptions},
    Connection, MySql, MySqlConnection, MySqlPool, Transaction,
};

use crate::models::{Error, Game, Result};

pub const DEFAULT_DATABASE_URL: &str = "mysql://root:@127.0.0.1:3306/gamehub_db";
pub const DEMO_DATABASE_URL: &str = "mysql://root:@127.0.0.1:3306/gamehub_demo";

pub async fn open(url: &str, demo: bool) -> Result<MySqlPool> {
    let options = MySqlConnectOptions::from_str(url)?;
    let database = options.get_database().unwrap_or("gamehub_db");
    if database.is_empty()
        || !database
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(Error::bad(
            "Nama database hanya boleh berisi huruf, angka, dan garis bawah.",
        ));
    }
    let (server, _) = url
        .rsplit_once('/')
        .ok_or_else(|| Error::bad("DATABASE_URL tidak valid."))?;
    let server_options = MySqlConnectOptions::from_str(&format!("{server}/"))?;
    let mut setup = MySqlConnection::connect_with(&server_options).await.map_err(|error| {
        match &error {
            sqlx::Error::Io(_) => {
                eprintln!("MySQL tidak dapat dihubungi di {}:{}.", server_options.get_host(), server_options.get_port());
                Error::bad("Jalankan python3 setup.py untuk menyalakan MySQL lokal. Di Windows gunakan py -3 setup.py. Jika MySQL sudah dinyalakan, cek port di DATABASE_URL.")
            }
            sqlx::Error::Database(error) if error.code().as_deref() == Some("28000") || error.code().as_deref() == Some("1045") => {
                Error::bad("MySQL menolak login. Sesuaikan username dan kata sandi di DATABASE_URL.")
            }
            _ => error.into(),
        }
    })?;
    sqlx::query(&format!("CREATE DATABASE IF NOT EXISTS `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"))
        .execute(&mut setup).await?;
    setup.close().await?;
    let db = MySqlPoolOptions::new()
        .max_connections(8)
        .connect_with(options.clone().database(database))
        .await?;

    let mut setup = db.acquire().await?;
    let lock = format!("gamehub-init-{database}");
    let obtained: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK(?, 15)")
        .bind(&lock)
        .fetch_one(&mut *setup)
        .await?;
    if obtained != Some(1) {
        return Err(Error::conflict("Inisialisasi database masih berlangsung."));
    }
    let result = initialize(&mut setup, demo).await;
    let release = sqlx::query("DO RELEASE_LOCK(?)")
        .bind(lock)
        .execute(&mut *setup)
        .await;
    result?;
    release?;
    drop(setup);
    Ok(db)
}

async fn initialize(db: &mut MySqlConnection, demo: bool) -> Result<()> {
    sqlx::raw_sql(SCHEMA).execute(&mut *db).await?;
    let mut tx = db.begin().await?;
    let seeded: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE name='figma-catalog-v1'")
            .fetch_one(&mut *tx)
            .await?;
    if seeded == 0 {
        sqlx::raw_sql(CATALOG_SEED).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO settings(name) VALUES ('figma-catalog-v1')")
            .execute(&mut *tx)
            .await?;
    }
    let seeded: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM settings WHERE name='figma-demo-v1'")
            .fetch_one(&mut *tx)
            .await?;
    if demo && seeded == 0 {
        sqlx::raw_sql(DEMO_SEED).execute(&mut *tx).await?;
        for (reward, count) in [(1_i64, 14), (2, 22), (3, 3), (4, 25)] {
            for slot in 1..=count {
                sqlx::query("INSERT INTO key_inventory(reward_id,code,demo) VALUES(?,?,1)")
                    .bind(reward)
                    .bind(format!("DEMO-{reward:02}-{slot:04}"))
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query("INSERT INTO settings(name) VALUES ('figma-demo-v1')")
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM sessions WHERE expires_at <= UNIX_TIMESTAMP()")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

const CATALOG: &str = "SELECT g.id,g.title,g.platform,g.genre,g.description,g.art,g.ram,g.vram,g.cores,g.storage,g.normal_price,
    CASE WHEN d.ends_at<=UNIX_TIMESTAMP() THEN COALESCE(g.normal_price,g.price) ELSE g.price END AS price,
    CASE WHEN d.ends_at<=UNIX_TIMESTAMP() THEN 'Normal' ELSE g.promo_label END AS promo_label,p.expires_at,
    EXISTS(SELECT 1 FROM game_images i WHERE i.game_id=g.id) AS uploaded_art
    FROM games g LEFT JOIN game_discount_deadlines d ON d.game_id=g.id LEFT JOIN promotions p ON p.id = (
    SELECT id FROM promotions WHERE game_id=g.id AND expires_at>UNIX_TIMESTAMP() ORDER BY id DESC LIMIT 1
)";

pub async fn games(db: &MySqlPool, query: &str, platform: &str) -> Result<Vec<Game>> {
    let statement = format!(
        "{CATALOG} WHERE (?='' OR g.platform=?) AND LOCATE(LOWER(?), LOWER(CONCAT(g.title,' ',g.genre))) > 0
        ORDER BY FIELD(g.id,4,1,5,6)=0, FIELD(g.id,4,1,5,6), g.id"
    );
    Ok(sqlx::query_as(&statement)
        .bind(platform)
        .bind(platform)
        .bind(query)
        .fetch_all(db)
        .await?)
}

pub async fn game(db: &MySqlPool, id: i64) -> Result<Game> {
    sqlx::query_as(&format!("{CATALOG} WHERE g.id=?"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::missing("Game tidak ditemukan."))
}

pub async fn featured(db: &MySqlPool) -> Result<Option<Game>> {
    Ok(sqlx::query_as(&format!(
        "{CATALOG}
        ORDER BY CASE WHEN p.author_id IS NOT NULL THEN 0 WHEN g.id=4 THEN 1 ELSE 2 END,
        p.id DESC LIMIT 1"
    ))
    .fetch_optional(db)
    .await?)
}

pub async fn audit(
    tx: &mut Transaction<'_, MySql>,
    actor: i64,
    action: &str,
    subject: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit(actor_id,action,subject,created_at) VALUES (?,?,?,UNIX_TIMESTAMP())",
    )
    .bind(actor)
    .bind(action)
    .bind(subject)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn points(
    tx: &mut Transaction<'_, MySql>,
    user: i64,
    amount: i64,
    activity: &str,
) -> Result<()> {
    let updated = sqlx::query("UPDATE users SET points=points+? WHERE id=? AND points+?>=0")
        .bind(amount)
        .bind(user)
        .bind(amount)
        .execute(&mut **tx)
        .await?;
    if updated.rows_affected() != 1 {
        return Err(Error::conflict("Saldo poin belum cukup."));
    }
    sqlx::query("INSERT INTO point_transactions(user_id,amount,activity,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())")
        .bind(user).bind(amount).bind(activity).execute(&mut **tx).await?;
    Ok(())
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (name VARCHAR(100) PRIMARY KEY) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS users (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, handle VARCHAR(64) NOT NULL UNIQUE,
    role VARCHAR(12) NOT NULL, points BIGINT NOT NULL DEFAULT 0 CHECK(points >= 0),
    password_hash VARCHAR(255), reset_hash VARCHAR(255)
) ENGINE=InnoDB AUTO_INCREMENT=100;
CREATE TABLE IF NOT EXISTS user_preferences (
    user_id BIGINT PRIMARY KEY, display_name VARCHAR(64) NOT NULL DEFAULT '',
    bio VARCHAR(250) NOT NULL DEFAULT '', theme VARCHAR(12) NOT NULL DEFAULT 'dark',
    accent VARCHAR(12) NOT NULL DEFAULT 'cyan', motion BOOLEAN NOT NULL DEFAULT TRUE,
    FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS sessions (
    token CHAR(36) PRIMARY KEY, user_id BIGINT NOT NULL, expires_at BIGINT NOT NULL,
    FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS games (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, title VARCHAR(140) NOT NULL, platform VARCHAR(32) NOT NULL,
    genre VARCHAR(80) NOT NULL, description TEXT NOT NULL, art VARCHAR(40) NOT NULL DEFAULT '',
    price BIGINT NOT NULL DEFAULT 0, normal_price BIGINT, promo_label VARCHAR(24) NOT NULL DEFAULT 'Normal',
    ram BIGINT NOT NULL DEFAULT 0, vram BIGINT NOT NULL DEFAULT 0, cores BIGINT NOT NULL DEFAULT 0,
    storage BIGINT NOT NULL DEFAULT 0, UNIQUE(title,platform)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS game_images (
    game_id BIGINT PRIMARY KEY, content_type VARCHAR(24) NOT NULL, image_data MEDIUMBLOB NOT NULL,
    FOREIGN KEY(game_id) REFERENCES games(id) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS game_specs (
    game_id BIGINT NOT NULL, tier VARCHAR(16) NOT NULL, os VARCHAR(80) NOT NULL, cpu VARCHAR(100) NOT NULL,
    ram BIGINT NOT NULL, gpu VARCHAR(100) NOT NULL, storage BIGINT NOT NULL, storage_label VARCHAR(64) NOT NULL,
    directx VARCHAR(12) NOT NULL, PRIMARY KEY(game_id,tier), FOREIGN KEY(game_id) REFERENCES games(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS marketplace_prices (
    game_id BIGINT PRIMARY KEY, steam VARCHAR(40) NOT NULL, epic VARCHAR(40) NOT NULL,
    historical VARCHAR(40) NOT NULL, recommendation VARCHAR(40) NOT NULL,
    FOREIGN KEY(game_id) REFERENCES games(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS promotions (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, game_id BIGINT NOT NULL, expires_at BIGINT NOT NULL,
    published_at BIGINT NOT NULL, author_id BIGINT, KEY promotion_game(game_id,id),
    FOREIGN KEY(game_id) REFERENCES games(id), FOREIGN KEY(author_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS surveys (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, sponsor VARCHAR(120) NOT NULL, title VARCHAR(140) NOT NULL,
    question TEXT NOT NULL, points BIGINT NOT NULL, active BOOLEAN NOT NULL DEFAULT TRUE
) ENGINE=InnoDB AUTO_INCREMENT=100;
CREATE TABLE IF NOT EXISTS survey_answers (
    survey_id BIGINT NOT NULL, user_id BIGINT NOT NULL, answer TEXT NOT NULL,
    awarded BIGINT NOT NULL, submitted_at BIGINT NOT NULL, PRIMARY KEY(survey_id,user_id),
    FOREIGN KEY(survey_id) REFERENCES surveys(id), FOREIGN KEY(user_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS rewards (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, title VARCHAR(140) NOT NULL UNIQUE,
    platform VARCHAR(32) NOT NULL, cost BIGINT NOT NULL CHECK(cost>0)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS key_inventory (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, reward_id BIGINT NOT NULL, code VARCHAR(128) NOT NULL UNIQUE,
    owner_id BIGINT, assigned_at BIGINT, demo BOOLEAN NOT NULL DEFAULT FALSE,
    status VARCHAR(12) NOT NULL DEFAULT 'AVAILABLE', KEY stock(reward_id,status,demo,id),
    UNIQUE(owner_id,reward_id), FOREIGN KEY(reward_id) REFERENCES rewards(id), FOREIGN KEY(owner_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS giveaways (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, title VARCHAR(140) NOT NULL UNIQUE,
    description TEXT NOT NULL, closes_at BIGINT NOT NULL, cost BIGINT NOT NULL DEFAULT 0
) ENGINE=InnoDB AUTO_INCREMENT=100;
CREATE TABLE IF NOT EXISTS giveaway_entries (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, giveaway_id BIGINT NOT NULL, user_id BIGINT NOT NULL,
    status VARCHAR(12) NOT NULL DEFAULT 'pending', decided_by BIGINT, decided_at BIGINT,
    UNIQUE(giveaway_id,user_id), FOREIGN KEY(giveaway_id) REFERENCES giveaways(id),
    FOREIGN KEY(user_id) REFERENCES users(id), FOREIGN KEY(decided_by) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS giveaway_winners (
    giveaway_id BIGINT NOT NULL, demo BOOLEAN NOT NULL, user_id BIGINT NOT NULL,
    selected_at BIGINT NOT NULL, PRIMARY KEY(giveaway_id,demo),
    FOREIGN KEY(giveaway_id) REFERENCES giveaways(id), FOREIGN KEY(user_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS chat_presence (user_id BIGINT PRIMARY KEY, seen_at BIGINT NOT NULL,
 FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS notification_preferences (user_id BIGINT PRIMARY KEY, enabled BOOLEAN NOT NULL,
 FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS game_discount_deadlines (game_id BIGINT PRIMARY KEY, ends_at BIGINT NOT NULL,
 FOREIGN KEY(game_id) REFERENCES games(id) ON DELETE CASCADE) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS game_links (game_id BIGINT PRIMARY KEY, url VARCHAR(2048) NOT NULL,
 FOREIGN KEY(game_id) REFERENCES games(id) ON DELETE CASCADE) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS audit (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, actor_id BIGINT NOT NULL, action VARCHAR(140) NOT NULL,
    subject TEXT NOT NULL, created_at BIGINT NOT NULL, FOREIGN KEY(actor_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS logic_sync (
    id BIGINT PRIMARY KEY, payload LONGTEXT NOT NULL, synced_at BIGINT NOT NULL
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS point_transactions (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, user_id BIGINT NOT NULL, amount BIGINT NOT NULL,
    activity VARCHAR(200) NOT NULL, created_at BIGINT NOT NULL, FOREIGN KEY(user_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS notifications (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, user_id BIGINT, game_id BIGINT, title VARCHAR(160) NOT NULL,
    body TEXT NOT NULL, created_at BIGINT NOT NULL, FOREIGN KEY(user_id) REFERENCES users(id),
    FOREIGN KEY(game_id) REFERENCES games(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS marketplace_offers (
    source VARCHAR(24) NOT NULL, offer_key VARCHAR(160) NOT NULL, title VARCHAR(140) NOT NULL,
    url VARCHAR(512) NOT NULL, price VARCHAR(40) NOT NULL, original VARCHAR(40) NOT NULL,
    currency VARCHAR(8) NOT NULL, discount INT NOT NULL, ends_at BIGINT NOT NULL,
    seen_at BIGINT NOT NULL, active BOOLEAN NOT NULL DEFAULT TRUE, PRIMARY KEY(source,offer_key)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS marketplace_presentation (
    source VARCHAR(24) NOT NULL, offer_key VARCHAR(160) NOT NULL,
    idr BIGINT, original_idr BIGINT, cover VARCHAR(1024) NOT NULL, rate_date VARCHAR(16) NOT NULL,
    PRIMARY KEY(source,offer_key),
    FOREIGN KEY(source,offer_key) REFERENCES marketplace_offers(source,offer_key) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS marketplace_sync (
    source VARCHAR(24) PRIMARY KEY, attempted_at BIGINT NOT NULL, ok BOOLEAN NOT NULL, message VARCHAR(140) NOT NULL
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS marketplace_events (
    event_key CHAR(64) PRIMARY KEY, notification_id BIGINT,
    FOREIGN KEY(notification_id) REFERENCES notifications(id) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS notification_reads (
    user_id BIGINT NOT NULL, notification_id BIGINT NOT NULL, PRIMARY KEY(user_id,notification_id),
    FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE,
    FOREIGN KEY(notification_id) REFERENCES notifications(id) ON DELETE CASCADE
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS wishlist (
    user_id BIGINT NOT NULL, game_id BIGINT NOT NULL, PRIMARY KEY(user_id,game_id),
    FOREIGN KEY(user_id) REFERENCES users(id), FOREIGN KEY(game_id) REFERENCES games(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS chat (
    id BIGINT AUTO_INCREMENT PRIMARY KEY, user_id BIGINT NOT NULL, body TEXT NOT NULL,
    created_at BIGINT NOT NULL, hidden BOOLEAN NOT NULL DEFAULT FALSE, reported BOOLEAN NOT NULL DEFAULT FALSE,
    FOREIGN KEY(user_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS chat_channels (chat_id BIGINT PRIMARY KEY, channel VARCHAR(24) NOT NULL,
 FOREIGN KEY(chat_id) REFERENCES chat(id) ON DELETE CASCADE) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS sanctions (
    user_id BIGINT PRIMARY KEY, reason VARCHAR(250) NOT NULL, kind VARCHAR(12) NOT NULL,
    ends_at BIGINT, FOREIGN KEY(user_id) REFERENCES users(id)
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS traffic_daily (
    day DATE PRIMARY KEY, hits BIGINT NOT NULL DEFAULT 0
) ENGINE=InnoDB;
CREATE TABLE IF NOT EXISTS traffic (
    path VARCHAR(200) PRIMARY KEY, hits BIGINT NOT NULL DEFAULT 0
) ENGINE=InnoDB;
"#;

const CATALOG_SEED: &str = r#"
INSERT INTO games(id,title,platform,genre,description,art,price,normal_price,promo_label) VALUES
    (1,'Control Ultimate Edition','Epic Games','Action / Sci-Fi','Jesse Faden mengungkap misteri supernatural di markas FBC.','control',89000,350000,'-75%'),
    (2,'Death Stranding','Epic Games','Adventure','Antarkan pasokan melintasi lanskap luas sebagai Sam Porter Bridges.','death-stranding',550000,550000,'Normal'),
    (3,'GTA V','Epic Games','Action Adventure','Jelajahi dunia terbuka Los Santos bersama tiga karakter utama.','gta',450000,450000,'Normal'),
    (4,'Cyberpunk 2077','Steam','Action RPG','Jelajahi Night City sebagai V dalam RPG dunia terbuka futuristik.','cyberpunk',249500,759000,'-67%'),
    (5,'Stardew Valley','Steam','Simulation / RPG','Bangun kembali pertanian dan kenali penduduk desa.','stardew',115000,NULL,'Normal'),
    (6,'Hades II','Steam','Roguelike','Bermain sebagai Melinoë dalam petualangan roguelike dunia bawah.','hades',245000,NULL,'Normal'),
    (7,'Elden Ring','Steam','Action RPG','Jelajahi Lands Between dalam RPG aksi penuh misteri.','elden-ring',359400,599000,'-40%'),
    (8,'Celeste','Steam','Platformer / Indie','Bantu Madeline mendaki gunung dalam petualangan platformer pixel art.','celeste',0,NULL,'Stok Key');
UPDATE games SET ram=12,vram=6,storage=70 WHERE id=4;
INSERT INTO game_specs(game_id,tier,os,cpu,ram,gpu,storage,storage_label,directx) VALUES
    (4,'minimum','Windows 10 64-bit','Core i7-6700',12,'GTX 1060 6 GB',70,'70 GB SSD','12'),
    (4,'recommended','Windows 10 64-bit','Core i7-12700',16,'RTX 2060 Super',70,'70 GB SSD','12');
INSERT INTO marketplace_prices(game_id,steam,epic,historical,recommendation) VALUES
    (4,'Rp 249.500','Rp 759.000','Rp 249.500','Beli Steam'),
    (3,'Rp 450.000','Gratis','Gratis','Klaim'),
    (6,'Rp 245.000','—','Rp 196.000','Tunggu Diskon');
INSERT INTO rewards(id,title,platform,cost) VALUES
    (1,'Hades II','Steam Global',1250),(2,'Cyberpunk 2077','Steam',1250),
    (3,'Stardew Valley','Steam',750),(4,'Celeste','itch.io / Steam',500);
"#;

const DEMO_SEED: &str = r#"
INSERT INTO users(id,handle,role,points) VALUES
    (1,'@guest_demo','guest',0),(2,'@rizky_fps','member',1250),(3,'@gm_hana','gm',0),
    (4,'@admin_bima','admin',0),(5,'@budi_rpg','member',4850),(6,'@sinta_indie','member',3620),
    (7,'@user_jualan','member',0),(8,'@troll_nabar','member',0);
INSERT INTO chat(user_id,body,created_at,reported) VALUES (7,'Komentar Spam di Diskusi Rakit PC',UNIX_TIMESTAMP(),TRUE);
INSERT INTO sanctions(user_id,reason,kind,ends_at) VALUES
    (7,'Tautan Phishing di Komunitas','ban',NULL),(8,'Toksik di #umum Komunitas Chat','mute',UNIX_TIMESTAMP()+86400);
INSERT INTO promotions(game_id,expires_at,published_at) VALUES
    (3,UNIX_TIMESTAMP()+172800,UNIX_TIMESTAMP()),(2,UNIX_TIMESTAMP()+432000,UNIX_TIMESTAMP());
INSERT INTO surveys(id,sponsor,title,question,points) VALUES
    (1,'LogiGear Indonesia','Survei Kebiasaan Periferal PC','Misi: Riset Periferal PC Gamer',1250),
    (2,'Nusantara Cloud','Riset Koneksi Internet & Ping','Misi: Koneksi & Ping Server SEA',200);
INSERT INTO giveaways(id,title,description,closes_at,cost) VALUES
    (1,'25x Steam Key Indie Bundle','Gratis untuk member. GM akan mengundi pemenangnya.',UNIX_TIMESTAMP()+172800,0),
    (2,'3 Steam Key Celeste','Peluang menang lebih tinggi dengan menukar 50 poin hasil survei.',UNIX_TIMESTAMP()+172800,50);
INSERT INTO key_inventory(reward_id,code,owner_id,assigned_at,demo,status) VALUES
    (4,'GHUB-9921-DISCO-881A',2,1795827600,1,'CLAIMED');
INSERT INTO wishlist(user_id,game_id) VALUES (2,4),(2,6);
INSERT INTO notifications(user_id,game_id,title,body,created_at) VALUES
    (2,3,'Info game gratis','GTA V sedang gratis di Epic Games.',UNIX_TIMESTAMP()),
    (2,NULL,'Disetujui GM','@gm_hana menyetujui klaim Steam Key Celeste.',UNIX_TIMESTAMP());
INSERT INTO point_transactions(user_id,amount,activity,created_at) VALUES
    (2,1250,'Survei Kebiasaan Gaming PC (LogiGear)',1795831200),
    (2,-1250,'Klaim Hades II (diproses)',1795744800),
    (2,-500,'Klaim Celeste (disetujui)',1795572000);
"#;
