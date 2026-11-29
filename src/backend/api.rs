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

use super::db::audit;
use crate::{
    auth,
    models::{App, Error, Result, Role},
};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/member/surveys/:id", post(answer))
        .route("/api/member/rewards/:id", post(redeem))
        .route("/api/member/giveaways/:id", post(join))
        .route("/api/gm/entries/:id", post(decide))
        .route("/api/gm/giveaways", post(create_giveaway))
        .route("/api/gm/keys", post(add_stock))
        .route("/api/admin/promotions", post(publish))
        .route("/api/admin/surveys", post(save_survey))
        .route("/api/admin/surveys/:id", post(toggle_survey))
        .route("/api/internal/sync-oop", post(sync_oop))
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
    let awarded: Option<i64> = sqlx::query_scalar(
        "INSERT INTO survey_answers(survey_id,user_id,answer,awarded)
        SELECT id,?,?,points FROM surveys WHERE id=? AND active=1
        ON CONFLICT(survey_id,user_id) DO NOTHING RETURNING awarded",
    )
    .bind(user.id)
    .bind(answer)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let awarded = awarded
        .ok_or_else(|| Error::conflict("Survei sudah dijawab atau sedang dinonaktifkan."))?;
    sqlx::query("UPDATE users SET points=points+? WHERE id=?")
        .bind(awarded)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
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
    let claimed: Option<i64> = sqlx::query_scalar("UPDATE serial_keys SET owner_id=?,assigned_at=unixepoch()
        WHERE id=(SELECT id FROM serial_keys WHERE reward_id=? AND owner_id IS NULL ORDER BY id LIMIT 1)
        AND NOT EXISTS(SELECT 1 FROM serial_keys WHERE reward_id=? AND owner_id=?)
        RETURNING id")
        .bind(user.id).bind(id).bind(id).bind(user.id).fetch_optional(&mut *tx).await?;
    if claimed.is_none() {
        return Err(Error::conflict(
            "Stok habis, hadiah tidak tersedia, atau hadiah sudah ada di brankas.",
        ));
    }
    let (title, cost): (String, i64) = sqlx::query_as("SELECT title,cost FROM rewards WHERE id=?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let debit = sqlx::query("UPDATE users SET points=points-? WHERE id=? AND points>=?")
        .bind(cost)
        .bind(user.id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
    if debit.rows_affected() != 1 {
        return Err(Error::conflict("Saldo poin belum cukup."));
    }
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
        "INSERT INTO giveaway_entries(giveaway_id,user_id)
        SELECT id,? FROM giveaways WHERE id=? AND closes_at>unixepoch()
        ON CONFLICT(giveaway_id,user_id) DO NOTHING",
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
        "INSERT INTO giveaways(title,description,closes_at)
        VALUES(?,?,unixepoch()+?) ON CONFLICT(title) DO NOTHING",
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
        "UPDATE giveaway_entries SET status=?,decided_by=?,decided_at=unixepoch()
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
    let code = field(&form.code, 5, 128)?;
    if !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(Error::bad(
            "Serial harus berisi huruf, angka, atau tanda hubung.",
        ));
    }
    let code = code.to_ascii_uppercase();
    let mut tx = app.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO serial_keys(reward_id,code)
        SELECT id,? FROM rewards WHERE id=? ON CONFLICT(code) DO NOTHING",
    )
    .bind(code)
    .bind(form.reward_id)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::conflict(
            "Serial sudah tercatat atau hadiah tidak ditemukan.",
        ));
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
    if !matches!(form.platform.as_str(), "Epic" | "Steam" | "GOG")
        || !(1..=60).contains(&form.days)
        || !(1..=10_000_000).contains(&form.price)
        || !(1..=512).contains(&form.ram)
        || !(0..=128).contains(&form.vram)
        || !(1..=128).contains(&form.cores)
        || !(1..=4096).contains(&form.storage)
    {
        return Err(Error::bad(
            "Platform, durasi, harga, atau spesifikasi promo tidak valid.",
        ));
    }
    let mut tx = app.db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO games(title,platform,genre,description,price,ram,vram,cores,storage)
        VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(title,platform) DO UPDATE SET genre=excluded.genre,
        description=excluded.description,price=excluded.price,ram=excluded.ram,vram=excluded.vram,
        cores=excluded.cores,storage=excluded.storage RETURNING id",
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
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE promotions SET expires_at=unixepoch() WHERE game_id=? AND expires_at>unixepoch()",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO promotions(game_id,expires_at,author_id) VALUES (?,unixepoch()+?,?)")
        .bind(id)
        .bind(form.days * 86_400)
        .bind(admin.id)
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
    let title: String =
        sqlx::query_scalar("UPDATE surveys SET active=? WHERE id=? RETURNING title")
            .bind(form.active)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| Error::missing("Survei tidak ditemukan."))?;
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

async fn sync_oop(State(app): State<App>, request: Request) -> Result<Response> {
    auth::require(&app, request.headers(), Role::Admin).await?;
    let (programmatic, member_id) = if let Some(token) = request.headers().get("x-gamehub-csrf") {
        auth::check_csrf(&app, token.to_str().unwrap_or(""))?;
        (true, None)
    } else {
        let Form(form) = Form::<BridgeForm>::from_request(request, &app)
            .await
            .map_err(|_| Error::bad("Formulir simulasi tidak valid."))?;
        auth::check_csrf(&app, &form.csrf)?;
        (false, form.member_id)
    };
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/python_oop/gamehub_oop.py");
    let points: Option<i64> = sqlx::query_scalar(
        "SELECT points FROM users WHERE role='member'
        AND (? IS NULL OR id=?)
        AND ((?=1 AND password_hash IS NULL) OR (?=0 AND password_hash IS NOT NULL))
        ORDER BY id LIMIT 1",
    )
    .bind(member_id)
    .bind(member_id)
    .bind(app.demo)
    .bind(app.demo)
    .fetch_optional(&app.db)
    .await?;
    let points = match (member_id, points) {
        (Some(_), None) => return Err(Error::missing("Akun Member tidak ditemukan.")),
        (_, points) => points.unwrap_or(0),
    };
    let output = tokio::time::timeout(
        Duration::from_secs(5),
        Command::new("python3")
            .arg(script)
            .arg("--json")
            .arg("--saldo")
            .arg(points.to_string())
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output(),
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
        return Err(Error::internal());
    }
    let report: Value = serde_json::from_slice(&output.stdout).map_err(|_| Error::internal())?;
    sqlx::query(
        "INSERT INTO oop_sync(id,payload,synced_at) VALUES(1,?,unixepoch())
        ON CONFLICT(id) DO UPDATE SET payload=excluded.payload,synced_at=excluded.synced_at",
    )
    .bind(report.to_string())
    .execute(&app.db)
    .await?;
    let response = if programmatic {
        Json(report).into_response()
    } else {
        Redirect::to("/admin/bridge").into_response()
    };
    Ok(response)
}

fn field(value: &str, min: usize, max: usize) -> Result<&str> {
    let value = value.trim();
    if !(min..=max).contains(&value.chars().count()) || value.contains('\0') {
        return Err(Error::bad("Panjang atau isi salah satu kolom tidak valid."));
    }
    Ok(value)
}
