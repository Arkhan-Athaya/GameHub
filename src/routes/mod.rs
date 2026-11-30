mod community;

use std::{process::Stdio, time::Duration};

use axum::{
    extract::{FromRequest, Multipart, Path, Request, State},
    http::{header, HeaderMap, StatusCode},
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
    models::{App, Error, Result, Role, User},
};

pub fn routes() -> Router<App> {
    Router::new()
        .merge(community::routes())
        .route(
            "/api/member/notifications/preferences",
            post(notification_preferences),
        )
        .route("/api/member/surveys/:id", post(answer))
        .route("/api/member/redeem/:id", post(redeem))
        .route("/api/member/rewards/:id", post(redeem))
        .route("/api/member/giveaways/:id", post(join))
        .route("/api/gm/entries/:id", post(decide))
        .route("/api/gm/giveaways", post(create_giveaway))
        .route("/api/gm/giveaways/:id/draw", post(draw_giveaway))
        .route("/api/gm/keys", post(add_stock))
        .route("/api/admin/promotions", post(publish))
        .route("/api/admin/games/:id/specifications", post(save_specifications))
        .route("/api/admin/promotions/with-image", post(publish_with_image))
        .route("/api/admin/accounts/:id/role", post(change_role))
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
    sqlx::query("INSERT INTO notifications(user_id,title,body,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())")
        .bind(user.id).bind("Poin survei diterima").bind(format!("{title} · +{awarded} poin"))
        .execute(&mut *tx).await?;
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
    sqlx::query("INSERT INTO notifications(user_id,title,body,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())")
        .bind(user.id).bind("Penukaran berhasil").bind(format!("{title} tersedia di brankas."))
        .execute(&mut *tx).await?;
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
    Ok(Redirect::to(if app.full {"/gm/approval?notice=giveaway"}else{"/gm?notice=giveaway"}))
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
    sqlx::query("INSERT INTO notifications(user_id,title,body,created_at)
        SELECT e.user_id,?,CONCAT(g.title,' · ',?),UNIX_TIMESTAMP() FROM giveaway_entries e JOIN giveaways g ON g.id=e.giveaway_id WHERE e.id=?")
        .bind(label).bind(label).bind(id).execute(&mut *tx).await?;
    audit(&mut tx, gm.id, label, &format!("Pendaftaran #{id}")).await?;
    tx.commit().await?;
    Ok(Redirect::to(if app.full {"/gm/approval?notice=decision"}else{"/gm?notice=decision"}))
}

async fn draw_giveaway(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let mut tx = app.db.begin().await?;
    let locked: Option<i64> = sqlx::query_scalar("SELECT id FROM giveaways WHERE id=? FOR UPDATE")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if locked.is_none() {
        return Err(Error::missing("Giveaway tidak ditemukan."));
    }
    let winner: Option<i64> = sqlx::query_scalar(
        "SELECT e.user_id FROM giveaway_entries e JOIN users u ON u.id=e.user_id
         WHERE e.giveaway_id=? AND e.status='approved' AND u.role='member' AND (u.password_hash IS NULL)=?
         AND NOT EXISTS (SELECT 1 FROM sanctions s WHERE s.user_id=u.id AND s.kind='ban' AND (s.ends_at IS NULL OR s.ends_at>UNIX_TIMESTAMP()))
         ORDER BY RAND() LIMIT 1")
         .bind(id).bind(gm.is_demo).fetch_optional(&mut *tx).await?;
    let winner =
        winner.ok_or_else(|| Error::conflict("Setujui minimal satu peserta untuk mengundi."))?;
    let inserted = sqlx::query("INSERT IGNORE INTO giveaway_winners(giveaway_id,demo,user_id,selected_at) VALUES(?,?,?,UNIX_TIMESTAMP())")
        .bind(id).bind(gm.is_demo).bind(winner).execute(&mut *tx).await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::conflict("Giveaway ini sudah diundi."));
    }
    sqlx::query(
        "INSERT INTO notifications(user_id,title,body,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())",
    )
    .bind(winner)
    .bind("Pemenang Community Giveaway")
    .bind("Game Master memilih akunmu sebagai pemenang.")
    .execute(&mut *tx)
    .await?;
    audit(
        &mut tx,
        gm.id,
        "Acak pemenang giveaway",
        &format!("Giveaway #{id} · Member #{winner}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm/moderation"))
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
    store_url: Option<String>,
    discount_price: Option<i64>,
}

async fn publish(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Promo>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    publish_promo(app, admin, form, None).await
}

const MAX_PROMO_IMAGE: usize = 768 * 1024;

struct PromoImage {
    body: Vec<u8>,
    media_type: &'static str,
}

async fn publish_with_image(
    State(app): State<App>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Redirect> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let invalid_form = || Error::bad("Formulir promo tidak valid atau melebihi batas ukuran.");
    let mut values = serde_json::Map::new();
    let mut body = None;
    while let Some(input) = multipart.next_field().await.map_err(|_| invalid_form())? {
        let key = input.name().ok_or_else(invalid_form)?.to_owned();
        if key == "image" {
            let data = input.bytes().await.map_err(|_| invalid_form())?;
            if !data.is_empty() {
                if body.is_some() || data.len() > MAX_PROMO_IMAGE {
                    return Err(Error::bad(
                        "Unggah satu gambar dengan ukuran maksimal 768 KB.",
                    ));
                }
                body = Some(data.to_vec());
            }
            continue;
        }
        let value = input.text().await.map_err(|_| invalid_form())?;
        if value.len() > 5000 || values.contains_key(&key) {
            return Err(invalid_form());
        }
        let value = match key.as_str() {
            "price" | "ram" | "vram" | "cores" | "storage" | "days" => {
                Value::from(value.parse::<i64>().map_err(|_| invalid_form())?)
            }
            "discount_price" => {
                if value.trim().is_empty() {
                    Value::Null
                } else {
                    Value::from(value.parse::<i64>().map_err(|_| invalid_form())?)
                }
            }
            "csrf" | "title" | "platform" | "genre" | "description" | "store_url" => {
                Value::from(value)
            }
            _ => return Err(invalid_form()),
        };
        values.insert(key, value);
    }
    let form: Promo = serde_json::from_value(Value::Object(values)).map_err(|_| invalid_form())?;
    auth::check_csrf(&app, &form.csrf)?;
    let image = match body {
        Some(body) => {
            let permit = app.image_slots.clone().try_acquire_owned().map_err(|_| {
                Error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Pemrosesan gambar sedang sibuk.",
                )
            })?;
            Some(
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    validate_promo_image(body)
                })
                .await
                .map_err(|_| Error::internal())??,
            )
        }
        None => None,
    };
    publish_promo(app, admin, form, image).await
}

fn validate_promo_image(body: Vec<u8>) -> Result<PromoImage> {
    let invalid = || {
        Error::bad(
            "Gambar wajib JPG, PNG, atau WebP yang valid dengan dimensi hingga 4.096 × 4.096.",
        )
    };
    let format = image::guess_format(&body).map_err(|_| invalid())?;
    let media_type = match format {
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::WebP => "image/webp",
        _ => return Err(invalid()),
    };
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(&body), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|_| invalid())?;
    Ok(PromoImage { body, media_type })
}

pub async fn promo_image(State(app): State<App>, Path(id): Path<i64>) -> Result<Response> {
    let image: Option<(String, Vec<u8>)> =
        sqlx::query_as("SELECT content_type,image_data FROM game_images WHERE game_id=?")
            .bind(id)
            .fetch_optional(&app.db)
            .await?;
    let (media_type, body) =
        image.ok_or_else(|| Error::missing("Gambar promo tidak ditemukan."))?;
    if !matches!(
        media_type.as_str(),
        "image/jpeg" | "image/png" | "image/webp"
    ) {
        return Err(Error::internal());
    }
    Ok(([(header::CONTENT_TYPE, media_type)], body).into_response())
}

async fn publish_promo(
    app: App,
    admin: User,
    form: Promo,
    image: Option<PromoImage>,
) -> Result<Redirect> {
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
    let store = form
        .store_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty());
    if let Some(url) = store {
        let uri = url
            .parse::<axum::http::Uri>()
            .map_err(|_| Error::bad("Masukkan URL HTTPS yang valid."))?;
        if url.len() > 2048
            || uri.scheme_str() != Some("https")
            || uri.authority().is_none_or(|v| v.as_str().contains('@'))
            || url.contains('\\')
        {
            return Err(Error::bad("Masukkan URL HTTPS yang valid."));
        }
    }
    if form
        .discount_price
        .is_some_and(|price| price <= 0 || price >= form.price)
    {
        return Err(Error::bad(
            "Harga diskon harus lebih kecil dari harga reguler dan lebih dari nol.",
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
    if let Some(image) = image {
        sqlx::query("INSERT INTO game_images(game_id,content_type,image_data) VALUES(?,?,?)
            ON DUPLICATE KEY UPDATE content_type=VALUES(content_type),image_data=VALUES(image_data)")
            .bind(id).bind(image.media_type).bind(image.body).execute(&mut *tx).await?;
    }
    sqlx::query(
        "UPDATE promotions SET expires_at=UNIX_TIMESTAMP() WHERE game_id=? AND expires_at>UNIX_TIMESTAMP()",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if let Some(url) = store {
        sqlx::query("INSERT INTO game_links(game_id,url) VALUES(?,?) ON DUPLICATE KEY UPDATE url=VALUES(url)")
            .bind(id).bind(url).execute(&mut *tx).await?;
    }
    if let Some(price) = form.discount_price {
        sqlx::query("INSERT INTO game_discount_deadlines(game_id,ends_at) VALUES(?,UNIX_TIMESTAMP()+?) ON DUPLICATE KEY UPDATE ends_at=VALUES(ends_at)")
            .bind(id).bind(form.days*86400).execute(&mut *tx).await?;
        let label = format!("-{}%", (form.price - price) * 100 / form.price);
        sqlx::query("UPDATE games SET price=?,normal_price=?,promo_label=? WHERE id=?")
            .bind(price)
            .bind(form.price)
            .bind(label)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("UPDATE games SET normal_price=?,promo_label='Normal' WHERE id=?")
            .bind(form.price)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO promotions(game_id,expires_at,author_id,published_at) VALUES (?,UNIX_TIMESTAMP()+?,?,UNIX_TIMESTAMP())")
            .bind(id).bind(form.days * 86_400).bind(admin.id).execute(&mut *tx).await?;
    }
    let label = if form.discount_price.is_some() {
        "Info diskon game"
    } else {
        "Info game gratis"
    };
    let description = if form.discount_price.is_some() {
        format!("{title} sedang diskon di {}.", form.platform)
    } else {
        format!("{title} sedang gratis di {}.", form.platform)
    };
    sqlx::query(
        "INSERT INTO notifications(game_id,title,body,created_at) VALUES(?,?,?,UNIX_TIMESTAMP())",
    )
    .bind(id)
    .bind(label)
    .bind(description)
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, admin.id, "Broadcast promo", title).await?;
    tx.commit().await?;
    Ok(Redirect::to(if app.full {"/admin/promotions?notice=promo"}else{"/admin?notice=promo"}))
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

#[derive(Deserialize)]
struct AccountRole {
    csrf: String,
    role: String,
}

async fn change_role(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<AccountRole>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let role = Role::parse(&form.role)
        .filter(|role| *role != Role::Guest)
        .ok_or_else(|| Error::bad("Role tidak valid."))?;
    if id == admin.id || (admin.is_demo && id <= 4) {
        return Err(Error::conflict("Role akun ini tidak dapat diubah."));
    }
    let mut tx = app.db.begin().await?;
    let account: Option<(String, String)> = sqlx::query_as(
        "SELECT handle,role FROM users WHERE id=? AND role<>'guest' AND (password_hash IS NULL)=? FOR UPDATE",
    )
    .bind(id).bind(admin.is_demo)
    .fetch_optional(&mut *tx).await?;
    let (handle, previous) = account.ok_or_else(|| Error::missing("Akun tidak ditemukan."))?;
    if previous != role.key() {
        sqlx::query("UPDATE users SET role=? WHERE id=?")
            .bind(role.key())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE user_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        audit(
            &mut tx,
            admin.id,
            "Ubah role akun",
            &format!("{handle} → {}", role.label()),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Redirect::to("/admin/accounts"))
}

#[derive(Deserialize)]
struct NotificationPreference {
    csrf: String,
    enabled: bool,
}

async fn notification_preferences(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<NotificationPreference>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    sqlx::query("INSERT INTO notification_preferences(user_id,enabled) VALUES(?,?) ON DUPLICATE KEY UPDATE enabled=VALUES(enabled)")
        .bind(user.id).bind(form.enabled).execute(&app.db).await?;
    Ok(Redirect::to("/member/notifications"))
}

#[derive(Deserialize)]
struct SpecificationForm {
    csrf: String,
    tier: String,
    os: String,
    cpu: String,
    gpu: String,
    ram: i64,
    storage: i64,
    storage_label: String,
    directx: String,
}

async fn save_specifications(State(app): State<App>, headers: HeaderMap, Path(id): Path<i64>, Form(form): Form<SpecificationForm>) -> Result<Redirect> {
    auth::check_csrf(&app,&form.csrf)?;
    let admin = auth::require(&app,&headers,Role::Admin).await?;
    if !matches!(form.tier.as_str(),"minimum"|"recommended") || !(1..=4096).contains(&form.ram) || !(1..=1000000).contains(&form.storage) {
        return Err(Error::bad("Tingkat atau kapasitas spesifikasi tidak valid."));
    }
    let os=field(&form.os,1,80)?;
    let cpu=field(&form.cpu,1,100)?;
    let gpu=field(&form.gpu,1,100)?;
    let storage_label=field(&form.storage_label,1,64)?;
    let directx=field(&form.directx,1,12)?;
    let mut tx=app.db.begin().await?;
    let exists: Option<i64>=sqlx::query_scalar("SELECT id FROM games WHERE id=? FOR UPDATE").bind(id).fetch_optional(&mut *tx).await?;
    if exists.is_none() { return Err(Error::missing("Game tidak ditemukan.")); }
    sqlx::query("INSERT INTO game_specs(game_id,tier,os,cpu,gpu,ram,storage,storage_label,directx)
        VALUES(?,?,?,?,?,?,?,?,?) ON DUPLICATE KEY UPDATE os=VALUES(os),cpu=VALUES(cpu),gpu=VALUES(gpu),ram=VALUES(ram),storage=VALUES(storage),storage_label=VALUES(storage_label),directx=VALUES(directx)")
        .bind(id).bind(&form.tier).bind(os).bind(cpu).bind(gpu).bind(form.ram).bind(form.storage).bind(storage_label).bind(directx).execute(&mut *tx).await?;
    audit(&mut tx,admin.id,"update_specifications",&format!("game:{id}:{}",form.tier)).await?;
    tx.commit().await?;
    Ok(Redirect::to(&format!("/admin/catalog?edit={id}#spec-editor")))
}
