use std::fmt::Write;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Html,
};
use serde::Deserialize;
use sqlx::FromRow;

use super::layout::{action, artwork, cards, countdown, csrf, esc, heading, page, rupiah};
use crate::{
    auth, db,
    models::{App, Error, Feedback, Game, Result},
};

#[derive(Default, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    q: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    genre: String,
    #[serde(default)]
    free: bool,
    #[serde(default)]
    kind: String,
}

pub async fn home(
    State(app): State<App>,
    headers: HeaderMap,
    Query(filter): Query<Catalog>,
) -> Result<Html<String>> {
    catalog_page(app, headers, filter, "/").await
}

pub async fn catalog(
    State(app): State<App>,
    headers: HeaderMap,
    Query(filter): Query<Catalog>,
) -> Result<Html<String>> {
    catalog_page(app, headers, filter, "/catalog").await
}

pub async fn free(
    State(app): State<App>,
    headers: HeaderMap,
    Query(mut filter): Query<Catalog>,
) -> Result<Html<String>> {
    filter.free = true;
    catalog_page(app, headers, filter, "/game-gratis").await
}

pub async fn discounts(
    State(app): State<App>,
    headers: HeaderMap,
    Query(mut filter): Query<Catalog>,
) -> Result<Html<String>> {
    filter.kind = "discount".into();
    catalog_page(app, headers, filter, "/diskon-game").await
}

async fn catalog_page(
    app: App,
    headers: HeaderMap,
    filter: Catalog,
    path: &str,
) -> Result<Html<String>> {
    if !matches!(
        filter.platform.as_str(),
        "" | "Epic Games" | "Steam" | "GOG"
    ) {
        return Err(Error::bad("Platform tidak dikenal."));
    }
    let user = auth::current(&app, &headers).await?;
    let query: String = filter.q.trim().chars().take(80).collect();
    let mut games = db::games(&app.db, &query, &filter.platform).await?;
    games.retain(|game| {
        (!filter.free || game.expires_at.is_some())
            && (filter.genre.is_empty()
                || game
                    .genre
                    .to_lowercase()
                    .contains(&filter.genre.to_lowercase()))
            && match filter.kind.as_str() {
                "discount" => game.promo_label.starts_with('-') || game.expires_at.is_some(),
                "normal" => game.promo_label == "Normal" && game.expires_at.is_none(),
                _ => true,
            }
    });
    let home = path == "/" && query.is_empty();
    let hero = if home {
        db::featured(&app.db)
            .await?
            .as_ref()
            .map(hero)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let (title, context, description) = match path {
        "/game-gratis" => ("Game Gratis dari Marketplace", "BERANDA / INFO GAME GRATIS MARKETPLACE", "Daftar game resmi yang sedang gratis diklaim di Epic Games Store dan Steam minggu ini."),
        "/diskon-game" => ("Diskon Game Marketplace", "BERANDA / DISKON GAME", ""),
        "/catalog" => ("Katalog Game PC Lengkap", "BERANDA / KATALOG GAME", "Jelajahi game berdasarkan genre, platform Steam atau Epic Games, dan status harga terbaru."),
        _ if !query.is_empty() => ("Hasil Pencarian Game", "BERANDA / PENCARIAN", ""),
        _ => ("Game diskon, gratis & katalog PC", "BERANDA PUBLIK / TEMUKAN GAME", "Pantau harga Steam & Epic Games, cek spesifikasi PC, atau masuk untuk ikut survei poin & giveaway."),
    };
    let options = select_options(
        &["Epic Games", "Steam", "GOG"],
        &filter.platform,
        "Semua Platform",
    );
    let genres = select_options(
        &["RPG", "Action", "Roguelike", "Strategy"],
        &filter.genre,
        "Semua Genre",
    );
    let filter_bar = format!("<section class='filter-strip'><div class='actions'>
      <a class='filter-link' href='/'>Semua</a><a class='filter-link' href='/diskon-game'>Diskon</a>
      <a class='filter-link' href='/game-gratis'>Game gratis</a><a class='filter-link' href='/?kind=normal#katalog'>Harga normal</a>
      </div><form class='actions' method='get' action='{path}#katalog'><input type='hidden' name='q' value='{}'>
      <input type='hidden' name='kind' value='{}'><input type='hidden' name='free' value='{}'>
      <select name='genre' aria-label='Genre'>{genres}</select><select name='platform' aria-label='Platform'>{options}</select>
      <button class='outline' type='submit'>Filter</button></form></section>",
      esc(&query), esc(&filter.kind), filter.free);
    let displayed = if home
        && filter.kind.is_empty()
        && filter.platform.is_empty()
        && filter.genre.is_empty()
        && !filter.free
    {
        &games[..games.len().min(4)]
    } else {
        &games[..]
    };
    let grid = if path == "/diskon-game" {
        discount_table(displayed)
    } else {
        cards(displayed)
    };
    let guest_box = if home && user.is_none() {
        "<aside class='panel guest-cta'><div><h3>Ingin tukar poin survei jadi game gratis & ikut giveaway komunitas?</h3>
        <p>Fitur Survei Perusahaan, Redeem Game Key via Game Master, dan Forum Komunitas khusus untuk member yang sudah login.</p></div>
        <div class='actions'><a role='button' href='/login'>Masuk Akun Gamer</a><a role='button' class='outline' href='/register'>Daftar Gratis</a></div></aside>"
    } else {
        ""
    };
    let subhead = if home {
        "<div class='section-head'><h2>Rekomendasi Pilihan</h2><a href='/catalog'>Lihat seluruh katalog</a></div>"
    } else {
        ""
    };
    let content = format!(
        "{}{hero}{filter_bar}<section id='katalog'>{subhead}{grid}</section>{guest_box}",
        heading(context, title, description)
    );
    Ok(page(
        &app,
        user.as_ref(),
        path,
        title,
        Feedback::default(),
        content,
    ))
}

fn select_options(values: &[&str], current: &str, label: &str) -> String {
    let mut options = format!("<option value=''>{label}</option>");
    for value in values {
        let selected = if *value == current { " selected" } else { "" };
        let _ = write!(
            options,
            "<option value='{value}'{selected}>{value}</option>"
        );
    }
    options
}

pub fn badge(game: &Game) -> &str {
    if game.expires_at.is_some() {
        "GRATIS 100%"
    } else {
        &game.promo_label
    }
}

pub fn current_price(game: &Game) -> String {
    if game.expires_at.is_some() {
        "GRATIS".into()
    } else if game.promo_label == "Stok Key" {
        "500 Poin".into()
    } else {
        rupiah(game.price)
    }
}

fn hero(game: &Game) -> String {
    let timer = game.expires_at.map(countdown).unwrap_or_default();
    let normal = game.normal_price.map(rupiah).unwrap_or_default();
    format!("<section class='panel hero'>{}<div><p class='actions'><span class='tag'>SOROTAN HARI INI</span>
      <strong class='tag accent'>{}</strong></p><h2>{}</h2><p>{}</p>
      <div class='price-line'><strong>{}</strong><del>{normal}</del><span class='subtle'>Platform: {}</span>{timer}</div>
      <div class='actions'>{}<a role='button' class='outline' href='/diskon-game'>Semua diskon</a></div></div></section>",
      artwork(game), esc(badge(game)), esc(&game.title), esc(&game.description), current_price(game), esc(&game.platform),
      action("Lihat detail & spesifikasi", &format!("/games/{}", game.id)))
}

fn discount_table(games: &[Game]) -> String {
    let rows: String = games.iter().map(|game| format!(
        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><a href='/games/{}'>Lihat</a></td></tr>",
        esc(&game.title), esc(&game.platform), game.expires_at.map(countdown).unwrap_or_else(||"Cek di toko".into()),
        game.normal_price.map(rupiah).unwrap_or_else(||"—".into()), current_price(game), esc(badge(game)), game.id
    )).collect();
    format!("<div class='table-wrap panel'><table><thead><tr><th>Judul Game</th><th>Platform</th><th>Periode Diskon</th>
    <th>Harga Normal</th><th>Harga Diskon</th><th>Potongan</th><th>Detail</th></tr></thead><tbody>{rows}</tbody></table></div>")
}

#[derive(Default, Deserialize)]
pub struct Specs {
    os: Option<String>,
    cpu: Option<String>,
    gpu: Option<String>,
    ram: Option<i64>,
    storage: Option<i64>,
}

#[derive(FromRow)]
struct Spec {
    tier: String,
    os: String,
    cpu: String,
    gpu: String,
    ram: i64,
    storage: i64,
    storage_label: String,
    directx: String,
}

impl Spec {
    fn matches(&self, input: &Specs, minimum: &Self, recommended: &Self) -> bool {
        let eq = |user: Option<&str>, required: &str| {
            user.is_some_and(|value| value.trim().eq_ignore_ascii_case(required))
        };
        let at_least = self.tier == "minimum";
        eq(input.os.as_deref(), &self.os)
            && (eq(input.cpu.as_deref(), &self.cpu)
                || (at_least && eq(input.cpu.as_deref(), &recommended.cpu)))
            && (eq(input.gpu.as_deref(), &self.gpu)
                || (at_least && eq(input.gpu.as_deref(), &recommended.gpu)))
            && input.ram.is_some_and(|n| n >= self.ram)
            && input.storage.is_some_and(|n| n >= self.storage)
            && (at_least || self.ram >= minimum.ram)
    }
}

pub async fn detail(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(input): Query<Specs>,
) -> Result<Html<String>> {
    let game = db::game(&app.db, id).await?;
    let user = auth::current(&app, &headers).await?;
    let data: Vec<Spec> = sqlx::query_as(
        "SELECT tier,os,cpu,gpu,ram,storage,storage_label,directx FROM game_specs WHERE game_id=?",
    )
    .bind(id)
    .fetch_all(&app.db)
    .await?;
    let specs = match (data.iter().find(|s| s.tier == "minimum"), data.iter().find(|s| s.tier == "recommended")) {
        (Some(min), Some(rec)) => specifications(id, min, rec, &input),
        _ => "<section id='kompatibilitas' class='panel'><h2>Spesifikasi PC</h2><p>Spesifikasi PC belum tersedia untuk game ini.</p></section>".into(),
    };
    let store = match game.platform.as_str() {
        "Steam" => "https://store.steampowered.com/search/?term=",
        "Epic Games" => "https://store.epicgames.com/browse?q=",
        _ => "https://www.gog.com/en/games?query=",
    };
    let title_query: String = game
        .title
        .bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                char::from(c).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect();
    let wishlist = if user.as_ref().is_some_and(|u| u.role == "member") {
        format!("<form method='post' action='/api/member/wishlist/{id}'>{}<button class='outline'>Simpan ke Wishlist</button></form>", csrf(&app))
    } else {
        "<a role='button' class='outline' href='/login'>Masuk untuk Simpan ke Wishlist</a>".into()
    };
    let content = format!("{}<div class='actions'><a class='filter-link' href='/catalog'>← Kembali</a>
        <a class='filter-link' href='#kompatibilitas'>Cek spesifikasi PC</a><a class='filter-link' href='#ulasan'>Baca ulasan</a></div>
        <section class='panel hero'>{}<div><p class='actions'><span class='tag'>{}</span><strong class='tag accent'>{}</strong></p>
        <h2>{}</h2><p>{}</p><p>Genre · {}</p>
        <div class='price-line'><strong>{}</strong><del>{}</del>{}</div>
        <div class='actions'><a role='button' href='{store}{title_query}' target='_blank' rel='noopener noreferrer'>Buka di Marketplace Asal</a>{wishlist}</div></div></section>
        {specs}<section class='panel' id='ulasan'><h2>Ulasan Game</h2><p>Belum ada ulasan.</p></section>",
        heading(&format!("BERANDA / DETAIL GAME / {}", esc(&game.title).to_uppercase()), &esc(&game.title), ""),
        artwork(&game), esc(&game.platform), esc(badge(&game)), esc(&game.title), esc(&game.description), esc(&game.genre),
        current_price(&game), game.normal_price.map(rupiah).unwrap_or_default(), game.expires_at.map(countdown).unwrap_or_default());
    Ok(page(
        &app,
        user.as_ref(),
        "/games",
        &game.title,
        Feedback::default(),
        content,
    ))
}

fn specifications(id: i64, min: &Spec, rec: &Spec, input: &Specs) -> String {
    let status = if input.os.is_none() {
        ""
    } else if rec.matches(input, min, rec) {
        "Memenuhi rekomendasi."
    } else if min.matches(input, min, rec) {
        "Memenuhi spesifikasi minimum."
    } else {
        "Input belum memenuhi profil yang tersedia. Model CPU atau GPU di luar daftar memerlukan verifikasi terpisah."
    };
    let rows = [
        ("OS", esc(&min.os), esc(&rec.os)),
        ("CPU", esc(&min.cpu), esc(&rec.cpu)),
        ("RAM", format!("{} GB", min.ram), format!("{} GB", rec.ram)),
        ("GPU", esc(&min.gpu), esc(&rec.gpu)),
        ("DirectX", esc(&min.directx), esc(&rec.directx)),
        (
            "Penyimpanan",
            esc(&min.storage_label),
            esc(&rec.storage_label),
        ),
    ]
    .into_iter()
    .map(|(name, low, high)| format!("<tr><th>{name}</th><td>{low}</td><td>{high}</td></tr>"))
    .collect::<String>();
    let input_select = |name: &str, label: &str, choices: &[&str], selected: &str| {
        format!(
            "<label>{label}<select name='{name}' required>{}</select></label>",
            select_options(choices, selected, "Pilih")
        )
    };
    let os = input_select("os", "OS", &[&min.os], input.os.as_deref().unwrap_or(""));
    let cpu = input_select(
        "cpu",
        "Prosesor (CPU)",
        &[&min.cpu, &rec.cpu],
        input.cpu.as_deref().unwrap_or(""),
    );
    let gpu = input_select(
        "gpu",
        "Kartu grafis (GPU)",
        &[&min.gpu, &rec.gpu],
        input.gpu.as_deref().unwrap_or(""),
    );
    format!("<section id='kompatibilitas' class='panel'><h2>Spesifikasi PC</h2><div class='table-wrap'><table>
       <thead><tr><th>Komponen</th><th>Minimum</th><th>Rekomendasi</th></tr></thead><tbody>{rows}</tbody></table></div>
       <h3>Masukkan Spesifikasi PC Kamu</h3><form method='get' action='/games/{id}#kompatibilitas'>
       <div class='form-grid'>{os}{cpu}{gpu}<label>RAM (GB)<input type='number' min='1' required name='ram' value='{}'></label>
       <label>Penyimpanan SSD (GB)<input type='number' min='1' required name='storage' value='{}'></label></div>
       <button>Cek Kompatibilitas</button></form><p role='status'>{status}</p></section>",
       input.ram.map(|n| n.to_string()).unwrap_or_default(), input.storage.map(|n|n.to_string()).unwrap_or_default())
}

pub async fn compare(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let rows: Vec<(i64, String, String, String, String, String)> = sqlx::query_as(
        "SELECT g.id,g.title,p.steam,p.epic,p.historical,p.recommendation FROM marketplace_prices p JOIN games g ON g.id=p.game_id ORDER BY FIELD(g.id,4,3,6)")
        .fetch_all(&app.db).await?;
    let rows: String = rows.iter().map(|(id,title,steam,epic,historical,label)| format!(
        "<tr><th>{}</th><td>{}</td><td>{}</td><td>{}</td><td><a href='/games/{id}'>{}</a></td></tr>",
        esc(title),esc(steam),esc(epic),esc(historical),esc(label))).collect();
    public(&app, &headers, "/bandingkan-harga", "Perbandingan Harga Steam vs Epic Games",
        format!("{}<div class='table-wrap panel'><table><thead><tr><th>Game</th><th>Harga Steam</th><th>Harga Epic Games</th>
        <th>Harga terendah</th><th>Rekomendasi</th></tr></thead><tbody>{rows}</tbody></table></div>",
        heading("DISKON / PERBANDINGAN HARGA","Perbandingan Harga Steam vs Epic Games","Bandingkan harga saat ini dengan harga terendah sepanjang masa (Historical Low)."))).await
}

pub async fn calendar(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let events = [
        (
            "SEDANG BERLANGSUNG",
            "Steam Autumn Sale 2026",
            "26 Nov - 3 Des 2026",
            "Ribuan game RPG, Action, dan Indie memiliki promo.",
        ),
        (
            "MINGGU DEPAN",
            "Epic Mystery Free Game",
            "5 Des - 12 Des 2026",
            "Game gratis misteri mingguan yang bisa diklaim permanen.",
        ),
        (
            "MENDATANG",
            "Steam Winter Sale 2026",
            "19 Des 2026 - 2 Jan 2027",
            "Diskon terbesar akhir tahun untuk seluruh katalog Steam.",
        ),
    ];
    let items: String = events.iter().map(|(status,title,date,copy)|format!("<article><p class='eyebrow'>{status}</p><h2>{title}</h2><p>{date}</p><p>{copy}</p></article>")).collect();
    public(
        &app,
        &headers,
        "/kalender",
        "Kalender Event",
        format!(
            "{}<div class='portal-grid'>{items}</div>",
            heading("JADWAL / KALENDER EVENT", "Kalender Event", "")
        ),
    )
    .await
}

pub async fn faq(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    public(&app, &headers, "/faq", "FAQ",
        format!("{}<section class='panel'>
        <details open><summary>1. Bagaimana cara mendapatkan poin?</summary><p>Isi survei perusahaan di portal Member untuk menambah saldo poin.</p></details>
        <details><summary>2. Mengapa redeem harus disetujui Game Master (GM)?</summary><p>Game Master memeriksa klaim. Key yang disetujui masuk ke brankas akunmu.</p></details>
        <details><summary>3. Apakah harus login?</summary><p>Tidak. Semua informasi diskon Steam, game gratis Epic Games, dan cek spesifikasi PC dapat diakses gratis tanpa login.</p></details></section>",
        heading("BANTUAN / PERTANYAAN UMUM","Pertanyaan Umum",""))).await
}

async fn public(
    app: &App,
    headers: &HeaderMap,
    path: &str,
    title: &str,
    content: String,
) -> Result<Html<String>> {
    let user = auth::current(app, headers).await?;
    Ok(page(
        app,
        user.as_ref(),
        path,
        title,
        Feedback::default(),
        content,
    ))
}
