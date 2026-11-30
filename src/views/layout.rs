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

const PUBLIC: &[(&str, &str, &str)] = &[
    ("/", "Beranda", "home"),
    ("/catalog", "Katalog Game", "catalog"),
    ("/diskon-game", "Diskon", "discounts"),
    ("/game-gratis", "Game Gratis", "free"),
    ("/bandingkan-harga", "Bandingkan Harga", "compare"),
    ("/kalender", "Kalender", "calendar"),
    ("/faq", "FAQ", "faq"),
];
const MEMBER: &[(&str, &str, &str)] = &[
    ("/member", "Beranda", "home"),
    ("/member/giveaways", "Komunitas & Giveaway", "community"),
    ("/member/chat", "Live Chat", "chat"),
    ("/member/surveys", "Survei & Tukar Poin", "surveys"),
    ("/member/wishlist", "Wishlist", "wishlist"),
    ("/member/ranking", "Peringkat", "ranking"),
    ("/member/profile", "Profil", "profile"),
];
const GM: &[(&str, &str, &str)] = &[
    ("/gm", "Approval Redeem", "approval"),
    ("/gm/moderation", "Moderasi & Giveaway", "moderation"),
    ("/gm/stock", "Stok Game Key", "stock"),
    ("/gm/audit", "Audit Klaim User", "approval"),
];
const ADMIN: &[(&str, &str, &str)] = &[
    ("/admin/analytics", "Trafik Web & Analitik", "analytics"),
    ("/admin/surveys", "Survei Perusahaan", "sponsor"),
    ("/admin/accounts", "Manajemen Akun & Role", "accounts"),
    ("/admin/catalog", "Kelola Katalog Game", "catalog"),
    ("/admin", "Notifikasi game gratis", "free"),
    ("/admin/marketplace", "Integrasi Marketplace", "catalog"),
    ("/admin/bridge", "Python Logic", "stock"),
];

fn full_staff_navigation(role: Role, path: &str) -> String {
    let groups: &[(&str, &[(&str,&str,&str)])] = if role == Role::Admin {
        &[
            ("WORKSPACE",&[("/admin","Ringkasan","home"),("/admin/analytics","Analitik trafik","analytics")]),
            ("MARKETPLACE",&[("/admin/catalog","Katalog game","catalog"),("/admin/promotions","Publikasi promo","free"),("/admin/marketplace","Integrasi toko","compare")]),
            ("MANAJEMEN",&[("/admin/accounts","Akun & akses","accounts"),("/admin/surveys","Kampanye survei","sponsor"),("/admin/bridge","Python Logic","stock")]),
        ]
    } else {
        &[
            ("WORKSPACE",&[("/gm","Ringkasan","home"),("/gm/approval","Antrean approval","approval")]),
            ("KOMUNITAS",&[("/gm/moderation","Moderasi & giveaway","moderation")]),
            ("INVENTORI",&[("/gm/stock","Stok game key","stock"),("/gm/audit","Audit aktivitas","approval")]),
        ]
    };
    groups.iter().map(|(label,items)|format!("<div class='ops-nav-group'><span>{label}</span><ul>{}</ul></div>",links(items,path))).collect()
}

fn links(items: &[(&str, &str, &str)], path: &str) -> String {
    items
        .iter()
        .map(|(url, label, glyph)| {
            let active = if *url == path {
                " aria-current='page'"
            } else {
                ""
            };
            format!(
                "<li><a href='{url}'{active}>{}{label}</a></li>",
                icon(glyph)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

pub fn icon(name: &str) -> String {
    format!("<svg class='nav-icon' width='16' height='16' aria-hidden='true' focusable='false'><use href='/static/art/navigation.svg#{name}'></use></svg>")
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
    let staff = path.starts_with("/admin") || path.starts_with("/gm") || (path == "/settings" && matches!(role,Role::Admin|Role::GameMaster));
    let navigation = match (role, staff) {
        (Role::Member, _) => MEMBER,
        (Role::GameMaster, true) => GM,
        (Role::Admin, true) => ADMIN,
        _ => PUBLIC,
    };
    let member_mark = if role == Role::Member {
        "<small class='brand-role'>MEMBER</small>"
    } else {
        ""
    };
    let brand = format!("<a class='brand' href='/' aria-label='GameHub'><img src='/static/art/gamehub-mark.svg' alt='' width='23' height='23'>GAME<strong>HUB</strong>{member_mark}</a>");
    let demo_link = if app.demo && path != "/demo" {
        "<a class='demo-link' href='/demo'>Portal Demo</a>"
    } else {
        ""
    };
    let session = match user {
        Some(user) if role == Role::Member => format!("<a class='tag accent' href='/member/surveys'>{}{} Poin</a> <a class='tag' href='/member/notifications'>{}Notifikasi <span data-unread-count hidden class='unread-count'>0</span></a> {}", icon("points"), grouped(user.points), icon("notifications"), logout(app, "Keluar")),
        Some(_) if role != Role::Guest => logout(app, "Keluar"),
        _ => format!("<a class='tag' href='/login'>{}Masuk</a> <a class='tag accent' href='/register'>Daftar Gratis</a>",icon("signin")),
    };
    let mut navigation_links=links(navigation,path);
    if !staff && (app.full || path=="/marketplace") {
        navigation_links.push_str(&format!("<li><a href='/marketplace'{}>{}Marketplace</a></li>",if path=="/marketplace" {" aria-current='page'"}else{""},icon("catalog")));
    }
    let nav = format!("<nav class='portal-nav' aria-label='Navigasi portal'><ul>{navigation_links}</ul></nav>");
    let copy = if role == Role::Member {
        "Cari game atau misi survei..."
    } else {
        "Cari game Steam, Epic, GOG, atau promo gratis..."
    };
    let search_path = if app.full || path == "/marketplace" {"/marketplace"} else {"/catalog"};
    let search = format!("<form class='nav-search' action='{search_path}' method='get' role='search'><input type='search' name='q' maxlength='80' aria-label='Cari game' placeholder='{copy}'><button>Cari</button></form>");
    let content = with_feedback(feedback, content);
    let portal = role.key();
    let shell = if matches!(
        path,
        "/login" | "/login/gm" | "/login/admin" | "/register" | "/reset-password"
    ) {
        format!("<main id='main' class='auth-shell'>{content}</main>")
    } else if staff {
        let handle = user.map(|u| esc(&u.handle)).unwrap_or_default();
        let (label, qualifier, out, badge) = if role == Role::Admin {
            (
                "Panel Administrator",
                "System Administrator",
                "Keluar ke Login Admin",
                "ADMIN",
            )
        } else {
            (
                "Panel Game Master",
                "Game Master Lead",
                "Keluar ke Login GM",
                "GM",
            )
        };
        if app.full {
            let full_nav=full_staff_navigation(role,path);
            let display=user.map(|u|if u.display_name.is_empty(){esc(&u.handle)}else{esc(&u.display_name)}).unwrap_or_default();
            let initial=user.and_then(|u|u.handle.trim_start_matches('@').chars().next()).map(|c|esc(&c.to_uppercase().to_string())).unwrap_or_else(||"G".into());
            let workspace=if role==Role::Admin {"Store Operations"}else{"Community Operations"};
            format!("<div class='staff-layout full-staff' data-workspace='{portal}'><aside class='staff-nav ops-sidebar'><div class='ops-brand'>{brand}<span>FULL EDITION / {workspace}</span></div><nav class='portal-nav' aria-label='Navigasi operasional'>{full_nav}</nav>
                <div class='staff-foot ops-foot'><a href='/marketplace'>Buka storefront ↗</a><a href='/settings'>Pengaturan akun</a><div class='ops-account'><span class='ops-avatar'>{initial}</span><div><strong>{display}</strong><small>{qualifier}</small></div></div>{}</div></aside>
                <div class='ops-workspace'><header class='ops-topbar'><div><span>{workspace}</span><span class='ops-top-separator'>/</span><strong>{}</strong></div><span class='ops-role'>{badge}</span></header><main id='main' class='page-content'>{content}</main></div></div>",logout(app,"Keluar"),esc(title))
        } else {
            format!("<div class='staff-layout'><aside class='staff-nav'><div class='staff-brand'>{brand}<span class='staff-label'>{label}</span><span class='tag accent staff-badge'>{badge}</span></div>
            {nav}<div class='staff-foot'><p>{handle}<br>{qualifier}</p><p><a href='/settings'>Pengaturan Akun</a></p>{}{demo_link}</div></aside>
            <main id='main' class='page-content'>{content}</main></div>",logout(app,out))
        }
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
        format!("<header class='site-header' data-portal='{portal}'><div class='container site-bar'>{brand}{search}
            <div class='session'>{session}</div></div><div class='nav-rail'><div class='container nav-inner'>{nav}<span>{nav_end}</span></div></div></header>
            <main id='main' class='container page-content'>{content}</main>
            <footer class='site-footer'><div class='container section-head'>{footnote}<span class='actions'><a href='/marketplace'>Marketplace Live</a>{demo_link}{footer_link}</span></div></footer>")
    };
    let title = esc(title);
    let mode = match user.map(|u|u.theme.as_str()) { Some("light") => "light", Some("system") => "system", _ => "dark" };
    let accent = match user.map(|u|u.accent.as_str()) { Some("violet")=>"violet",Some("green")=>"green",Some("amber")=>"amber",Some("rose")=>"rose",Some("blue")=>"blue",_=>"cyan" };
    let motion = if user.is_some_and(|u|!u.motion) {"off"} else {"on"};
    Html(format!("<!doctype html><html lang='id' data-theme='dark' data-mode='{mode}' data-accent='{accent}' data-motion='{motion}'><head><meta charset='utf-8'>
      <meta name='viewport' content='width=device-width,initial-scale=1'>
      <meta name='color-scheme' content='dark'><link rel='preload' href='/static/fonts/jetbrains-mono-400.woff2' as='font' type='font/woff2' crossorigin><link rel='preload' href='/static/fonts/silkscreen-400.woff2' as='font' type='font/woff2' crossorigin><link rel='stylesheet' href='/theme?v=9'><script src='/gamehub-ui' defer></script>
      <title>{title} | GameHub</title></head><body><a class='skip' href='#main'>Lewati ke konten</a>{shell}</body></html>"))
}

pub fn demo_switcher(app: &App, role: Role) -> String {
    let mut form = format!(
        "<form class='role-switch' method='post' action='/demo/guest' aria-label='Portal demo'>{}",
        csrf(app)
    );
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
const themeChoice = document.querySelector('[data-theme-choice]');
const accentChoice = document.querySelector('[data-accent-choice]');
const motionChoice = document.querySelector('[data-motion-choice]');
if (themeChoice) themeChoice.addEventListener('change', () => document.documentElement.dataset.mode = themeChoice.value);
if (accentChoice) accentChoice.addEventListener('change', () => document.documentElement.dataset.accent = accentChoice.value);
if (motionChoice) motionChoice.addEventListener('change', () => document.documentElement.dataset.motion = motionChoice.checked ? 'on' : 'off');
document.querySelectorAll('[data-store-cover]').forEach(img=>{
  img.addEventListener('error',()=>img.remove(),{once:true});
  if(img.complete && img.naturalWidth===0)img.remove();
});
const unread = document.querySelector('[data-unread-count]');
if (unread) {
  let previous = null;
  let busy = false;
  async function refreshUnread() {
    if (busy || document.hidden) return;
    busy = true;
    try {
      const res = await fetch('/api/member/notifications/unread', {cache:'no-store'});
      if (!res.ok) return;
      const data = await res.json();
      const count = Number(data.count);
      if (!Number.isFinite(count)) return;
      unread.textContent = count > 99 ? '99+' : String(count);
      unread.hidden = count === 0;
      if (previous !== null && count > previous) {
        const toast = document.createElement('a');
        toast.className = 'notification-toast';
        toast.href = '/member/notifications';
        toast.setAttribute('role','status');
        toast.textContent = (count-previous) + ' notifikasi baru — Buka';
        document.querySelector('.notification-toast')?.remove();
        document.body.append(toast);
        setTimeout(() => toast.remove(), 6500);
      }
      previous = count;
    } catch {} finally { busy = false; }
  }
  refreshUnread();
  setInterval(refreshUnread, 15000);
  document.addEventListener('visibilitychange',refreshUnread);
}
const timers = document.querySelectorAll('[data-deadline]');
function tick() {
  timers.forEach((timer) => {
    const seconds = Math.max(0, Number(timer.dataset.deadline) - Math.floor(Date.now() / 1000));
    const values = [Math.floor(seconds / 86400), Math.floor(seconds / 3600) % 24, Math.floor(seconds / 60) % 60, seconds % 60];
    timer.textContent = seconds ? values.map((value, index) => String(value).padStart(2, '0') + 'hjmd'[index]).join(' ') : 'Sudah berakhir';
  });
}
if (timers.length) { tick(); window.setInterval(tick, 1000); }
const chatFeed = document.querySelector('[data-chat-feed]');
if (chatFeed) {
  chatFeed.scrollTop = chatFeed.scrollHeight;
  async function refreshChat() {
    try {
      if (document.hidden) return;
      const response = await fetch(location.href, {cache: 'no-store'});
      if (!response.ok) return;
      const next = new DOMParser().parseFromString(await response.text(), 'text/html');
      const atBottom = chatFeed.scrollHeight - chatFeed.scrollTop - chatFeed.clientHeight < 32;
      for (const selector of ['[data-chat-feed]', '[data-chat-presence]', '[data-chat-count]']) {
        const current = document.querySelector(selector);
        const incoming = next.querySelector(selector);
        if (incoming && current.innerHTML !== incoming.innerHTML && !current.contains(document.activeElement)) {
          current.replaceChildren(...incoming.childNodes);
        }
      }
      if (atBottom) chatFeed.scrollTop = chatFeed.scrollHeight;
    } catch {}
    finally { setTimeout(refreshChat, 2500); }
  }
  setTimeout(refreshChat, 2500);
}
document.querySelectorAll('[data-promo-image]').forEach((input) => {
  const preview = input.closest('form').querySelector('[data-image-preview]');
  let url;
  input.addEventListener('change', () => {
    if (url) URL.revokeObjectURL(url);
    const file = input.files[0];
    input.setCustomValidity(file && file.size > 786432 ? 'Ukuran gambar maksimal 768 KB.' : '');
    preview.hidden = !file || !input.validity.valid;
    if (!preview.hidden) {
      url = URL.createObjectURL(file);
      preview.src = url;
    } else {
      preview.removeAttribute('src');
    }
  });
});
document.querySelectorAll('[data-gallery]').forEach((gallery) => {
  const modal = gallery.querySelector('dialog');
  const slides = Array.from(gallery.querySelectorAll('.gallery-open [data-slide]'));
  const modalSlides = Array.from(modal.querySelectorAll('[data-slide]'));
  let position = 0;
  function render() {
    for (const [index, slide] of slides.entries()) {
      slide.hidden = index !== position;
      modalSlides[index].hidden = index !== position;
    }
    gallery.querySelectorAll('[data-gallery-count]').forEach((counter) => {
      counter.textContent = `${position + 1} / ${slides.length}`;
    });
    modal.querySelector('[data-gallery-title]').textContent = slides[position].dataset.slide;
  }
  function move(delta) {
    position = (position + delta + slides.length) % slides.length;
    render();
  }
  gallery.querySelectorAll('[data-gallery-prev]').forEach((button) => button.addEventListener('click', () => move(-1)));
  gallery.querySelectorAll('[data-gallery-next]').forEach((button) => button.addEventListener('click', () => move(1)));
  gallery.querySelector('[data-gallery-open]').addEventListener('click', () => modal.showModal());
  gallery.querySelector('[data-gallery-close]').addEventListener('click', () => modal.close());
});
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
    if game.uploaded_art {
        return format!(
            "<img class='cover' src='/games/{}/image' alt='Sampul {}' width='460' height='215'>",
            game.id,
            esc(&game.title)
        );
    }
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
