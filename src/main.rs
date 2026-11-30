mod auth;
mod db;
mod models;
mod marketplace;
mod routes;
mod views;

use std::{error::Error, io, net::SocketAddr, sync::Arc};

use axum::{
    extract::Request,
    http::{header, HeaderValue, StatusCode, Version},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use tokio::{net::TcpListener, sync::Semaphore};
use tower_http::services::ServeDir;
use uuid::Uuid;

use crate::models::{App, Role};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let demo = args.as_slice() == ["--demo"];
    let full = args.as_slice() == ["--full"] || args.as_slice() == ["--live"];
    let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        if demo {
            db::DEMO_DATABASE_URL
        } else {
            db::DEFAULT_DATABASE_URL
        }
        .to_owned()
    });
    match args.as_slice() {
        [] => {}
        [flag] if flag == "--live" || flag == "--full" || flag == "--demo" => {}
        [command, role, handle] if command == "user-add" => {
            let role = Role::parse(role)
                .filter(|role| *role != Role::Guest)
                .ok_or_else(|| io::Error::other("Gunakan role member, gm, atau admin."))?;
            let db = db::open(&database_url, false)
                .await
                .map_err(|error| io::Error::other(error.1))?;
            auth::add_account(&db, role, handle)
                .await
                .map_err(|error| io::Error::other(error.1))?;
            return Ok(());
        }
        _ => {
            return Err(io::Error::other(
                "Penggunaan: gamehub [--demo | --full | --live | user-add <member|gm|admin> <username>]",
            )
            .into())
        }
    }
    let db = db::open(&database_url, demo)
        .await
        .map_err(|error| io::Error::other(error.1))?;
    let app = App {
        db,
        database_url,
        csrf: Uuid::new_v4().to_string(),
        demo,
        full,
        auth_slots: Arc::new(Semaphore::new(2)),
        image_slots: Arc::new(Semaphore::new(2)),
    };
    if app.full && !app.demo { tokio::spawn(marketplace::worker(app.clone())); }
    let router = Router::new()
        .route("/", get(views::guest::home))
        .route("/local", get(views::guest::local_home))
        .route("/catalog", get(views::guest::catalog))
        .route("/marketplace", get(marketplace::public_page))
        .route("/admin/marketplace", get(marketplace::admin_page))
        .route("/admin/marketplace/sync", post(marketplace::sync_now))
        .route("/api/member/notifications/unread", get(marketplace::unread))
        .route("/api/member/notifications/read-all", post(marketplace::read_all))
        .route("/game-gratis", get(views::guest::free))
        .route("/diskon-game", get(views::guest::discounts))
        .route("/bandingkan-harga", get(views::guest::compare))
        .route("/kalender", get(views::guest::calendar))
        .route("/faq", get(views::guest::faq))
        .route("/games/:id", get(views::guest::detail))
        .route("/games/:id/image", get(routes::promo_image))
        .route("/gamehub-ui", get(views::layout::script))
        .route("/member", get(views::member::home))
        .route("/member/wishlist", get(views::member::wishlist))
        .route("/member/ranking", get(views::member::ranking))
        .route("/member/profile", get(views::member::profile))
        .route("/member/notifications", get(views::member::notifications))
        .route("/member/chat", get(views::member::chat))
        .route("/member/surveys", get(views::member::surveys))
        .route("/member/vault", get(views::member::vault))
        .route("/member/giveaways", get(views::member::giveaways))
        .route("/gm", get(views::full::gm_home))
        .route("/gm/approval", get(views::gm::approval))
        .route("/gm/moderation", get(views::gm::moderation))
        .route("/gm/stock", get(views::gm::stock))
        .route("/gm/audit", get(views::gm::audit))
        .route("/admin", get(views::full::admin_home))
        .route("/admin/promotions", get(views::admin::promotions))
        .route("/admin/analytics", get(views::admin::analytics))
        .route("/admin/catalog", get(views::admin::catalog))
        .route("/admin/surveys", get(views::admin::surveys))
        .route("/admin/bridge", get(views::admin::bridge))
        .route("/admin/accounts", get(views::admin::accounts))
        .route("/theme", get(views::theme::stylesheet))
        .route("/login", get(auth::login_page).post(auth::login))
        .route("/login/:portal", get(auth::staff_login_page))
        .route("/register", get(auth::register_page).post(auth::register))
        .route("/settings", get(auth::settings_page).post(auth::save_settings))
        .route("/settings/password", post(auth::change_password))
        .route("/logout", post(auth::logout))
        .route("/reset-password", get(auth::reset_page).post(auth::reset))
        .route("/account/recovery", post(auth::recovery))
        .route("/demo", get(auth::demo_page))
        .route("/demo/:role", post(auth::switch))
        .merge(routes::routes())
        .nest_service(
            "/static",
            ServeDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/static")),
        )
        .fallback(|| async { models::Error::missing("Halaman tidak ditemukan.") })
        .layer(middleware::from_fn_with_state(app.clone(), record_traffic))
        .layer(middleware::from_fn(local_only))
        .with_state(app);
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = TcpListener::bind(address).await?;
    println!(
        "GameHub {} · http://{address}",
        if demo { "(demo)" } else if full { "(Full · marketplace live)" } else { "(Standard · katalog lokal)" }
    );
    axum::serve(listener, router).await?;
    Ok(())
}

async fn record_traffic(
    axum::extract::State(app): axum::extract::State<App>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    let track = request.method() == axum::http::Method::GET
        && (matches!(
            path.as_str(),
            "/" | "/catalog"
                | "/marketplace"
                | "/local"
                | "/game-gratis"
                | "/diskon-game"
                | "/bandingkan-harga"
                | "/kalender"
                | "/faq"
        ) || (path.starts_with("/games/") && !path.ends_with("/image")));
    let response = next.run(request).await;
    if track && response.status().is_success() {
        let recorded = async {
            let mut tx = app.db.begin().await?;
            sqlx::query("INSERT INTO traffic(path,hits) VALUES(?,1) ON DUPLICATE KEY UPDATE hits=hits+1")
                .bind(path).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO traffic_daily(day,hits) VALUES(DATE(UTC_TIMESTAMP()+INTERVAL 7 HOUR),1) ON DUPLICATE KEY UPDATE hits=hits+1")
                .execute(&mut *tx).await?;
            tx.commit().await
        }.await;
        if let Err(error) = recorded {
            eprintln!("Trafik: {error}");
        }
    }
    response
}

async fn local_only(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    let authority = request
        .uri()
        .authority()
        .map(|authority| authority.as_str());
    let valid_hosts = ["127.0.0.1:3000", "localhost:3000"];
    let provided = match (host, authority) {
        (Some(host), Some(authority)) if !host.eq_ignore_ascii_case(authority) => None,
        (None, Some(_)) if request.version() == Version::HTTP_11 => None,
        (host, authority) => host.or(authority),
    };
    if !provided.is_some_and(|host| {
        valid_hosts
            .iter()
            .any(|candidate| host.eq_ignore_ascii_case(candidate))
    }) {
        return (
            StatusCode::BAD_REQUEST,
            "Buka http://127.0.0.1:3000 untuk menggunakan GameHub.",
        )
            .into_response();
    }
    if request.method() == axum::http::Method::POST {
        let expected = format!("http://{}", provided.unwrap_or_default());
        let origin = request.headers().get(header::ORIGIN);
        let cross_origin = request
            .headers()
            .get("sec-fetch-site")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| matches!(value, "cross-site" | "same-site"));
        if cross_origin
            || origin.is_some_and(|value| value.to_str().ok() != Some(expected.as_str()))
        {
            return (
                StatusCode::FORBIDDEN,
                "Permintaan harus berasal dari GameHub lokal.",
            )
                .into_response();
        }
    }
    // Cache bundled assets only; account pages and uploaded artwork remain private.
    let bundled_asset = (request.method() == axum::http::Method::GET
        || request.method() == axum::http::Method::HEAD)
        && request.uri().path().starts_with("/static/");
    let mut response = next.run(request).await;
    let cache = if bundled_asset && (response.status().is_success()
        || response.status() == StatusCode::NOT_MODIFIED) {
        "public, max-age=3600"
    } else {
        "no-store"
    };
    let headers = response.headers_mut();
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static(cache));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    let policy = "default-src 'self'; img-src 'self' data: blob: https://cdn.akamai.steamstatic.com https://cdn.cloudflare.steamstatic.com https://shared.akamai.steamstatic.com https://shared.fastly.steamstatic.com https://shared.cloudflare.steamstatic.com https://cdn.fastly.steamstatic.com https://store.akamai.steamstatic.com https://store.fastly.steamstatic.com https://store.cloudflare.steamstatic.com https://images.gog-statics.com https://cdn1.epicgames.com https://cdn2.unrealengine.com https://cdn1.unrealengine.com; script-src 'self'; style-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(policy),
    );
    response
}
