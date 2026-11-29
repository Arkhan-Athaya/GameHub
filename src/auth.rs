use std::sync::{Arc, OnceLock};

use argon2::{
    password_hash::{PasswordHash, SaltString},
    Argon2, PasswordHasher, PasswordVerifier,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Form,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{
    models::{App, Error, Feedback, Result, Role, User},
    page::layout::{csrf, heading, page},
};

const CLEAR_COOKIE: &str = "gamehub_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";

fn token(headers: &HeaderMap) -> Option<Uuid> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|part| part.trim().strip_prefix("gamehub_session="))
        .find_map(|token| Uuid::parse_str(token).ok())
}

pub async fn current(app: &App, headers: &HeaderMap) -> Result<Option<User>> {
    let Some(token) = token(headers) else {
        return Ok(None);
    };
    Ok(sqlx::query_as(
        "SELECT u.id,u.handle,u.role,u.points FROM sessions s JOIN users u ON u.id=s.user_id
        WHERE s.token=? AND s.expires_at>unixepoch()
        AND ((?=1 AND u.password_hash IS NULL) OR (?=0 AND u.password_hash IS NOT NULL))",
    )
    .bind(token.to_string())
    .bind(app.demo)
    .bind(app.demo)
    .fetch_optional(&app.db)
    .await?)
}

pub async fn require(app: &App, headers: &HeaderMap, role: Role) -> Result<User> {
    current(app, headers)
        .await?
        .filter(|user| user.role == role.key())
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "Halaman ini membutuhkan akun dengan akses yang sesuai.",
        ))
}

pub fn check_csrf(app: &App, submitted: &str) -> Result<()> {
    if submitted == app.csrf {
        Ok(())
    } else {
        Err(Error(
            StatusCode::FORBIDDEN,
            "Formulir kedaluwarsa. Muat ulang halaman.",
        ))
    }
}

fn normalize_handle(raw: &str) -> Result<String> {
    let raw = raw.trim();
    let handle = raw.strip_prefix('@').unwrap_or(raw);
    if !(3..=24).contains(&handle.len())
        || !handle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(Error::bad(
            "Nama pengguna harus 3–24 karakter dengan huruf, angka, atau garis bawah.",
        ));
    }
    Ok(format!("@{}", handle.to_ascii_lowercase()))
}

fn validate_password(password: &str) -> Result<()> {
    if password.chars().count() < 12 || password.len() > 128 {
        return Err(Error::bad(
            "Kata sandi minimal 12 karakter dan maksimal 128 byte.",
        ));
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String> {
    let random = Uuid::new_v4();
    let salt = SaltString::encode_b64(random.as_bytes()).map_err(|_| Error::internal())?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| Error::internal())
}

async fn password_job<T: Send + 'static>(
    app: &App,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let permit = Arc::clone(&app.auth_slots)
        .try_acquire_owned()
        .map_err(|_| {
            Error(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak proses autentikasi. Coba lagi sebentar.",
            )
        })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|_| Error::internal())?
}

async fn replace_session(
    app: &App,
    headers: &HeaderMap,
    user: Option<(i64, Role)>,
) -> Result<Response> {
    let mut tx = app.db.begin().await?;
    if let Some(old) = token(headers) {
        sqlx::query("DELETE FROM sessions WHERE token=?")
            .bind(old.to_string())
            .execute(&mut *tx)
            .await?;
    }
    let (cookie, target) = if let Some((id, role)) = user {
        let token = Uuid::new_v4();
        sqlx::query("INSERT INTO sessions(token,user_id,expires_at) VALUES(?,?,unixepoch()+28800)")
            .bind(token.to_string())
            .bind(id)
            .execute(&mut *tx)
            .await?;
        (
            format!("gamehub_session={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=28800"),
            role.home(),
        )
    } else {
        (CLEAR_COOKIE.to_owned(), "/")
    };
    tx.commit().await?;
    let mut response = Redirect::to(target).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| Error::internal())?,
    );
    Ok(response)
}

#[derive(Deserialize)]
pub struct Token {
    csrf: String,
}

pub async fn switch(
    State(app): State<App>,
    Path(role): Path<String>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Response> {
    if !app.demo {
        return Err(Error::missing("Mode demo tidak aktif."));
    }
    check_csrf(&app, &form.csrf)?;
    let role = Role::parse(&role).ok_or_else(|| Error::missing("Portal tidak tersedia."))?;
    if role == Role::Guest {
        return replace_session(&app, &headers, None).await;
    }
    let id = sqlx::query_scalar(
        "SELECT id FROM users WHERE role=? AND password_hash IS NULL ORDER BY id LIMIT 1",
    )
    .bind(role.key())
    .fetch_one(&app.db)
    .await?;
    replace_session(&app, &headers, Some((id, role))).await
}

fn live_mode(app: &App) -> Result<()> {
    if app.demo {
        Err(Error::missing(
            "Akun lokal tersedia ketika GameHub dijalankan tanpa --demo.",
        ))
    } else {
        Ok(())
    }
}

fn credentials_page(app: &App, registration: bool, error: Option<&str>) -> Html<String> {
    let (url, title, description, autocomplete, link) = if registration {
        (
            "/register",
            "Daftar Member",
            "Buat akun untuk mengumpulkan poin dan menyimpan serial aktivasi.",
            "new-password",
            "<a href='/login'>Sudah punya akun? Masuk</a>",
        )
    } else {
        (
            "/login",
            "Masuk GameHub",
            "Masuk untuk membuka portal akunmu.",
            "current-password",
            "<a href='/register'>Daftar sebagai Member</a>",
        )
    };
    let limit = if registration { " minlength='12'" } else { "" };
    let info = error
        .map(|text| format!("<p class='notice warning' role='alert'>{text}</p>"))
        .unwrap_or_default();
    let content = format!("<article class='auth-panel'>{} {info}
        <form method='post' action='{url}'>{}
          <label>Nama pengguna<input name='handle' required maxlength='25' autocomplete='username' autocapitalize='none' spellcheck='false'></label>
          <label>Kata sandi<input type='password' name='password' required maxlength='128'{limit} autocomplete='{autocomplete}'></label>
          <button type='submit'>{title}</button>
        </form><p>{link}</p></article>", heading("AKUN LOKAL", title, description), csrf(app));
    page(app, None, url, title, Feedback::default(), content)
}

async fn account_page(app: App, headers: HeaderMap, registration: bool) -> Result<Response> {
    live_mode(&app)?;
    if let Some(user) = current(&app, &headers).await? {
        let role = Role::parse(&user.role).ok_or_else(Error::internal)?;
        return Ok(Redirect::to(role.home()).into_response());
    }
    Ok(credentials_page(&app, registration, None).into_response())
}

pub async fn login_page(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    account_page(app, headers, false).await
}

pub async fn register_page(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    account_page(app, headers, true).await
}

#[derive(Deserialize)]
pub struct Credentials {
    csrf: String,
    handle: String,
    password: String,
}

pub async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Credentials>,
) -> Result<Response> {
    live_mode(&app)?;
    check_csrf(&app, &form.csrf)?;
    let invalid = || {
        (
            StatusCode::UNAUTHORIZED,
            credentials_page(&app, false, Some("Nama pengguna atau kata sandi salah.")),
        )
            .into_response()
    };
    if form.password.is_empty() || form.password.len() > 128 {
        return Ok(invalid());
    }
    let Ok(handle) = normalize_handle(&form.handle) else {
        return Ok(invalid());
    };
    let account: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT id,role,password_hash FROM users WHERE handle=? AND password_hash IS NOT NULL",
    )
    .bind(handle)
    .fetch_optional(&app.db)
    .await?;
    let Some((id, role)) = password_job(&app, move || {
        static DUMMY_HASH: OnceLock<String> = OnceLock::new();
        let fallback = match DUMMY_HASH.get() {
            Some(hash) => hash,
            None => {
                let hash = hash_password("hash-untuk-verifikasi-akun-kosong")?;
                DUMMY_HASH.get_or_init(|| hash)
            }
        };
        let chosen = account
            .as_ref()
            .map_or(fallback.as_str(), |entry| entry.2.as_str());
        let verified = PasswordHash::new(chosen).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(form.password.as_bytes(), &hash)
                .is_ok()
        });
        Ok(account.filter(|_| verified).map(|(id, role, _)| (id, role)))
    })
    .await?
    else {
        return Ok(invalid());
    };
    let role = Role::parse(&role).ok_or_else(Error::internal)?;
    replace_session(&app, &headers, Some((id, role))).await
}

async fn insert_account(db: &SqlitePool, handle: &str, role: Role, hash: &str) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO users(handle,role,password_hash) VALUES(?,?,?)
        ON CONFLICT(handle) DO NOTHING RETURNING id",
    )
    .bind(handle)
    .bind(role.key())
    .bind(hash)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::conflict("Nama pengguna sudah dipakai."))
}

pub async fn register(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Credentials>,
) -> Result<Response> {
    live_mode(&app)?;
    check_csrf(&app, &form.csrf)?;
    let handle = normalize_handle(&form.handle)?;
    validate_password(&form.password)?;
    let hash = password_job(&app, move || hash_password(&form.password)).await?;
    let id = insert_account(&app.db, &handle, Role::Member, &hash).await?;
    replace_session(&app, &headers, Some((id, Role::Member))).await
}

pub async fn logout(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Response> {
    check_csrf(&app, &form.csrf)?;
    replace_session(&app, &headers, None).await
}

pub async fn add_staff(db: &SqlitePool, role: Role, raw_handle: &str) -> Result<()> {
    let handle = normalize_handle(raw_handle)?;
    let password = rpassword::prompt_password("Kata sandi baru: ")
        .map_err(|_| Error::bad("Jalankan perintah dari terminal interaktif."))?;
    validate_password(&password)?;
    let confirmation = rpassword::prompt_password("Ulangi kata sandi: ")
        .map_err(|_| Error::bad("Konfirmasi kata sandi tidak dapat dibaca."))?;
    if password != confirmation {
        return Err(Error::bad("Konfirmasi kata sandi tidak cocok."));
    }
    let hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|_| Error::internal())??;
    insert_account(db, &handle, role, &hash).await?;
    println!("Akun {} {} dibuat.", role.label(), handle);
    Ok(())
}
