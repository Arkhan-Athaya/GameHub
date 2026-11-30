use super::{field, Token};
use crate::{
    auth,
    db::audit,
    models::{App, Error, Result, Role},
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::Redirect,
    routing::post,
    Form, Router,
};
use serde::Deserialize;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/member/wishlist/:id", post(save_wishlist))
        .route("/api/member/wishlist/:id/remove", post(remove_wishlist))
        .route("/api/member/chat", post(send))
        .route("/api/member/chat/:id/report", post(report))
        .route("/api/gm/chat/:id", post(moderate))
        .route("/api/gm/sanctions", post(sanction))
        .route("/api/gm/sanctions/:id/remove", post(revoke))
}

async fn save_wishlist(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    sqlx::query("INSERT IGNORE INTO wishlist(user_id,game_id) SELECT ?,id FROM games WHERE id=?")
        .bind(user.id)
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(Redirect::to("/member/wishlist"))
}

async fn remove_wishlist(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    sqlx::query("DELETE FROM wishlist WHERE user_id=? AND game_id=?")
        .bind(user.id)
        .bind(id)
        .execute(&app.db)
        .await?;
    Ok(Redirect::to("/member/wishlist"))
}

#[derive(Deserialize)]
struct Message {
    csrf: String,
    body: String,
    channel: Option<String>,
}

async fn send(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Message>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    let message = field(&form.body, 1, 500)?;
    let channel = form.channel.as_deref().unwrap_or("umum");
    if !crate::views::member::CHANNELS.contains(&channel) {
        return Err(Error::bad("Channel tidak valid."));
    }
    let mut tx = app.db.begin().await?;
    let changed=sqlx::query("INSERT INTO chat(user_id,body,created_at)
        SELECT ?,?,UNIX_TIMESTAMP() WHERE NOT EXISTS
        (SELECT 1 FROM sanctions WHERE user_id=? AND (ends_at IS NULL OR ends_at>UNIX_TIMESTAMP()))")
        .bind(user.id).bind(message).bind(user.id).execute(&mut *tx).await?;
    if changed.rows_affected() != 1 {
        return Err(Error::conflict("Akun sedang terkena sanksi chat."));
    }
    sqlx::query("INSERT INTO chat_channels(chat_id,channel) VALUES(?,?)")
        .bind(changed.last_insert_id())
        .bind(channel)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Redirect::to(&format!("/member/chat?channel={channel}")))
}

#[derive(Deserialize)]
struct Report {
    csrf: String,
    channel: Option<String>,
}

async fn report(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Report>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let user = auth::require(&app, &headers, Role::Member).await?;
    let channel = form.channel.as_deref().unwrap_or("umum");
    if !crate::views::member::CHANNELS.contains(&channel) {
        return Err(Error::bad("Channel tidak valid."));
    }
    sqlx::query("UPDATE chat c JOIN users u ON c.user_id=u.id SET c.reported=TRUE WHERE c.id=? AND NOT c.hidden AND (u.password_hash IS NULL)=?")
        .bind(id).bind(user.is_demo).execute(&app.db).await?;
    Ok(Redirect::to(&format!("/member/chat?channel={channel}")))
}

#[derive(Deserialize)]
struct Decision {
    csrf: String,
    decision: String,
}

async fn moderate(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Decision>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let hide = match form.decision.as_str() {
        "hide" => true,
        "dismiss" => false,
        _ => return Err(Error::bad("Keputusan tidak valid.")),
    };
    let mut tx = app.db.begin().await?;
    let changed = sqlx::query(
        "UPDATE chat SET hidden=?,reported=FALSE WHERE id=? AND reported AND NOT hidden",
    )
    .bind(hide)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if changed.rows_affected() != 1 {
        return Err(Error::missing("Laporan tidak tersedia."));
    }
    audit(
        &mut tx,
        gm.id,
        if hide {
            "Hapus konten"
        } else {
            "Abaikan laporan"
        },
        &format!("Pesan #{id}"),
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm/moderation"))
}

#[derive(Deserialize)]
struct Sanction {
    csrf: String,
    handle: String,
    kind: String,
    reason: String,
}

async fn sanction(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Sanction>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let handle = field(&form.handle, 2, 64)?;
    let reason = field(&form.reason, 2, 250)?;
    if !matches!(form.kind.as_str(), "mute" | "ban") {
        return Err(Error::bad("Pilih jenis hukuman."));
    }
    let mut tx = app.db.begin().await?;
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM users WHERE handle=? AND role='member' AND (password_hash IS NULL)=?",
    )
    .bind(handle)
    .bind(gm.is_demo)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| Error::missing("Akun Member tidak ditemukan."))?;
    sqlx::query(
        "INSERT INTO sanctions(user_id,reason,kind,ends_at)
        VALUES (?,?,?,CASE WHEN ?='mute' THEN UNIX_TIMESTAMP()+86400 ELSE NULL END)
        ON DUPLICATE KEY UPDATE reason=VALUES(reason),kind=VALUES(kind),ends_at=VALUES(ends_at)",
    )
    .bind(id)
    .bind(reason)
    .bind(&form.kind)
    .bind(&form.kind)
    .execute(&mut *tx)
    .await?;
    if form.kind == "ban" && !gm.is_demo {
        sqlx::query("DELETE FROM sessions WHERE user_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    audit(&mut tx, gm.id, "Terapkan sanksi", handle).await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm/moderation"))
}

async fn revoke(
    State(app): State<App>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Redirect> {
    auth::check_csrf(&app, &form.csrf)?;
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let mut tx = app.db.begin().await?;
    sqlx::query("DELETE s FROM sanctions s JOIN users u ON u.id=s.user_id WHERE s.user_id=? AND (u.password_hash IS NULL)=?")
        .bind(id).bind(gm.is_demo).execute(&mut *tx).await?;
    audit(&mut tx, gm.id, "Cabut sanksi", &format!("Akun #{id}")).await?;
    tx.commit().await?;
    Ok(Redirect::to("/gm/moderation"))
}
