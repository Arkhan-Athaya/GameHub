mod community;

use std::{process::Stdio, time::Duration};

use axum::{
    extract::{FromRequest, Path, Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::post,
    Form, Json, Router,
};
use serde::Deserialize;
use serde_json::Value;
use tokio::process::Command;

use crate::db::{audit, points};
use crate::{
    auth,
    models::{App, Error, Result, Role},
};

pub fn routes() -> Router<App> {
    Router::new()
        .merge(community::routes())
        .route("/api/member/surveys/:id", post(answer))
        .route("/api/member/redeem/:id", post(redeem))
        .route("/api/member/rewards/:id", post(redeem))
        .route("/api/member/giveaways/:id", post(join))
        .route("/api/gm/entries/:id", post(decide))
        .route("/api/gm/giveaways", post(create_giveaway))
        .route("/api/gm/keys", post(add_stock))
        .route("/api/admin/promotions", post(publish))
        .route("/api/admin/surveys", post(save_survey))
        .route("/api/admin/surveys/:id", post(toggle_survey))
        .route("/api/internal/sync-oop", post(sync_logic))
        .route("/api/internal/sync-logic", post(sync_logic))
}

#[derive(Deserialize)]
struct Token {
    csrf: String,
}

#[derive(Deserialize)]
struct Answer {
    csrf: String,
    answer: String,
}

async fn answer(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Answer>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    let answer = field(&form.answer, 3, 1500)?;
    let mut tx = app.db.begin().await?;
    let revision: Option<(i64, String)> =
        sqlx::query_as("SELECT points,title FROM surveys WHERE id=? AND active=1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (awarded, title) =
        revision.ok_or_else(|| Error::conflict("Survei sedang dinonaktifkan."))?;
    let inserted = sqlx::query(
        "INSERT IGNORE INTO survey_answers(survey_id,user_id,answer,awarded,submitted_at)
        VALUES(?,?,?,?,UNIX_TIMESTAMP())",
    )
    .bind(id)
    .bind(user.id)
    .bind(answer)
    .bind(awarded)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::conflict("Survei sudah dijawab."));
    }
    points(&mut tx, user.id, awarded, &title).await?;
    audit(
        &mut tx,
        user.id,
        "Survei selesai",
        &format!("Survei #{id} · +{awarded} PTS"),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/member/surveys?notice=survey"))
}

async fn redeem(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    let mut tx = app.db.begin().await?;
    let reward: Option<(String, i64)> =
        sqlx::query_as("SELECT title,cost FROM rewards WHERE id=? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (title, cost) = reward.ok_or_else(|| Error::missing("Hadiah tidak tersedia."))?;
    let owned: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM key_inventory WHERE reward_id=? AND owner_id=?")
            .bind(id)
            .bind(user.id)
            .fetch_one(&mut *tx)
            .await?;
    if owned > 0 {
        return Err(Error::conflict("Hadiah sudah ada di brankas."));
    }
    let available: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM key_inventory WHERE reward_id=? AND status='AVAILABLE' AND demo=?
        ORDER BY id LIMIT 1 FOR UPDATE",
    )
    .bind(id)
    .bind(user.is_demo)
    .fetch_optional(&mut *tx)
    .await?;
    let key = available.ok_or_else(|| Error::conflict("Stok habis."))?;
    points(&mut tx, user.id, -cost, &format!("Klaim {title}")).await?;
    sqlx::query("UPDATE key_inventory SET owner_id=?,assigned_at=UNIX_TIMESTAMP(),status='CLAIMED' WHERE id=?")
        .bind(user.id).bind(key).execute(&mut *tx).await?;
    audit(
        &mut tx,
        user.id,
        "Redeem key",
        &format!("{title} · -{cost} PTS"),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/member/vault?notice=redeem"))
}

async fn join(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    let mut tx = app.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT IGNORE INTO giveaway_entries(giveaway_id,user_id)
        SELECT id,? FROM giveaways WHERE id=? AND closes_at>UNIX_TIMESTAMP()",
    )
    .bind(user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::conflict(
            "Pendaftaran sudah tercatat atau undian telah ditutup.",
        ));
    }
    let (name, cost): (String, i64) = sqlx::query_as("SELECT title,cost FROM giveaways WHERE id=?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if cost > 0 {
        points(&mut tx, user.id, -cost, &name).await?;
    }
    audit(
        &mut tx,
        user.id,
        "Daftar giveaway",
        &format!("Giveaway #{id}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/member/giveaways?notice=join"))
}

#[derive(Deserialize)]
struct GiveawayForm {
    csrf: String,
    title: String,
    description: String,
    days: i64,
}

async fn create_giveaway(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<GiveawayForm>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let title = field(&form.title, 2, 100)?;
    let description = field(&form.description, 5, 1000)?;
    if !(1..=60).contains(&form.days) {
        return Err(Error::bad("Durasi giveaway harus 1–60 hari."));
    }
    let mut tx = app.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT IGNORE INTO giveaways(title,description,closes_at) VALUES(?,?,UNIX_TIMESTAMP()+?)",
    )
    .bind(title)
    .bind(description)
    .bind(form.days * 86_400)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::conflict("Judul giveaway sudah dipakai."));
    }
    audit(&mut tx, gm.id, "Terbitkan giveaway", title).await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm?notice=giveaway"))
}

#[derive(Deserialize)]
struct Decision {
    csrf: String,
    decision: String,
}

async fn decide(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Decision>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let (decision, label) = match form.decision.as_str() {
        "approve" => ("approved", "Pendaftaran disetujui"),
        "reject" => ("rejected", "Pendaftaran ditolak"),
        _ => return Err(Error::bad("Keputusan tidak valid.")),
    };
    let mut tx = app.db.begin().await?;
    let changed = sqlx::query(
        "UPDATE giveaway_entries SET status=?,decided_by=?,decided_at=UNIX_TIMESTAMP()
        WHERE id=? AND status='pending'",
    )
    .bind(decision)
    .bind(gm.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() != 1 {
        return Err(Error::conflict(
            "Pendaftaran sudah diproses atau tidak ditemukan.",
        ));
    }
    audit(&mut tx, gm.id, label, &format!("Pendaftaran #{id}")).await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm?notice=decision"))
}

#[derive(Deserialize)]
struct Stock {
    csrf: String,
    reward_id: i64,
    code: String,
}

async fn add_stock(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Stock>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let mut codes = std::collections::BTreeSet::new();
    for line in form.code.lines().filter(|line| !line.trim().is_empty()) {
        let code = field(line, 5, 128)?;
        if !code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(Error::bad(
                "Serial harus berisi huruf, angka, atau tanda hubung.",
            ));
        }
        if !codes.insert(code.to_ascii_uppercase()) {
            return Err(Error::bad("Daftar berisi serial yang sama."));
        }
        if codes.len() > 100 {
            return Err(Error::bad("Masukkan maksimal 100 serial sekali kirim."));
        }
    }
    if codes.is_empty() {
        return Err(Error::bad("Masukkan minimal satu serial."));
    }
    let mut tx = app.db.begin().await?;
    for code in codes {
        let inserted = sqlx::query(
            "INSERT IGNORE INTO key_inventory(reward_id,code,demo) SELECT id,?,? FROM rewards WHERE id=?")
            .bind(code).bind(gm.is_demo).bind(form.reward_id).execute(&mut *tx).await?;
        if inserted.rows_affected() != 1 {
            return Err(Error::conflict(
                "Serial sudah tercatat atau hadiah tidak ditemukan.",
            ));
        }
    }
    audit(
        &mut tx,
        gm.id,
        "Tambah stok",
        &format!("Hadiah #{}", form.reward_id),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm/stock?notice=stock"))
}

#[derive(Deserialize)]
struct Promo {
    csrf: String,
    title: String,
    platform: String,
    genre: String,
    description: String,
    price: i64,
    ram: i64,
    vram: i64,
    cores: i64,
    storage: i64,
    days: i64,
    #[serde(default)]
    catalog_only: bool,
    game_id: Option<i64>,
}

async fn publish(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Promo>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let title = field(&form.title, 2, 100)?;
    let genre = field(&form.genre, 2, 60)?;
    let description = field(&form.description, 5, 1200)?;
    if !matches!(form.platform.as_str(), "Epic Games" | "Steam" | "GOG")
        || (!form.catalog_only && !(1..=60).contains(&form.days))
        || !(0..=10_000_000).contains(&form.price)
        || !(0..=512).contains(&form.ram)
        || !(0..=128).contains(&form.vram)
        || !(0..=128).contains(&form.cores)
        || !(0..=4096).contains(&form.storage)
    {
        return Err(Error::bad(
            "Platform, durasi, harga, atau spesifikasi promo tidak valid.",
        ));
    }
    let mut tx = app.db.begin().await?;
    if let Some(id) = form.game_id.filter(|_| form.catalog_only) {
        let updated = sqlx::query("UPDATE games SET title=?,platform=?,genre=?,description=?,price=?,ram=?,vram=?,cores=?,storage=? WHERE id=?")
            .bind(title).bind(&form.platform).bind(genre).bind(description).bind(form.price).bind(form.ram)
            .bind(form.vram).bind(form.cores).bind(form.storage).bind(id).execute(&mut *tx).await?;
        if updated.rows_affected() == 0 {
            let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM games WHERE id=?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
            if found == 0 {
                return Err(Error::missing("Game tidak ditemukan."));
            }
        }
        audit(&mut tx, admin.id, "Sunting katalog", title).await?;
        tx.commit().await?;
        return Ok(Redirect::to("/admin/catalog"));
    }
    let saved = sqlx::query(
        "INSERT INTO games(title,platform,genre,description,price,ram,vram,cores,storage)
        VALUES (?,?,?,?,?,?,?,?,?) ON DUPLICATE KEY UPDATE id=LAST_INSERT_ID(id),genre=VALUES(genre),
        description=VALUES(description),price=VALUES(price),ram=VALUES(ram),vram=VALUES(vram),
        cores=VALUES(cores),storage=VALUES(storage)",
    )
    .bind(title)
    .bind(&form.platform)
    .bind(genre)
    .bind(description)
    .bind(form.price)
    .bind(form.ram)
    .bind(form.vram)
    .bind(form.cores)
    .bind(form.storage)
    .execute(&mut *tx).await?;
    let id = i64::try_from(saved.last_insert_id()).map_err(|_| Error::internal())?;
    if form.catalog_only {
        audit(&mut tx, admin.id, "Sunting katalog", title).await?;
        tx.commit().await?;
        return Ok(Redirect::to("/admin/catalog"));
    }
    sqlx::query(
        "UPDATE promotions SET expires_at=UNIX_TIMESTAMP() WHERE game_id=? AND expires_at>UNIX_TIMESTAMP()",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO promotions(game_id,expires_at,author_id,published_at) VALUES (?,UNIX_TIMESTAMP()+?,?,UNIX_TIMESTAMP())")
        .bind(id)
        .bind(form.days * 86_400)
        .bind(admin.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO notifications(game_id,title,body,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())",
    )
    .bind(id)
    .bind("Info game gratis")
    .bind(format!("{title} sedang gratis di {}.", form.platform))
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, admin.id, "Broadcast promo", title).await?;
    tx.commit().await?;
    Ok(Redirect::to("/admin?notice=promo"))
}

#[derive(Deserialize)]
struct SurveyForm {
    csrf: String,
    id: Option<i64>,
    sponsor: String,
    title: String,
    question: String,
    points: i64,
}

async fn save_survey(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<SurveyForm>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let sponsor = field(&form.sponsor, 2, 100)?;
    let title = field(&form.title, 2, 120)?;
    let question = field(&form.question, 5, 500)?;
    if !(1..=10000).contains(&form.points) {
        return Err(Error::bad("Poin survei harus antara 1 dan 10.000."));
    }
    let mut tx = app.db.begin().await?;
    if let Some(id) = form.id {
        let changed =
            sqlx::query("UPDATE surveys SET sponsor=?,title=?,question=?,points=? WHERE id=?")
                .bind(sponsor)
                .bind(title)
                .bind(question)
                .bind(form.points)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        if changed.rows_affected() != 1 {
            return Err(Error::missing("Survei tidak ditemukan."));
        }
    } else {
        sqlx::query("INSERT INTO surveys(sponsor,title,question,points) VALUES (?,?,?,?)")
            .bind(sponsor)
            .bind(title)
            .bind(question)
            .bind(form.points)
            .execute(&mut *tx)
            .await?;
    }
    audit(&mut tx, admin.id, "Simpan survei", title).await?;
    tx.commit().await?;
    Ok(Redirect::to("/admin/surveys?notice=saved"))
}

#[derive(Deserialize)]
struct SurveyStatus {
    csrf: String,
    active: i64,
}

async fn toggle_survey(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<SurveyStatus>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    if !matches!(form.active, 0 | 1) {
        return Err(Error::bad("Status survei tidak valid."));
    }
    let mut tx = app.db.begin().await?;
    let title: String = sqlx::query_scalar("SELECT title FROM surveys WHERE id=? FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| Error::missing("Survei tidak ditemukan."))?;
    sqlx::query("UPDATE surveys SET active=? WHERE id=?")
        .bind(form.active)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let action = if form.active == 1 {
        "Aktifkan survei"
    } else {
        "Nonaktifkan survei"
    };
    audit(&mut tx, admin.id, action, &title).await?;
    tx.commit().await?;
    Ok(Redirect::to("/admin/surveys?notice=saved"))
}

#[derive(Deserialize)]
struct BridgeForm {
    csrf: String,
    member_id: Option<i64>,
}

async fn sync_logic(State(app): State<App>, request: Request) -> Result<Response> {
    auth::require(&app, request.headers(), Role::Admin).await?;
    let (programmatic, member_id) = if let Some(token) = request.headers().get("x-gamehub-csrf") {
        auth::check_csrf(&app, token.to_str().unwrap_or(""))?;
        (true, None)
    } else {
        let Form(form) = Form::<BridgeForm>::from_request(request, &app)
            .await
            .map_err(|_| Error::bad("Formulir sinkronisasi tidak valid."))?;
        auth::check_csrf(&app, &form.csrf)?;
        (false, form.member_id)
    };
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/python_logic/gamehub_logic.py");
    let interpreter = std::env::var("GAMEHUB_PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    });
    let mut command = Command::new(interpreter);
    command
        .arg(script)
        .arg("--json")
        .env("DATABASE_URL", &app.database_url)
        .env("PYTHONIOENCODING", "utf-8");
    if let Some(id) = member_id {
        command.arg("--member-id").arg(id.to_string());
    }
    let output = tokio::time::timeout(
        Duration::from_secs(8),
        command.stdin(Stdio::null()).kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| Error(StatusCode::GATEWAY_TIMEOUT, "Python melebihi batas waktu."))?
    .map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Python 3 tidak dapat dijalankan.",
        )
    })?;
    if !output.status.success() {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Python Logic gagal terhubung. Periksa PyMySQL dan konfigurasi MySQL.",
        ));
    }
    let report: Value = serde_json::from_slice(&output.stdout).map_err(|_| Error::internal())?;
    sqlx::query(
        "INSERT INTO logic_sync(id,payload,synced_at) VALUES(1,?,UNIX_TIMESTAMP())
        ON DUPLICATE KEY UPDATE payload=VALUES(payload),synced_at=VALUES(synced_at)",
    )
    .bind(report.to_string())
    .execute(&app.db)
    .await?;
    Ok(if programmatic {
        Json(report).into_response()
    } else {
        Redirect::to("/admin/bridge").into_response()
    })
}

pub(crate) fn field(value: &str, min: usize, max: usize) -> Result<&str> {
    let value = value.trim();
    if !(min..=max).contains(&value.chars().count()) || value.contains('\0') {
        return Err(Error::bad("Panjang atau isi salah satu kolom tidak valid."));
    }
    Ok(value)
}
