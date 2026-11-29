use std::{
    fmt::Write,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::extract::Path;

use axum::response::Html;

use crate::models::{App, Feedback, Game, Role, User};

pub fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn csrf(app: &App) -> String {
    format!("<input type='hidden' name='csrf' value='{}'>", app.csrf)
}

pub fn rupiah(value: i64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    format!("Rp {grouped}")
}

const PUBLIC: &[(&str, &str)] = &[
    ("/", "Beranda"),
    ("/#katalog", "Katalog Game"),
    ("/?free=true#katalog", "Game Gratis"),
];
const MEMBER: &[(&str, &str)] = &[
    ("/member", "Beranda"),
    ("/member/giveaways", "Komunitas & Giveaway"),
    ("/member/surveys", "Survei & Tukar Poin"),
    ("/member/vault", "Brankas Key Aktivasi"),
    ("/#katalog", "Katalog Game"),
];
const GM: &[(&str, &str)] = &[
    ("/gm", "Approval Giveaway"),
    ("/gm/stock", "Stok Game Key"),
    ("/gm/audit", "Audit Klaim User"),
    ("/", "Katalog Publik"),
];
const ADMIN: &[(&str, &str)] = &[
    ("/admin", "Notif Otomatis Gratis"),
    ("/admin/surveys", "Survei Sponsor"),
    ("/admin/bridge", "Python OOP"),
    ("/", "Katalog Publik"),
];

fn links(items: &[(&str, &str)], path: &str) -> String {
    items
        .iter()
        .map(|(url, label)| {
            let active = if *url == path {
                " aria-current='page'"
            } else {
                ""
            };
            format!("<li><a href='{url}'{active}>{label}</a></li>")
        })
        .collect::<Vec<_>>()
        .join("")
}

fn notice(feedback: Feedback) -> &'static str {
    match feedback.notice.as_deref() {
        Some("survey") => "Jawaban tersimpan. Poin telah ditambahkan.",
        Some("redeem") => "Penukaran berhasil. Serial sudah tersedia di brankas.",
        Some("join") => "Pendaftaran diterima dan menunggu persetujuan Game Master.",
        Some("giveaway") => "Giveaway diterbitkan dan tersedia untuk Member.",
        Some("decision") => "Keputusan tersimpan. Member dapat melihat hasilnya.",
        Some("stock") => "Serial berhasil ditambahkan ke stok.",
        Some("promo") => "Promo diterbitkan dan langsung tampil di Beranda Guest.",
        Some("saved") => "Perubahan survei tersimpan.",
        _ => "",
    }
}

pub fn page(
    app: &App,
    user: Option<&User>,
    path: &str,
    title: &str,
    feedback: Feedback,
    content: String,
) -> Html<String> {
    let role = user
        .and_then(|user| Role::parse(&user.role))
        .unwrap_or(Role::Guest);
    let staff = matches!(role, Role::Admin | Role::GameMaster) && !matches!(path, "/" | "/games");
    let navigation = match (role, staff) {
        (Role::Member, _) => MEMBER,
        (Role::GameMaster, true) => GM,
        (Role::Admin, true) => ADMIN,
        _ => PUBLIC,
    };
    let brand = "<a class='brand' href='/' aria-label='GameHub'>GAME<strong>HUB</strong></a>";
    let session = if app.demo {
        let mut switcher = format!("<form class='role-switch' method='post' action='/demo/guest' aria-label='Portal demo'>{}<span class='tag'>Demo</span>", csrf(app));
        for option in [Role::Guest, Role::Member, Role::GameMaster, Role::Admin] {
            let active = if option == role {
                " aria-current='true'"
            } else {
                ""
            };
            write!(
                switcher,
                "<button class='outline' type='submit' formaction='/demo/{}'{active}>{}</button>",
                option.key(),
                option.label()
            )
            .unwrap();
        }
        switcher.push_str("</form>");
        switcher
    } else if let Some(user) = user {
        let account = esc(&user.handle);
        let label = if role == Role::Member {
            format!("{account} · {} PTS", user.points)
        } else {
            format!("{account} · {}", role.label())
        };
        format!("<a class='tag accent' href='{}'>{label}</a>
          <form method='post' action='/logout'>{}<button type='submit' class='secondary outline'>Keluar</button></form>",
          role.home(), csrf(app))
    } else {
        "<a role='button' class='secondary outline' href='/login'>Masuk</a>
         <a role='button' href='/register'>Daftar Member</a>"
            .to_owned()
    };
    let nav = format!(
        "<nav class='portal-nav' aria-label='Navigasi portal'><ul>{}</ul></nav>",
        links(navigation, path)
    );
    let content = with_feedback(feedback, content);
    let shell = if staff {
        format!(
            "<div class='container staff-layout'><aside class='staff-nav'>{nav}</aside>
            <main id='main' class='page-content'>{content}</main></div>"
        )
    } else {
        format!("<div class='container'>{nav}<main id='main' class='page-content'>{content}</main></div>")
    };
    let title = esc(title);
    Html(format!("<!doctype html><html lang='id' data-theme='dark'><head><meta charset='utf-8'>
      <meta name='viewport' content='width=device-width,initial-scale=1'>
      <meta name='color-scheme' content='dark'><link rel='stylesheet' href='/theme?v=1'>
      <title>{title} | GameHub</title></head>
      <body><header class='site-header'><div class='container site-bar'>
      {brand}<a class='skip' href='#main'>Lewati ke konten</a><div class='session'>{session}</div></div></header>
      {shell}<footer class='site-footer'><div class='container'>GameHub · {}</div></footer></body></html>",
      role.label()))
}

fn with_feedback(feedback: Feedback, content: String) -> String {
    let message = notice(feedback);
    if message.is_empty() {
        return content;
    }
    format!("<p class='notice' role='status'>{message}</p>{content}")
}

pub fn heading(context: &str, title: &str, description: &str) -> String {
    format!("<div class='page-title'><p class='eyebrow'>{context}</p><h1>{title}</h1><p>{description}</p></div>")
}

pub fn artwork(game: &Game) -> String {
    match game.art.as_str() {
        "control" | "death-stranding" | "gta" | "cyberpunk" | "stardew" | "hades" => {
            format!(
                "<img class='cover' src='/static/art/{}.png' alt='Sampul {}' width='460' height='215'>",
                game.art,
                esc(&game.title)
            )
        }
        _ => format!("<div class='cover cover-text'>{}</div>", esc(&game.title)),
    }
}

pub fn countdown(end: i64) -> String {
    format!("<iframe class='countdown' src='/countdown/{end}' title='Sisa waktu' loading='lazy'></iframe>")
}

pub async fn countdown_frame(Path(end): Path<i64>) -> Html<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64);
    let remaining = end.saturating_sub(now);
    let (refresh, text) = if remaining <= 0 {
        ("", "Sudah berakhir".to_owned())
    } else {
        let days = remaining / 86_400;
        let hours = remaining / 3_600 % 24;
        let minutes = remaining / 60 % 60;
        let seconds = remaining % 60;
        (
            "<meta http-equiv='refresh' content='1'>",
            format!("{days}h {hours:02}j {minutes:02}m {seconds:02}d"),
        )
    };
    Html(format!("<!doctype html><html lang='id' data-theme='dark'><head><meta charset='utf-8'><meta name='color-scheme' content='dark'>
        <link rel='stylesheet' href='/theme?v=1'><title>Sisa waktu</title>{refresh}</head><body class='countdown-body'><strong>{text}</strong></body></html>"))
}

pub fn cards(games: &[Game]) -> String {
    if games.is_empty() {
        return "<p>Tidak ada game yang cocok dengan filter.</p>".to_owned();
    }
    let cards: String = games
        .iter()
        .map(|game| {
            let price = if game.expires_at.is_some() {
                "<span>Gratis 100%</span>".to_owned()
            } else {
                rupiah(game.price)
            };
            format!(
                "<a class='game-card' href='/games/{}'>{}<div class='card-info'>
                 <span class='game-title'>{}</span><span class='subtle'>{} · {}</span>
                 <span class='game-price'>{price}</span></div></a>",
                game.id,
                artwork(game),
                esc(&game.title),
                esc(&game.platform),
                esc(&game.genre)
            )
        })
        .collect();
    format!("<div class='catalog'>{cards}</div>")
}

pub fn giveaway_status(status: &str) -> &'static str {
    match status {
        "approved" => "Disetujui",
        "rejected" => "Ditolak",
        _ => "Menunggu Game Master",
    }
}

pub fn action(text: &str, target: &str) -> String {
    format!("<a role='button' href='{target}'>{text}</a>")
}
