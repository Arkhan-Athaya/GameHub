use std::fmt::Write;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::{Deserialize, Serialize};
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
) -> Result<Response> {
    if app.full { return Ok(Redirect::to("/marketplace").into_response()); }
    Ok(catalog_page(app, headers, filter, "/").await?.into_response())
}

pub async fn local_home(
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
        "Platform",
    );
    let genres = select_options(
        &["RPG", "Action", "Roguelike", "Strategy"],
        &filter.genre,
        "Genre",
    );
    let filter_bar = format!("<section class='filter-strip'><div class='actions'>
      <a class='filter-link{all}' href='/'>Semua</a><a class='filter-link{deals}' href='/diskon-game'>Diskon</a>
      <a class='filter-link{free}' href='/game-gratis'>Game gratis</a><a class='filter-link{normal}' href='/?kind=normal#katalog'>Harga normal</a>
      </div><form class='actions' method='get' action='{path}#katalog'><input type='hidden' name='q' value='{}'>
      <input type='hidden' name='kind' value='{}'><input type='hidden' name='free' value='{}'>
      <button class='outline' type='submit'>Filter</button><select name='genre' aria-label='Genre'>{genres}</select><select name='platform' aria-label='Platform'>{options}</select>
      </form></section>",
      esc(&query), esc(&filter.kind), filter.free,
      all = if !filter.free && filter.kind.is_empty() { " is-active" } else { "" },
      deals = if filter.kind == "discount" { " is-active" } else { "" },
      free = if filter.free { " is-active" } else { "" },
      normal = if filter.kind == "normal" { " is-active" } else { "" });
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
    let mode = if home && user.is_none() {
        "<span class='tag guest-mode'>Mode tamu</span>"
    } else {
        ""
    };
    let content = format!("<div class='catalog-header'>{}{mode}</div>{hero}{filter_bar}<section id='katalog'>{subhead}{grid}</section>{guest_box}", heading(context, title, description));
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
    format!("<section class='panel hero guest-hero'>{}<div><p class='actions'><span class='tag'>SOROTAN HARI INI</span>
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
    directx: Option<i64>,
    ssd: Option<String>,
}

#[derive(FromRow, Serialize)]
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
        (Some(min), Some(rec)) => specifications(id, min, rec, &input).await,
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
    let published_link: Option<String> =
        sqlx::query_scalar("SELECT url FROM game_links WHERE game_id=?")
            .bind(id)
            .fetch_optional(&app.db)
            .await?;
    let store_link = esc(&published_link.unwrap_or_else(|| format!("{store}{title_query}")));
    let title = esc(&game.title);
    let genre = esc(&game.genre);
    let platform = esc(&game.platform);
    let promotion = esc(badge(&game));
    let cover = artwork(&game);
    let pricing = current_price(&game);
    let normal = game.normal_price.map(rupiah).unwrap_or_default();
    let countdown = game.expires_at.map(countdown).unwrap_or_default();
    let description = esc(&game.description);
    let context = format!("BERANDA / DETAIL GAME / {}", title.to_uppercase());
    let credits = match game.art.as_str() {
        "cyberpunk" => {
            "<dt>Developer</dt><dd>CD Projekt Red</dd><dt>Publisher</dt><dd>CD Projekt Red</dd>"
        }
        "gta" => {
            "<dt>Developer</dt><dd>Rockstar North</dd><dt>Publisher</dt><dd>Rockstar Games</dd>"
        }
        "death-stranding" => {
            "<dt>Developer</dt><dd>Kojima Productions</dd><dt>Publisher</dt><dd>505 Games</dd>"
        }
        _ => "",
    };
    let claim_link = if game.art == "cyberpunk" && user.is_none() {
        "<a role='button' class='outline' href='/login'>Masuk untuk Tukar Poin Survei</a>"
    } else {
        ""
    };
    let gallery = detail_gallery(&cover);
    let content = format!("<div class='detail-header'><p class='eyebrow'>{context}</p>
        <div class='section-head'><a class='filter-link' href='/catalog'>← Kembali</a><div class='actions'>
        <a class='filter-link' href='#kompatibilitas'>Cek spesifikasi PC</a><a class='filter-link' href='#ulasan'>Baca ulasan</a></div>
        <p class='actions'><span class='tag'>Status: {promotion}</span><span class='tag'>{platform}</span></p></div></div>
        <section class='detail-grid'>{gallery}<article class='panel detail-info'><div class='section-head'><span class='tag'>{platform}</span><strong class='tag accent'>{promotion}</strong></div>
        <h1>{title}</h1><p>{description}</p><dl><dt>Genre</dt><dd>{genre}</dd>{credits}
        <dt>Potongan harga</dt><dd>{promotion}</dd></dl>
        <div class='price-line'><strong>{pricing}</strong><del>{normal}</del>{countdown}</div>
        <a role='button' href='{store_link}' target='_blank' rel='noopener noreferrer'>Buka di Marketplace Asal</a>{claim_link}{wishlist}
        </article></section>
        {specs}<section class='panel' id='ulasan'><h2>Ulasan Game</h2><p>Belum ada ulasan.</p></section>");
    Ok(page(
        &app,
        user.as_ref(),
        "/games",
        &game.title,
        Feedback::default(),
        content,
    ))
}

fn detail_gallery(cover: &str) -> String {
    let slides = format!("<figure data-slide='Sampul game'>{cover}</figure>
        <figure hidden data-slide='Cuplikan gameplay'><span>Cuplikan belum tersedia</span></figure>
        <figure hidden data-slide='Tangkapan layar'><span>Tangkapan layar belum tersedia</span></figure>");
    format!("<div class='detail-gallery' data-gallery>
      <button class='gallery-open' type='button' data-gallery-open aria-label='Buka galeri'>{slides}</button>
      <div class='section-head gallery-controls'><button class='outline' type='button' data-gallery-prev>Sebelumnya</button>
      <span data-gallery-count aria-live='polite'>1 / 3</span><button class='outline' type='button' data-gallery-next>Berikutnya</button></div>
      <dialog class='gallery-dialog' aria-labelledby='gallery-title'>
      <div class='section-head'><h2 id='gallery-title' data-gallery-title>Sampul game</h2><button class='outline' type='button' data-gallery-close>Tutup</button></div>
      <div class='gallery-media'>{slides}</div>
      <div class='section-head gallery-controls'><button class='outline' type='button' data-gallery-prev>Sebelumnya</button>
      <span data-gallery-count aria-live='polite'>1 / 3</span><button class='outline' type='button' data-gallery-next>Berikutnya</button></div>
      </dialog></div>")
}

async fn compatibility_report(min: &Spec, rec: &Spec, input: &Specs) -> Option<serde_json::Value> {
    use std::{process::Stdio, time::Duration};
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
    let _permit = SLOTS.try_acquire().ok()?;
    for value in [&input.os,&input.cpu,&input.gpu].into_iter().flatten() {
        if value.chars().count()>100 || value.contains('\0') { return None; }
    }
    let payload = serde_json::json!({"minimum":min,"recommended":rec,"device":{
        "os":input.os.as_deref(),"cpu":input.cpu.as_deref(),"gpu":input.gpu.as_deref(),
        "ram":input.ram,"storage":input.storage,"directx":input.directx,"ssd":input.ssd.as_deref()==Some("yes")
    }});
    let interpreter = std::env::var("GAMEHUB_PYTHON").unwrap_or_else(|_| if cfg!(windows) {"python".into()} else {"python3".into()});
    let mut command = tokio::process::Command::new(interpreter);
    command.arg(concat!(env!("CARGO_MANIFEST_DIR"),"/python_logic/compatibility.py"))
        .arg(payload.to_string()).env("PYTHONIOENCODING","utf-8")
        .stdin(Stdio::null()).kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(3),command.output()).await.ok()?.ok()?;
    if !output.status.success() { return None; }
    serde_json::from_slice(&output.stdout).ok()
}

async fn specifications(id: i64, min: &Spec, rec: &Spec, input: &Specs) -> String {
    let result = if input.os.is_some() { compatibility_report(min,rec,input).await } else { None };
    let status = match result.as_ref().and_then(|r|r["status"].as_str()) {
        Some("recommended") => "Memenuhi profil rekomendasi yang tercatat.",
        Some("minimum") => "Memenuhi profil minimum yang tercatat.",
        Some("below") => "Ada komponen di bawah spesifikasi minimum.",
        Some("unknown") => "Belum dapat dipastikan. Model yang tidak tercatat memerlukan verifikasi manual.",
        _ if input.os.is_some() => "Python Logic belum tersedia atau sibuk. Coba lagi setelah memeriksa instalasi Python 3.",
        _ => "",
    };
    let mark = |tier: &str, key: &str| -> &'static str {
        match result.as_ref().and_then(|r|r[tier][key].as_str()) {
            Some("pass")=>"<span class='spec-pass'>✓ Sesuai</span>",
            Some("fail")=>"<span class='spec-fail'>− Kurang</span>",
            Some("unknown")=>"<span class='spec-unknown'>? Verifikasi</span>",
            _=>"",
        }
    };
    let rows = [
        ("os","OS",esc(&min.os),esc(&rec.os)),
        ("cpu","CPU",esc(&min.cpu),esc(&rec.cpu)),
        ("ram","RAM",format!("{} GB",min.ram),format!("{} GB",rec.ram)),
        ("gpu","GPU",esc(&min.gpu),esc(&rec.gpu)),
        ("directx","DirectX",esc(&min.directx),esc(&rec.directx)),
        ("storage","Penyimpanan",esc(&min.storage_label),esc(&rec.storage_label)),
    ].into_iter().map(|(key,name,low,high)|format!("<tr><th>{name}</th><td>{low}<br>{}</td><td>{high}<br>{}</td></tr>",mark("minimum",key),mark("recommended",key))).collect::<String>();
    let device_field = |name: &str,label: &str,low: &str,high: &str,selected: Option<&str>| {
        let opts = if low == high { format!("<option value='{}'>",esc(low)) } else {format!("<option value='{}'><option value='{}'>",esc(low),esc(high))};
        format!("<label>{label}<input name='{name}' list='spec-{name}' maxlength='100' required value='{}' placeholder='Ketik atau pilih model'><datalist id='spec-{name}'>{opts}</datalist></label>",esc(selected.unwrap_or("")))
    };
    let os=device_field("os","Sistem operasi",&min.os,&rec.os,input.os.as_deref());
    let cpu=device_field("cpu","Prosesor (CPU)",&min.cpu,&rec.cpu,input.cpu.as_deref());
    let gpu=device_field("gpu","Kartu grafis (GPU)",&min.gpu,&rec.gpu,input.gpu.as_deref());
    let number=|v:Option<i64>|v.map(|n|n.to_string()).unwrap_or_default();
    let ssd=if input.ssd.as_deref()==Some("yes") {" checked"} else {""};
    let report = if status.is_empty() {String::new()} else {format!("<div class='notice' role='status'>{status}</div>")};
    format!("<section id='kompatibilitas' class='panel'><div class='section-head'><h2>Spesifikasi PC</h2><span class='tag'>Python Logic</span></div>
       <p>Periksa kebutuhan minimum dan rekomendasi. CPU/GPU yang belum dikenal tidak otomatis dianggap gagal atau lolos.</p>
       <div class='table-wrap'><table><thead><tr><th>Komponen</th><th>Minimum</th><th>Rekomendasi</th></tr></thead><tbody>{rows}</tbody></table></div>
       <h3>Masukkan Spesifikasi PC Kamu</h3><form method='get' action='/games/{id}#kompatibilitas'>
       <div class='form-grid'>{os}{cpu}{gpu}<label>RAM (GB)<input type='number' min='1' max='4096' required name='ram' value='{}'></label>
       <label>Ruang penyimpanan kosong (GB)<input type='number' min='1' max='1000000' required name='storage' value='{}'></label>
       <label>Versi DirectX yang didukung GPU<input type='number' min='1' max='20' required name='directx' value='{}'></label></div>
       <label><input type='checkbox' name='ssd' value='yes'{ssd}> Penyimpanan game menggunakan SSD</label>
       <button>Cek Kompatibilitas</button></form>{report}
       <p class='subtle'>Hasil berdasarkan data katalog dan input manual, bukan benchmark FPS atau deteksi otomatis. Dukungan driver, fitur GPU dan OS tetap perlu diperiksa.</p></section>",
       number(input.ram),number(input.storage),number(input.directx))
}

pub async fn compare(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let rows: Vec<(i64, String, String, String, String, String)> = sqlx::query_as(
        "SELECT g.id,g.title,p.steam,p.epic,p.historical,p.recommendation FROM marketplace_prices p JOIN games g ON g.id=p.game_id ORDER BY FIELD(g.id,4,3,6)")
        .fetch_all(&app.db).await?;
    let rows: String = rows.iter().map(|(id,title,steam,epic,historical,label)| format!(
        "<tr><th>{}</th><td>{}</td><td>{}</td><td>{}</td><td><a href='/games/{id}'>{}</a></td></tr>",
        esc(title),esc(steam),esc(epic),esc(historical),esc(label))).collect();
    public(&app, &headers, "/bandingkan-harga", "Perbandingan Harga Steam vs Epic Games",
        format!("{}<p><a role='button' class='outline' href='/marketplace'>Lihat promo live Steam, Epic, dan GOG</a></p><div class='table-wrap panel'><table><thead><tr><th>Game</th><th>Harga Steam</th><th>Harga Epic Games</th>
        <th>Harga terendah</th><th>Rekomendasi</th></tr></thead><tbody>{rows}</tbody></table></div>",
        heading("DISKON / PERBANDINGAN HARGA","Perbandingan Harga Steam vs Epic Games","Bandingkan data harga katalog lokal dengan historical low yang tercatat; bukan harga marketplace real-time."))).await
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
