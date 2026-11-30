use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use sqlx::{FromRow, MySqlPool};

#[derive(Clone)]
pub struct App {
    pub db: MySqlPool,
    pub csrf: String,
    pub demo: bool,
    pub full: bool,
    pub database_url: String,
    pub image_slots: std::sync::Arc<tokio::sync::Semaphore>,
    pub auth_slots: std::sync::Arc<tokio::sync::Semaphore>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Guest,
    Member,
    GameMaster,
    Admin,
}

impl Role {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "guest" => Self::Guest,
            "member" => Self::Member,
            "gm" => Self::GameMaster,
            "admin" => Self::Admin,
            _ => return None,
        })
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Guest => "guest",
            Self::Member => "member",
            Self::GameMaster => "gm",
            Self::Admin => "admin",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Guest => "Guest",
            Self::Member => "Member",
            Self::GameMaster => "Game Master",
            Self::Admin => "Admin",
        }
    }
    pub fn home(self) -> &'static str {
        match self {
            Self::Guest => "/",
            Self::Member => "/member",
            Self::GameMaster => "/gm",
            Self::Admin => "/admin",
        }
    }
}

#[derive(FromRow)]
pub struct User {
    pub id: i64,
    pub handle: String,
    pub role: String,
    pub points: i64,
    pub is_demo: bool,
    pub display_name: String,
    pub bio: String,
    pub theme: String,
    pub accent: String,
    pub motion: bool,
}

#[derive(FromRow)]
pub struct Game {
    pub uploaded_art: bool,
    pub id: i64,
    pub title: String,
    pub platform: String,
    pub genre: String,
    pub description: String,
    pub art: String,
    pub price: i64,
    pub normal_price: Option<i64>,
    pub promo_label: String,
    pub ram: i64,
    pub vram: i64,
    pub cores: i64,
    pub storage: i64,
    pub expires_at: Option<i64>,
}

#[derive(FromRow)]
pub struct Survey {
    pub id: i64,
    pub sponsor: String,
    pub title: String,
    pub question: String,
    pub points: i64,
    pub active: bool,
}

#[derive(Default, serde::Deserialize)]
pub struct Feedback {
    pub notice: Option<String>,
}

pub struct Error(pub StatusCode, pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn bad(message: &'static str) -> Self {
        Self(StatusCode::BAD_REQUEST, message)
    }
    pub fn missing(message: &'static str) -> Self {
        Self(StatusCode::NOT_FOUND, message)
    }
    pub fn conflict(message: &'static str) -> Self {
        Self(StatusCode::CONFLICT, message)
    }
    pub fn internal() -> Self {
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Operasi gagal. Coba kembali.",
        )
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        eprintln!("MySQL: {error}");
        Self::internal()
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let Self(status, message) = self;
        (status, axum::response::Html(format!(
            "<!doctype html><html lang='id' data-theme='dark'><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><meta name='color-scheme' content='dark'><link rel='stylesheet' href='/theme?v=1'><title>GameHub</title><main class='container page-content'><section class='panel'><h1>{}</h1><p>{}</p><a href='/'>Kembali ke Beranda</a></section></main></html>",
            status.as_u16(), message
        ))).into_response()
    }
}
