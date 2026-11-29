use std::fmt::Write;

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
    format!("Rp {}", grouped(value))
}

pub fn grouped(value: i64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    grouped
}

const PUBLIC: &[(&str, &str)] = &[
    ("/", "Beranda"),
    ("/catalog", "Katalog Game"),
    ("/diskon-game", "Diskon"),
    ("/game-gratis", "Game Gratis"),
    ("/bandingkan-harga", "Bandingkan Harga"),
    ("/kalender", "Kalender"),
    ("/faq", "FAQ"),
];
const MEMBER: &[(&str, &str)] = &[
    ("/member", "Beranda"),
    ("/member/giveaways", "Komunitas & Giveaway"),
    ("/member/chat", "Live Chat"),
    ("/member/surveys", "Survei & Tukar Poin"),
    ("/member/wishlist", "Wishlist"),
    ("/member/ranking", "Peringkat"),
    ("/member/profile", "Profil"),
];
const GM: &[(&str, &str)] = &[
    ("/gm", "Approval Redeem"),
    ("/gm/moderation", "Moderasi & Giveaway"),
    ("/gm/stock", "Stok Game Key"),
    ("/gm/audit", "Audit Klaim User"),
];
const ADMIN: &[(&str, &str)] = &[
    ("/admin/analytics", "Trafik Web & Analitik"),
    ("/admin/surveys", "Survei Perusahaan"),
    ("/admin/catalog", "Kelola Katalog Game"),
    ("/admin", "Notifikasi game gratis"),
    ("/admin/bridge", "Python Logic"),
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
    let staff = path.starts_with("/admin") || path.starts_with("/gm");
    let navigation = match (role, staff) {
        (Role::Member, _) => MEMBER,
        (Role::GameMaster, true) => GM,
        (Role::Admin, true) => ADMIN,
        _ => PUBLIC,
    };
    let brand = "<a class='brand' href='/' aria-label='GameHub'><img src='/static/art/gamehub-mark.svg' alt='' width='23' height='23'>GAME<strong>HUB</strong></a>";
    let switcher = if app.demo {
        let mut form = format!("<form class='role-switch' method='post' action='/demo/guest' aria-label='Portal demo'>{}", csrf(app));
        for option in [Role::Guest, Role::Member, Role::GameMaster, Role::Admin] {
            let active = if option == role {
                " aria-current='true'"
            } else {
                ""
            };
            let _ = write!(
                form,
                "<button class='outline' formaction='/demo/{}'{active}>{}</button>",
                option.key(),
                option.label()
            );
        }
        form.push_str("</form>");
        form
    } else {
        String::new()
    };
    let session = match user {
        Some(user) if role == Role::Member => format!("<a class='tag accent' href='/member/surveys'>ϟ　{} Poin</a> <a class='tag' href='/member/notifications'>Notifikasi</a> {}", grouped(user.points), logout(app, "Keluar")),
        Some(_) if role != Role::Guest => logout(app, "Keluar"),
        _ => "<a class='tag' href='/login'>Masuk</a> <a class='tag accent' href='/register'>Daftar Gratis</a>".into(),
    };
    let nav = format!(
        "<nav class='portal-nav' aria-label='Navigasi portal'><ul>{}</ul></nav>",
        links(navigation, path)
    );
    let copy = if role == Role::Member {
        "Cari game atau misi survei..."
    } else {
        "Cari game Steam, Epic, GOG, atau promo gratis..."
    };
    let search = format!("<form class='nav-search' action='/catalog' method='get' role='search'><input type='search' name='q' maxlength='80' aria-label='Cari game' placeholder='{copy}'><button>Cari</button></form>");
    let content = with_feedback(feedback, content);
    let shell = if staff {
        let handle = user.map(|u| esc(&u.handle)).unwrap_or_default();
        let (label, qualifier, out) = if role == Role::Admin {
            (
                "Panel Administrator",
                "System Administrator",
                "Keluar ke Login Admin",
            )
        } else {
            (
                "Panel Game Master",
                "Game Master Lead",
                "Keluar ke Login GM",
            )
        };
        format!("<div class='staff-layout'><aside class='staff-nav'><div class='staff-brand'>{brand}<span>{label}</span></div>
            {nav}<div class='staff-foot'><p>{handle}<br>{qualifier}</p>{}{switcher}</div></aside>
            <main id='main' class='page-content'>{content}</main></div>",logout(app,out))
    } else {
        let nav_end = if role == Role::Member {
            user.map(|u| esc(&u.handle)).unwrap_or_default()
        } else {
            "Steam · Epic · GOG".into()
        };
        let (footnote, footer_link) = if role == Role::Member {
            (
                format!("GameHub · Member Portal ({nav_end})"),
                "<a href='/member/profile'>Pengaturan Akun</a>",
            )
        } else {
            (
                "GameHub · Portal Publik Non-Login".into(),
                "<a href='/login'>Masuk Akun Member</a>",
            )
        };
        format!("<header class='site-header'><div class='container site-bar'>{brand}{search}
            <div class='session'>{session}</div></div><div class='nav-rail'><div class='container nav-inner'>{nav}{switcher}<span>{nav_end}</span></div></div></header>
            <main id='main' class='container page-content'>{content}</main>
            <footer class='site-footer'><div class='container section-head'>{footnote}{footer_link}</div></footer>")
    };
    let title = esc(title);
    Html(format!("<!doctype html><html lang='id' data-theme='dark'><head><meta charset='utf-8'>
      <meta name='viewport' content='width=device-width,initial-scale=1'>
      <meta name='color-scheme' content='dark'><link rel='stylesheet' href='/theme?v=2'><script src='/gamehub-ui' defer></script>
      <title>{title} | GameHub</title></head><body><a class='skip' href='#main'>Lewati ke konten</a>{shell}</body></html>"))
}

fn logout(app: &App, label: &str) -> String {
    format!(
        "<form method='post' action='/logout'>{}<button class='outline'>{label}</button></form>",
        csrf(app)
    )
}

pub async fn script() -> impl axum::response::IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/javascript; charset=utf-8",
        )],
        r#"
const timers = document.querySelectorAll('[data-deadline]');
function tick() {
  timers.forEach((timer) => {
    const seconds = Math.max(0, Number(timer.dataset.deadline) - Math.floor(Date.now() / 1000));
    const values = [Math.floor(seconds / 86400), Math.floor(seconds / 3600) % 24, Math.floor(seconds / 60) % 60, seconds % 60];
    timer.textContent = seconds ? values.map((value, index) => String(value).padStart(2, '0') + 'hjmd'[index]).join(' ') : 'Sudah berakhir';
  });
}
if (timers.length) { tick(); window.setInterval(tick, 1000); }
document.querySelectorAll('[data-copy]').forEach((button) => {
  button.addEventListener('click', async () => {
    const input = document.getElementById(button.dataset.copy);
    const status = button.parentElement.querySelector('[role="status"]');
    try { await navigator.clipboard.writeText(input.value); status.textContent = 'Kode tersalin.'; }
    catch { input.select(); status.textContent = 'Kode dipilih. Salin dari papan klip perangkat.'; }
  });
});
"#,
    )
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
        "control" | "death-stranding" | "gta" | "cyberpunk" | "stardew" | "hades"
        | "elden-ring" | "celeste" => {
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
    format!("<span class='countdown' data-deadline='{end}' aria-label='Sisa waktu promo'></span>")
}

pub fn cards(games: &[Game]) -> String {
    if games.is_empty() {
        return "<p>Tidak ada game yang cocok dengan filter.</p>".to_owned();
    }
    let cards: String = games
        .iter()
        .map(|game| {
            let price = super::guest::current_price(game);
            let badge = super::guest::badge(game);
            let accent = if badge.starts_with('-') || game.expires_at.is_some() { " accent" } else { "" };
            format!(
                "<a class='game-card' href='/games/{}'>{}<div class='card-info'>
                 <span class='game-title'>{}</span><span class='subtle'>{} · {}</span>
                 <div class='section-head'><span class='game-price'>{price}</span><span class='tag{accent}'>{}</span></div></div></a>",
                game.id, artwork(game), esc(&game.title), esc(&game.platform), esc(&game.genre), esc(badge)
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
