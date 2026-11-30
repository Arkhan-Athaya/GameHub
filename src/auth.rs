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
use sqlx::MySqlPool;
use uuid::Uuid;

use crate::{
    models::{App, Error, Feedback, Result, Role, User},
    views::layout::{csrf, heading, page},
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
        "SELECT u.id,u.handle,u.role,u.points, u.password_hash IS NULL AS is_demo,
        COALESCE(p.display_name,'') AS display_name, COALESCE(p.bio,'') AS bio,
        COALESCE(p.theme,'dark') AS theme, COALESCE(p.accent,'cyan') AS accent,
        COALESCE(p.motion,1) AS motion
        FROM sessions s JOIN users u ON u.id=s.user_id
        LEFT JOIN user_preferences p ON p.user_id=u.id
        WHERE s.token=? AND s.expires_at>UNIX_TIMESTAMP()
        AND NOT EXISTS(SELECT 1 FROM sanctions b WHERE b.user_id=u.id AND b.kind='ban' AND (b.ends_at IS NULL OR b.ends_at>UNIX_TIMESTAMP()))
        AND (?=1 OR u.password_hash IS NOT NULL)",
    )
    .bind(token.to_string())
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
    if password.is_empty() || password.len() > 128 {
        return Err(Error::bad("Isi kata sandi dengan maksimal 128 byte."));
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
        sqlx::query(
            "INSERT INTO sessions(token,user_id,expires_at) VALUES(?,?,UNIX_TIMESTAMP()+28800)",
        )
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

pub async fn demo_page(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    if !app.demo {
        return Err(Error::missing("Mode demo tidak aktif."));
    }
    let user = current(&app, &headers).await?;
    let role = user
        .as_ref()
        .and_then(|user| Role::parse(&user.role))
        .unwrap_or(Role::Guest);
    let body = format!(
        "<article class='auth-panel'>{}{}</article>",
        heading(
            "GAMEHUB",
            "Portal Demo",
            "Pilih portal untuk melihat data contoh dari mockup."
        ),
        crate::views::layout::demo_switcher(&app, role)
    );
    Ok(page(
        &app,
        user.as_ref(),
        "/demo",
        "Portal Demo",
        Feedback::default(),
        body,
    ))
}

fn credentials_page(
    app: &App,
    registration: bool,
    portal: Option<Role>,
    error: Option<&str>,
) -> Html<String> {
    let (url, context, title, description, login_label, submit) = match (registration, portal) {
        (true, _) => ("/register", "", "Buat akun member", "Simpan game dan gabung komunitas.", "Username", "Daftar dan masuk"),
        (_, Some(Role::Admin)) => ("/login/admin", "PORTAL SYSTEM ADMIN", "Masuk Administrator",
            "Akses penuh untuk memantau trafik web, mengelola survei perusahaan sponsor, dan mengatur role akun.",
            "Username Administrator", "Masuk ke Panel Admin"),
        (_, Some(Role::GameMaster)) => ("/login/gm", "PORTAL GAME MASTER", "Masuk Game Master (GM)",
            "Verifikasi klaim poin, moderasi komunitas, dan kelola giveaway.", "ID Game Master", "Masuk ke Panel Game Master"),
        _ => ("/login", "", "Masuk ke Akun Gamer", "Akses survei perusahaan, klaim poin, dan forum komunitas.", "Username", "Masuk ke Panel User"),
    };
    let autocomplete = if registration {
        "new-password"
    } else {
        "current-password"
    };
    let limit = if registration { "" } else { "" };
    let active = |path| {
        if url == path {
            " aria-current='page'"
        } else {
            ""
        }
    };
    let tabs = if portal.is_none() {
        format!(
            "<nav class='auth-tabs' aria-label='Akun member'><a href='/login'{}>Masuk Member</a>
            <a href='/register'{}>Daftar Akun</a></nav>",
            active("/login"),
            active("/register")
        )
    } else {
        String::new()
    };
    let alternate = if registration {
        ""
    } else if portal.is_some() {
        "<a href='/login'>Masuk Member</a>"
    } else {
        "<span>Bukan akun member?</span> <a href='/login/gm'>Login Game Master</a> <a href='/login/admin'>Admin</a>"
    };
    let forgot = if !registration && portal.is_none() {
        "<a href='/reset-password'>Lupa kata sandi?</a>"
    } else {
        ""
    };
    let expected = portal
        .map(|role| format!("<input type='hidden' name='portal' value='{}'>", role.key()))
        .unwrap_or_default();
    let info = error
        .map(|text| format!("<p class='notice warning' role='alert'>{text}</p>"))
        .unwrap_or_default();
    let action = if registration { "/register" } else { "/login" };
    let demo_link = if app.demo {
        "<a href='/demo'>Portal Demo</a>"
    } else {
        ""
    };
    let content = format!("<div class='auth-layout'><header class='section-head auth-masthead'><a href='/' class='auth-back'>← Kembali ke beranda</a><a class='brand' href='/'>GAME<strong>HUB</strong></a></header>
        <article class='auth-panel'>{tabs}{} {info}
        <form method='post' action='{action}'>{}{expected}
          <label>{login_label}<input name='handle' required maxlength='25' autocomplete='username' autocapitalize='none' spellcheck='false'></label>
          <div class='section-head'><label for='login-password'>Kata Sandi</label>{forgot}</div>
          <input id='login-password' type='password' name='password' required maxlength='128'{limit} autocomplete='{autocomplete}'>
          <button type='submit'>{submit}</button>
        </form><footer class='auth-alt'>{alternate} {demo_link}</footer></article></div>",
        heading(context, title, description), csrf(app));
    page(app, None, url, title, Feedback::default(), content)
}

async fn account_page(
    app: App,
    headers: HeaderMap,
    registration: bool,
    portal: Option<Role>,
) -> Result<Response> {
    if let Some(user) = current(&app, &headers).await? {
        let role = Role::parse(&user.role).ok_or_else(Error::internal)?;
        return Ok(Redirect::to(role.home()).into_response());
    }
    Ok(credentials_page(&app, registration, portal, None).into_response())
}

pub async fn login_page(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    account_page(app, headers, false, None).await
}

pub async fn staff_login_page(
    State(app): State<App>,
    headers: HeaderMap,
    Path(portal): Path<String>,
) -> Result<Response> {
    let role = Role::parse(&portal)
        .filter(|role| matches!(role, Role::Admin | Role::GameMaster))
        .ok_or_else(|| Error::missing("Portal tidak ditemukan."))?;
    account_page(app, headers, false, Some(role)).await
}

pub async fn register_page(State(app): State<App>, headers: HeaderMap) -> Result<Response> {
    account_page(app, headers, true, None).await
}

#[derive(Deserialize)]
pub struct Credentials {
    csrf: String,
    handle: String,
    password: String,
    portal: Option<String>,
}

pub async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Credentials>,
) -> Result<Response> {
    check_csrf(&app, &form.csrf)?;
    let portal = form.portal.as_deref().and_then(Role::parse);
    let invalid = || {
        (
            StatusCode::UNAUTHORIZED,
            credentials_page(
                &app,
                false,
                portal,
                Some("Nama pengguna atau kata sandi salah."),
            ),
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
        "SELECT id,role,password_hash FROM users u WHERE handle=? AND password_hash IS NOT NULL
        AND NOT EXISTS(SELECT 1 FROM sanctions b WHERE b.user_id=u.id AND b.kind='ban' AND (b.ends_at IS NULL OR b.ends_at>UNIX_TIMESTAMP()))",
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
    if portal.is_some_and(|expected| role != expected) {
        return Ok(invalid());
    }
    replace_session(&app, &headers, Some((id, role))).await
}

async fn insert_account(db: &MySqlPool, handle: &str, role: Role, hash: &str) -> Result<i64> {
    let result = sqlx::query("INSERT IGNORE INTO users(handle,role,password_hash) VALUES(?,?,?)")
        .bind(handle)
        .bind(role.key())
        .bind(hash)
        .execute(db)
        .await?;
    if result.rows_affected() != 1 {
        return Err(Error::conflict("Nama pengguna sudah dipakai."));
    }
    i64::try_from(result.last_insert_id()).map_err(|_| Error::internal())
}

pub async fn register(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Credentials>,
) -> Result<Response> {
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
    let role = current(&app, &headers)
        .await?
        .and_then(|user| Role::parse(&user.role));
    let mut response = replace_session(&app, &headers, None).await?;
    let target = match role {
        Some(Role::GameMaster) => "/login/gm",
        Some(Role::Admin) => "/login/admin",
        _ => "/",
    };
    response
        .headers_mut()
        .insert(header::LOCATION, HeaderValue::from_static(target));
    Ok(response)
}

pub async fn add_account(db: &MySqlPool, role: Role, raw_handle: &str) -> Result<()> {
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

pub async fn reset_page(State(app): State<App>) -> Html<String> {
    let content = format!("<div class='auth-layout'><header class='section-head auth-masthead'><a href='/login' class='auth-back'>← Kembali ke Login</a><a class='brand' href='/'>GAME<strong>HUB</strong></a></header><article class='auth-panel'>{}<form method='post' action='/reset-password'>{}
     <label>Nama pengguna<input name='handle' required autocomplete='username'></label>
     <label>Kode pemulihan<input type='password' name='recovery' required maxlength='64' autocomplete='off'></label>
     <label>Kata sandi baru<input type='password' name='password' maxlength='128' required autocomplete='new-password'></label>
     <button>Reset Kata Sandi</button></form></article></div>",
     heading("AKUN LOKAL", "Reset Kata Sandi", "Gunakan kode pemulihan dari halaman profil."),csrf(&app));
    page(
        &app,
        None,
        "/reset-password",
        "Reset Kata Sandi",
        Feedback::default(),
        content,
    )
}

pub async fn recovery(
    State(app): State<App>,
    headers: HeaderMap,
    Form(form): Form<Token>,
) -> Result<Html<String>> {
    check_csrf(&app, &form.csrf)?;
    let user = current(&app, &headers)
        .await?
        .filter(|user| !user.is_demo)
        .ok_or_else(|| Error::bad("Masuk menggunakan akun lokal untuk membuat kode pemulihan."))?;
    let code = Uuid::new_v4().simple().to_string();
    let hash = code.clone();
    let hash = password_job(&app, move || hash_password(&hash)).await?;
    sqlx::query("UPDATE users SET reset_hash=? WHERE id=?")
        .bind(hash)
        .bind(user.id)
        .execute(&app.db)
        .await?;
    let content=format!("<article class='auth-panel'><h1>Kode Pemulihan</h1>
      <p>Simpan kode ini untuk reset kata sandi. Kode berlaku satu kali.</p><p><code>{code}</code></p>
      <a href='/member/profile'>Kembali ke Profil</a></article>");
    Ok(page(
        &app,
        Some(&user),
        "/account/recovery",
        "Kode Pemulihan",
        Feedback::default(),
        content,
    ))
}

#[derive(Deserialize)]
pub struct ResetForm {
    csrf: String,
    handle: String,
    recovery: String,
    password: String,
}

pub async fn reset(State(app): State<App>, Form(form): Form<ResetForm>) -> Result<Html<String>> {
    check_csrf(&app, &form.csrf)?;
    validate_password(&form.password)?;
    let handle = normalize_handle(&form.handle)?;
    let record: Option<(i64, String)> =
        sqlx::query_as("SELECT id,reset_hash FROM users WHERE handle=? AND reset_hash IS NOT NULL")
            .bind(handle)
            .fetch_optional(&app.db)
            .await?;
    let invalid = || Error::bad("Kode pemulihan atau nama pengguna tidak valid.");
    let (id, old_hash) = record.ok_or_else(invalid)?;
    let expected = old_hash.clone();
    let changed = password_job(&app, move || {
        let hash = PasswordHash::new(&expected).map_err(|_| Error::internal())?;
        if form.recovery.len() > 64
            || Argon2::default()
                .verify_password(form.recovery.as_bytes(), &hash)
                .is_err()
        {
            return Err(invalid());
        }
        hash_password(&form.password)
    })
    .await?;
    let mut tx = app.db.begin().await?;
    let updated =
        sqlx::query("UPDATE users SET password_hash=?,reset_hash=NULL WHERE id=? AND reset_hash=?")
            .bind(changed)
            .bind(id)
            .bind(old_hash)
            .execute(&mut *tx)
            .await?;
    if updated.rows_affected() != 1 {
        return Err(invalid());
    }
    sqlx::query("DELETE FROM sessions WHERE user_id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(page(&app,None,"/reset-password","Konfirmasi Reset Kata Sandi",Feedback::default(),
        "<article class='auth-panel'><h1>Kata Sandi Diperbarui</h1><a role='button' href='/login'>Kembali ke Login</a></article>".into()))
}

#[derive(Deserialize)]
pub struct SettingsForm {
    csrf: String,
    display_name: String,
    bio: String,
    theme: String,
    accent: String,
    motion: Option<String>,
}

const THEMES: &[(&str, &str)] = &[("dark","Gelap · Original"),("light","Terang"),("system","Ikuti sistem")];
const ACCENTS: &[(&str, &str)] = &[("cyan","Cyan"),("violet","Violet"),("green","Hijau"),("amber","Amber"),("rose","Rose"),("blue","Biru")];

fn preference_options(choices: &[(&str, &str)], value: &str) -> String {
    choices.iter().map(|(key,label)| format!("<option value='{key}'{}>{label}</option>",
        if *key == value { " selected" } else { "" })).collect()
}

pub async fn settings_page(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    use crate::views::layout::esc;
    let user = current(&app, &headers).await?.ok_or(Error(StatusCode::UNAUTHORIZED,"Masuk untuk mengatur akun."))?;
    let role = Role::parse(&user.role).unwrap_or(Role::Guest);
    let home = if role == Role::Member { "/member/profile" } else { role.home() };
    let security = if user.is_demo { "<p>Akun demo tidak mendukung perubahan kata sandi.</p>".to_owned() } else {
        format!("<form class='panel' method='post' action='/settings/password'><h2>Keamanan Akun</h2>{}
          <label>Kata sandi sekarang<input type='password' name='current' required maxlength='128' autocomplete='current-password'></label>
          <label>Kata sandi baru<input type='password' name='password' required maxlength='128' autocomplete='new-password'></label>
          <label>Ulangi kata sandi baru<input type='password' name='confirm' required maxlength='128' autocomplete='new-password'></label>
          <button>Ubah Kata Sandi</button></form>",csrf(&app))
    };
    let content = format!("{}<a class='filter-link' href='{home}'>← Kembali</a>
        <form class='panel' method='post' action='/settings'>{}
        <h2>Profil</h2><p>Username: {}</p>
        <label>Nama tampilan<input name='display_name' maxlength='64' value='{}' placeholder='Nama panggilan'></label>
        <label>Bio<textarea name='bio' maxlength='250' rows='3'>{}</textarea></label>
        <h2>Personalisasi Tampilan</h2><div class='form-grid'>
        <label>Mode warna<select name='theme' data-theme-choice>{}</select></label>
        <label>Warna aksen<select name='accent' data-accent-choice>{}</select></label></div>
        <label><input type='checkbox' name='motion' value='on' data-motion-choice{}> Aktifkan animasi ringan</label>
        <p class='subtle'>Pratinjau langsung. Preferensi disimpan ke akun setelah tombol Simpan ditekan.</p>
        <button>Simpan Pengaturan</button></form>{security}",
        heading("AKUN / PENGATURAN","Pengaturan Akun","Personalisasi profil, tampilan dan keamanan."),
        csrf(&app),esc(&user.handle),esc(&user.display_name),esc(&user.bio),
        preference_options(THEMES,&user.theme),preference_options(ACCENTS,&user.accent),
        if user.motion {" checked"} else {""});
    Ok(page(&app,Some(&user),"/settings","Pengaturan Akun",Feedback::default(),content))
}

pub async fn save_settings(State(app): State<App>, headers: HeaderMap, Form(form): Form<SettingsForm>) -> Result<Redirect> {
    check_csrf(&app,&form.csrf)?;
    let user = current(&app,&headers).await?.ok_or(Error(StatusCode::UNAUTHORIZED,"Masuk terlebih dahulu."))?;
    let name = form.display_name.trim();
    let bio = form.bio.trim();
    if name.chars().count()>64 || bio.chars().count()>250 || name.contains('\0') || bio.contains('\0')
        || !THEMES.iter().any(|(key,_)| *key==form.theme.as_str())
        || !ACCENTS.iter().any(|(key,_)| *key==form.accent.as_str()) {
        return Err(Error::bad("Pengaturan tidak valid."));
    }
    sqlx::query("INSERT INTO user_preferences(user_id,display_name,bio,theme,accent,motion) VALUES(?,?,?,?,?,?)
        ON DUPLICATE KEY UPDATE display_name=VALUES(display_name),bio=VALUES(bio),theme=VALUES(theme),accent=VALUES(accent),motion=VALUES(motion)")
        .bind(user.id).bind(name).bind(bio).bind(form.theme).bind(form.accent).bind(form.motion.is_some())
        .execute(&app.db).await?;
    Ok(Redirect::to("/settings"))
}

#[derive(Deserialize)]
pub struct ChangePassword {
    csrf: String,
    current: String,
    password: String,
    confirm: String,
}

pub async fn change_password(State(app): State<App>, headers: HeaderMap, Form(form): Form<ChangePassword>) -> Result<Redirect> {
    check_csrf(&app,&form.csrf)?;
    let user = current(&app,&headers).await?.ok_or(Error(StatusCode::UNAUTHORIZED,"Masuk terlebih dahulu."))?;
    if user.is_demo { return Err(Error::bad("Kata sandi akun demo tidak dapat diubah.")); }
    validate_password(&form.current)?;
    validate_password(&form.password)?;
    if form.password != form.confirm { return Err(Error::bad("Konfirmasi kata sandi tidak cocok.")); }
    let old: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id=? AND password_hash IS NOT NULL")
        .bind(user.id).fetch_one(&app.db).await?;
    let verify = old.clone();
    let new = password_job(&app,move || {
        let hash = PasswordHash::new(&verify).map_err(|_| Error::internal())?;
        if Argon2::default().verify_password(form.current.as_bytes(),&hash).is_err() {
            return Err(Error::bad("Kata sandi saat ini salah."));
        }
        hash_password(&form.password)
    }).await?;
    let mut tx = app.db.begin().await?;
    let changed = sqlx::query("UPDATE users SET password_hash=?,reset_hash=NULL WHERE id=? AND password_hash=?")
        .bind(new).bind(user.id).bind(old).execute(&mut *tx).await?;
    if changed.rows_affected()!=1 { return Err(Error::conflict("Kata sandi telah berubah. Muat ulang.")); }
    let session = token(&headers).ok_or(Error::bad("Sesi tidak tersedia."))?;
    sqlx::query("DELETE FROM sessions WHERE user_id=? AND token<>?").bind(user.id).bind(session.to_string()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Redirect::to("/settings"))
}
