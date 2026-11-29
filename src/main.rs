mod auth;
mod backend;
mod models;
mod page;

use std::{error::Error, io, net::SocketAddr, path::Path, sync::Arc};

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
    let demo = match args.as_slice() {
        [] => false,
        [flag] if flag == "--demo" => true,
        [command, role, handle] if command == "user-add" => {
            let role = Role::parse(role)
                .filter(|role| matches!(role, Role::Admin | Role::GameMaster))
                .ok_or_else(|| io::Error::other("Gunakan role admin atau gm."))?;
            let db = backend::db::open(Path::new("gamehub.db"), false)
                .await
                .map_err(|error| io::Error::other(error.1))?;
            auth::add_staff(&db, role, handle)
                .await
                .map_err(|error| io::Error::other(error.1))?;
            return Ok(());
        }
        _ => {
            return Err(io::Error::other(
                "Penggunaan: gamehub [--demo | user-add <admin|gm> <username>]",
            )
            .into())
        }
    };
    let path = Path::new(if demo {
        "gamehub-demo.db"
    } else {
        "gamehub.db"
    });
    let db = backend::db::open(path, demo)
        .await
        .map_err(|error| io::Error::other(error.1))?;
    let app = App {
        db,
        csrf: Uuid::new_v4().to_string(),
        demo,
        auth_slots: Arc::new(Semaphore::new(2)),
    };
    let router = Router::new()
        .route("/", get(page::guest::home))
        .route("/games/:id", get(page::guest::detail))
        .route("/countdown/:end", get(page::layout::countdown_frame))
        .route("/member", get(page::member::home))
        .route("/member/surveys", get(page::member::surveys))
        .route("/member/vault", get(page::member::vault))
        .route("/member/giveaways", get(page::member::giveaways))
        .route("/gm", get(page::gm::approval))
        .route("/gm/stock", get(page::gm::stock))
        .route("/gm/audit", get(page::gm::audit))
        .route("/admin", get(page::admin::promotions))
        .route("/admin/surveys", get(page::admin::surveys))
        .route("/admin/bridge", get(page::admin::bridge))
        .route("/theme", get(page::theme::stylesheet))
        .route("/login", get(auth::login_page).post(auth::login))
        .route("/register", get(auth::register_page).post(auth::register))
        .route("/logout", post(auth::logout))
        .route("/demo/:role", post(auth::switch))
        .merge(backend::api::routes())
        .nest_service(
            "/static",
            ServeDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/static")),
        )
        .fallback(|| async { models::Error::missing("Halaman tidak ditemukan.") })
        .layer(middleware::from_fn(local_only))
        .with_state(app);
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = TcpListener::bind(address).await?;
    println!(
        "GameHub {} · http://{address}",
        if demo { "(demo)" } else { "(akun lokal)" }
    );
    axum::serve(listener, router).await?;
    Ok(())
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
    let countdown = request.uri().path().starts_with("/countdown/");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    let policy = if countdown {
        "default-src 'none'; style-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'"
    } else {
        "default-src 'self'; img-src 'self' data:; script-src 'none'; style-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
    };
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(policy),
    );
    response
}
