use std::fmt::Write;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::Html,
};
use serde::Deserialize;

use super::layout::{countdown, csrf, esc, heading, page};
use crate::{
    auth,
    models::{App, Error, Feedback, Result, Role, Survey},
};

pub async fn promotions(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let history: Vec<(String, String, String, i64, bool)> = sqlx::query_as(
        "SELECT g.title,g.platform,
        DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(p.published_at), INTERVAL 7 HOUR),'%Y-%m-%d %H:%i:%s'),p.expires_at,p.expires_at>UNIX_TIMESTAMP()
        FROM promotions p JOIN games g ON g.id=p.game_id ORDER BY p.id DESC LIMIT 20",
    )
    .fetch_all(&app.db)
    .await?;
    let log: String = history
        .iter()
        .map(|(title, platform, published, end, active)| {
            let state = if *active { "Aktif" } else { "Ditutup" };
            format!(
                "<article><span class='tag'>{state}</span><h3>{} · {}</h3>
            <p class='subtle'>Terbit {} WIB</p><div>{}</div></article>",
                esc(title),
                esc(platform),
                esc(published),
                countdown(*end)
            )
        })
        .collect();
    let log = if log.is_empty() {
        "<p class='panel subtle'>Belum ada promo yang diterbitkan.</p>".to_owned()
    } else {
        log
    };
    let content = format!("{}<div class='split'>
      <form class='panel' method='post' enctype='multipart/form-data' action='/api/admin/promotions/with-image'><h2>Terbitkan promo gratis atau diskon</h2>{}
      <p><label>Judul game<input name='title' maxlength='100' required></label></p>
      <div class='form-grid'><p><label>Platform<select name='platform'><option>Epic Games</option><option>Steam</option><option>GOG</option></select></label></p>
      <p><label>Genre<input name='genre' maxlength='60' required></label></p></div>
      <p><label>Deskripsi<textarea name='description' maxlength='1200' required rows='3'></textarea></label></p>
      <div class='form-grid'><p><label>Harga reguler (Rp)<input name='price' type='number' min='1' max='10000000' required></label></p>
      <p><label>Durasi (hari)<input name='days' type='number' min='1' max='60' value='7' required></label></p>
      <p><label>RAM (GB)<input name='ram' type='number' min='1' max='512' value='8' required></label></p>
      <p><label>VRAM (GB)<input name='vram' type='number' min='0' max='128' value='2' required></label></p>
      <p><label>Inti CPU<input name='cores' type='number' min='1' max='128' value='4' required></label></p>
      <p><label>Penyimpanan (GB)<input name='storage' type='number' min='1' max='4096' value='30' required></label></p></div>
      <label>URL halaman game di marketplace<input type='url' name='store_url' maxlength='2048' placeholder='https://…'></label>
      <label>Harga diskon (Rp)<input type='number' name='discount_price' min='1' placeholder='Kosongkan untuk promo gratis'></label>
      <label for='promo-image'>Gambar Promo</label>
      <input id='promo-image' name='image' type='file' accept='image/png,image/jpeg,image/webp' data-promo-image aria-describedby='promo-image-help'>
      <p id='promo-image-help'><small>Opsional. JPG, PNG, atau WebP, maksimal 768 KB.</small></p>
      <img class='cover promo-preview' data-image-preview hidden alt='Pratinjau gambar promo'>
      <div><button type='submit'>Terbitkan & umumkan</button></div></form>
      <section><h2>Riwayat Broadcast Otomatis</h2>{log}</section></div>",
      heading("ADMIN / OTOMASI NOTIFIKASI GAME GRATIS", "Panel Notifikasi Otomatis Game Gratis",
          "Publikasi membuat pengumuman di Beranda Guest dan memilih promo terbaru sebagai sorotan."), csrf(&app));
    Ok(page(
        &app,
        Some(&admin),
        if app.full { "/admin/promotions" } else { "/admin" },
        "Notifikasi Game Gratis",
        feedback,
        content,
    ))
}

#[derive(Deserialize)]
pub struct Edit {
    edit: Option<i64>,
    notice: Option<String>,
}

pub async fn surveys(
    State(app): State<App>,
    headers: HeaderMap,
    Query(filter): Query<Edit>,
) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let list = sqlx::query_as::<_, Survey>("SELECT * FROM surveys ORDER BY id")
        .fetch_all(&app.db)
        .await?;
    let selected = filter
        .edit
        .map(|id| {
            list.iter()
                .find(|survey| survey.id == id)
                .ok_or_else(|| Error::missing("Survei tidak ditemukan."))
        })
        .transpose()?;
    let mut rows = String::new();
    for s in &list {
        let (status, next, label) = if s.active {
            ("Aktif", 0, "Nonaktifkan")
        } else {
            ("Nonaktif", 1, "Aktifkan")
        };
        write!(rows, "<tr><td><strong>{}</strong><br><span>{}</span></td><td>{} PTS</td><td>{status}</td>
            <td><div class='actions'><a href='/admin/surveys?edit={}'>Edit</a>
            <form method='post' action='/api/admin/surveys/{}'>{}<button type='submit' name='active' value='{next}'>{label}</button>
            </form></div></td></tr>", esc(&s.title), esc(&s.sponsor), s.points, s.id, s.id, csrf(&app)).unwrap();
    }
    let hidden = selected
        .map(|s| format!("<input type='hidden' name='id' value='{}'>", s.id))
        .unwrap_or_default();
    let sponsor = selected.map(|s| esc(&s.sponsor)).unwrap_or_default();
    let title = selected.map(|s| esc(&s.title)).unwrap_or_default();
    let question = selected.map(|s| esc(&s.question)).unwrap_or_default();
    let points = selected.map(|s| s.points).unwrap_or(150);
    let (label, cancel) = if selected.is_some() {
        ("Edit survei", "<a href='/admin/surveys'>Batal</a>")
    } else {
        ("Tambah survei", "")
    };
    let content = format!("{}<div class='split'>
       <div class='table-scroll'><table><thead><tr><th>Survei</th><th>Poin</th><th>Status</th><th>Aksi</th></tr></thead><tbody>{rows}</tbody></table></div>
       <form class='panel' method='post' action='/api/admin/surveys'><h2>{label}</h2>{}{hidden}
       <p><label>Perusahaan sponsor<input name='sponsor' required maxlength='100' value='{sponsor}'></label></p>
       <p><label>Judul survei<input name='title' required maxlength='120' value='{title}'></label></p>
       <p><label>Pertanyaan<textarea name='question' required maxlength='500' rows='4'>{question}</textarea></label></p>
       <p><label>Hadiah poin<input name='points' type='number' min='1' max='10000' required value='{points}'></label></p>
       <div class='actions'><button type='submit'>Simpan survei</button>{cancel}</div></form></div>",
       heading("ADMIN / SPONSOR", "Manajemen Survei Sponsor", "Atur pertanyaan, hadiah poin, dan status survei untuk Member."),
       csrf(&app));
    Ok(page(
        &app,
        Some(&admin),
        "/admin/surveys",
        "Survei Sponsor",
        Feedback {
            notice: filter.notice,
        },
        content,
    ))
}

pub async fn bridge(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let previous: Option<(String, String)> = sqlx::query_as(
        "SELECT payload,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(synced_at), INTERVAL 7 HOUR),'%Y-%m-%d %H:%i:%s') FROM logic_sync WHERE id=1",
    )
    .fetch_optional(&app.db)
    .await?;
    let (initial, status) = if let Some((payload, time)) = previous {
        let pretty = serde_json::from_str::<serde_json::Value>(&payload)
            .ok()
            .and_then(|json| serde_json::to_string_pretty(&json).ok())
            .unwrap_or(payload);
        (
            esc(&pretty)
                .lines()
                .map(|line| {
                    let indent = line.len() - line.trim_start().len();
                    format!("{}{}", "&nbsp;".repeat(indent), line.trim_start())
                })
                .collect::<Vec<_>>()
                .join("<br>"),
            format!("Sinkron terakhir {} WIB", esc(&time)),
        )
    } else {
        (String::new(), "Belum ada laporan simulasi.".to_owned())
    };
    let members: Vec<(i64, String)> = sqlx::query_as("SELECT id,handle FROM users WHERE role='member'
        AND ((?=1 AND password_hash IS NULL) OR (?=0 AND password_hash IS NOT NULL)) ORDER BY handle")
        .bind(app.demo).bind(app.demo).fetch_all(&app.db).await?;
    let selection = if members.is_empty() {
        "<p class='subtle'>Belum ada akun Member. Simulasi memakai 0 PTS.</p>".to_owned()
    } else {
        let options: String = members
            .iter()
            .map(|(id, handle)| format!("<option value='{id}'>{}</option>", esc(handle)))
            .collect();
        format!("<label>Akun Member<select name='member_id'>{options}</select></label>")
    };
    let content = format!("{}<section class='panel'>
       <form method='post' action='/api/internal/sync-logic'>{}{selection}<button type='submit'>Jalankan simulasi</button></form>
       <p id='sync-status' role='status'>{status}</p><details open><summary>Hasil simulasi</summary><p><samp>{initial}</samp></p></details></section>",
       heading("ADMIN / INTEGRASI LOKAL", "Python Logic Bridge", "Jalankan Python Logic memakai saldo akun Member yang dipilih. Hasil simulasi tersimpan di MySQL tanpa mengubah saldo atau stok."),
       csrf(&app));
    Ok(page(
        &app,
        Some(&admin),
        "/admin/bridge",
        "Python Logic Bridge",
        Feedback::default(),
        content,
    ))
}

pub async fn analytics(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let metrics: (i64, i64, i64) = sqlx::query_as(
        "SELECT
        (SELECT COUNT(*) FROM users WHERE role='member'),
        (SELECT CAST(COALESCE(SUM(hits),0) AS SIGNED) FROM traffic),
        (SELECT COUNT(*) FROM survey_answers)",
    )
    .fetch_one(&app.db)
    .await?;
    let paths: Vec<(String, i64)> =
        sqlx::query_as("SELECT path,hits FROM traffic ORDER BY hits DESC,path LIMIT 8")
            .fetch_all(&app.db)
            .await?;
    let rows: String = paths
        .iter()
        .map(|(path, hits)| {
            format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                esc(path),
                super::layout::grouped(*hits)
            )
        })
        .collect();
    let stats = [
        ("Member Terdaftar", metrics.0),
        ("Total Pageviews", metrics.1),
        ("Survei Selesai", metrics.2),
    ];
    let stats: String = stats
        .iter()
        .map(|(label, value)| {
            format!(
                "<article class='metric'><span>{label}</span><strong>{}</strong></article>",
                super::layout::grouped(*value)
            )
        })
        .collect();
    let daily: Vec<(String, i64)> = sqlx::query_as(
        "WITH RECURSIVE days(day,n) AS (
            SELECT DATE(UTC_TIMESTAMP()+INTERVAL 7 HOUR), 0
            UNION ALL SELECT day-INTERVAL 1 DAY,n+1 FROM days WHERE n<6
        )
        SELECT DATE_FORMAT(d.day,'%d/%m'),COALESCE(t.hits,0)
        FROM days d LEFT JOIN traffic_daily t ON t.day=d.day ORDER BY d.day",
    ).fetch_all(&app.db).await?;
    let maximum = daily.iter().map(|(_, hits)| *hits).max().unwrap_or(0).max(1);
    let bars: String = daily.iter().enumerate().map(|(i,(day,hits))| {
        let x=24+i*80;
        let height=(*hits as f64 / maximum as f64 * 132.0).round() as u32;
        let y=156-height;
        format!("<g><title>{day}: {hits} pageviews</title><rect x='{x}' y='{y}' width='44' height='{height}' rx='4' fill='#2ce6ea'/><text x='{}' y='178' text-anchor='middle' fill='currentColor'>{day}</text><text x='{}' y='{}' text-anchor='middle' fill='currentColor'>{hits}</text></g>",x+22,x+22,y-5)
    }).collect();
    let daily_chart=format!("<section class='panel'><h2>Trafik Harian · 7 Hari Terakhir</h2>
    <p class='subtle'>Pageviews lokal per hari (WIB)</p>
    <svg width='100%' height='auto' viewBox='0 0 560 188' role='img' aria-label='Grafik pageviews harian'>
    <path d='M8 156H552' stroke='#352d54'/>{bars}</svg></section>");
    let fixture = if admin.is_demo {
        let sample = [
            ("Pengunjung Unik", "128.450", "+14.2% minggu ini"),
            ("Total Pageviews", "482.910", "+9.8% minggu ini"),
            ("Klik ke Marketplace", "34.210", "Steam 68% · Epic 32%"),
            ("Survei Selesai", "6.840", "92% tingkat selesai"),
        ];
        let cards: String = sample.iter().map(|(name,value,copy)|format!("<article class='metric'><span>{name}</span><strong>{value}</strong><span>{copy}</span></article>")).collect();
        let pages = "<tr><td>/game-gratis</td><td>142.180</td></tr><tr><td>/diskon-game</td><td>118.420</td></tr><tr><td>/survei-poin</td><td>94.110</td></tr><tr><td>/komunitas</td><td>68.200</td></tr>";
        let source = "<tr><td>Organic Search (Google)</td><td>48.2%</td></tr><tr><td>Direct Traffic</td><td>31.0%</td></tr><tr><td>Referral Komunitas / Discord</td><td>20.8%</td></tr><tr><td>Bounce Rate</td><td>24.5%</td></tr>";
        let bars = [
            ("Sen", 96),
            ("Sel", 112),
            ("Rab", 128),
            ("Kam", 112),
            ("Jum", 160),
            ("Sab", 176),
            ("Min", 144),
        ];
        let bars: String = bars
            .iter()
            .map(|(day, height)| format!("<div><span class='bar-{height}'></span>{day}</div>"))
            .collect();
        let integrations = "<tr><td>BitLabs Survey Webhook</td><td>42 ms</td><td>Online</td></tr>
        <tr><td>CPX Research Offerwall API</td><td>58 ms</td><td>Online</td></tr>
        <tr><td>Steam &amp; Epic Store Price Feed</td><td>108 ms</td><td>Sinkron</td></tr>";
        format!("<div class='metric-grid'>{cards}</div>
        <div class='dashboard-row dashboard-section'><section class='panel'><h2>Trafik Harian (Senin - Minggu)</h2><div class='traffic-bars' role='img' aria-label='Grafik trafik harian dari mockup'>{bars}</div></section>
        <section><h2>Halaman Terpopuler</h2>{}</section></div>
        <div class='dashboard-row dashboard-bottom dashboard-section'><section><h2>Sumber Trafik &amp; Retensi</h2>{}</section>
        <section><h2>Monitor API Pihak Ke-3 &amp; Sinkronisasi Marketplace</h2>{}</section></div>",
        super::member::table(&["Halaman","Pageviews"],pages),super::member::table(&["Sumber","Persentase"],source),
        super::member::table(&["Integrasi","Latensi","Status"],integrations))
    } else {
        String::new()
    };
    let period = if admin.is_demo {
        "<span class='tag analytics-period' title='Data Mockup'>7 hari terakhir</span>"
    } else {
        ""
    };
    let local_open = if admin.is_demo { "" } else { " open" };
    let content = format!(
        "<div class='analytics-heading'>{}{period}</div>{fixture}<details{local_open}><summary>Trafik Lokal</summary><div class='metric-grid'>{stats}</div>{daily_chart}{}</details>",
        heading(
            "ADMIN / TRAFIK WEB & ANALITIK",
            "Ringkasan Trafik & Konversi Marketplace",
            ""
        ),
        super::member::table(&["Halaman", "Pageviews"], &rows)
    );
    Ok(page(
        &app,
        Some(&admin),
        "/admin/analytics",
        "Trafik Analitik",
        Feedback::default(),
        content,
    ))
}

#[derive(Default, Deserialize)]
pub struct CatalogEdit {
    edit: Option<i64>,
}

pub async fn catalog(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<CatalogEdit>,
) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let games = crate::db::games(&app.db, "", "").await?;
    let selected = query
        .edit
        .and_then(|id| games.iter().find(|game| game.id == id));
    let rows: String = games.iter().map(|game|format!(
        "<tr><td>{}</td><td>{}</td><td>{}</td><td>Tayang</td><td><a href='/admin/catalog?edit={}#editor'>Sunting</a></td></tr>",
        esc(&game.title),esc(&game.platform),super::guest::current_price(game),game.id)).collect();
    let value = |field: fn(&crate::models::Game) -> &String| {
        selected.map(|game| esc(field(game))).unwrap_or_default()
    };
    let number = |field: fn(&crate::models::Game) -> i64| {
        selected.map(|game| field(game)).unwrap_or(0).to_string()
    };
    let platforms: String = ["Steam", "Epic Games", "GOG"]
        .iter()
        .map(|platform| {
            format!(
                "<option{}>{platform}</option>",
                if selected.is_some_and(|game| game.platform == *platform) {
                    " selected"
                } else {
                    ""
                }
            )
        })
        .collect();
    let edit = selected
        .map(|game| format!("<input type='hidden' name='game_id' value='{}'>", game.id))
        .unwrap_or_default();
    let form = format!("<form id='editor' class='panel' method='post' action='/api/admin/promotions'>
        <h2>{}</h2>{}{edit}<input type='hidden' name='catalog_only' value='true'><input type='hidden' name='days' value='0'>
        <div class='form-grid'><label>Judul Game<input name='title' value='{}' required></label>
        <label>Marketplace<select name='platform'>{platforms}</select></label><label>Genre<input name='genre' value='{}' required></label>
        <label>Harga<input type='number' name='price' min='0' value='{}' required></label>
        <label>RAM (GB)<input type='number' name='ram' min='0' value='{}' required></label>
        <label>VRAM (GB)<input type='number' name='vram' min='0' value='{}' required></label>
        <label>Inti CPU<input type='number' name='cores' min='0' value='{}' required></label>
        <label>Penyimpanan (GB)<input type='number' name='storage' min='0' value='{}' required></label></div>
        <label>Deskripsi<textarea name='description' required>{}</textarea></label><button>Simpan</button></form>",
        if selected.is_some(){"Sunting Game"}else{"+ Tambah Game Baru"},csrf(&app),value(|g|&g.title),value(|g|&g.genre),number(|g|g.price),
        number(|g|g.ram),number(|g|g.vram),number(|g|g.cores),number(|g|g.storage),value(|g|&g.description));
    let mut specs_editor = String::new();
    if let Some(game) = selected {
        let records: Vec<(String,String,String,String,i64,i64,String,String)> = sqlx::query_as(
            "SELECT tier,os,cpu,gpu,ram,storage,storage_label,directx FROM game_specs WHERE game_id=?"
        ).bind(game.id).fetch_all(&app.db).await?;
        let forms: String = ["minimum","recommended"].iter().map(|tier| {
            let record = records.iter().find(|r|r.0.as_str()==*tier);
            let (os,cpu,gpu,ram,storage,label,dx) = record.map(|r|(esc(&r.1),esc(&r.2),esc(&r.3),r.4.to_string(),r.5.to_string(),esc(&r.6),esc(&r.7))).unwrap_or_default();
            let title=if *tier=="minimum" {"Minimum"} else {"Rekomendasi"};
            format!("<form class='panel' method='post' action='/api/admin/games/{}/specifications'><h3>{title}</h3>{}<input type='hidden' name='tier' value='{tier}'>
            <label>OS<input name='os' maxlength='80' required value='{os}'></label><label>CPU<input name='cpu' maxlength='100' required value='{cpu}'></label>
            <label>GPU<input name='gpu' maxlength='100' required value='{gpu}'></label><div class='form-grid'>
            <label>RAM (GB)<input type='number' name='ram' min='1' max='4096' required value='{ram}'></label>
            <label>Ruang kosong (GB)<input type='number' name='storage' min='1' max='1000000' required value='{storage}'></label></div>
            <label>Keterangan penyimpanan<input name='storage_label' maxlength='64' required value='{label}' placeholder='70 GB SSD'></label>
            <label>DirectX<input name='directx' maxlength='12' required value='{dx}'></label>
            <button>Simpan {title}</button></form>",game.id,csrf(&app))
        }).collect();
        specs_editor=format!("<section id='spec-editor'><h2>Spesifikasi PC</h2><p>Salin kebutuhan sistem resmi dari marketplace atau penerbit. Isi kedua profil agar checker Python tersedia.</p><div class='split'>{forms}</div></section>");
    }
    let content = format!(
        "{}{}{}{}",
        heading("ADMIN / KATALOG MARKETPLACE", "Kelola Katalog Game", ""),
        super::member::table(
            &["Judul Game", "Marketplace", "Harga Promo", "Status", "Aksi"],
            &rows
        ),
        form, specs_editor
    );
    Ok(page(
        &app,
        Some(&admin),
        "/admin/catalog",
        "Kelola Katalog Game",
        Feedback::default(),
        content,
    ))
}

pub async fn accounts(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let admin = auth::require(&app, &headers, Role::Admin).await?;
    let accounts: Vec<(i64, String, String, bool)> = sqlx::query_as(
        "SELECT u.id,u.handle,u.role,EXISTS(SELECT 1 FROM sanctions b WHERE b.user_id=u.id
            AND b.kind='ban' AND (b.ends_at IS NULL OR b.ends_at>UNIX_TIMESTAMP()))
         FROM users u WHERE u.role<>'guest' AND (u.password_hash IS NULL)=? ORDER BY u.id",
    )
    .bind(admin.is_demo)
    .fetch_all(&app.db)
    .await?;

    let rows: String = accounts.iter().map(|(id, handle, current_role, banned)| {
        let state = if *banned { "Banned (GM)" } else { "Aktif" };
        let role = Role::parse(current_role).map_or("—", Role::label);
        let change = if *id == admin.id || (admin.is_demo && *id <= 4) {
            "<span class='subtle'>Role tetap</span>".into()
        } else {
            let options: String = [Role::Member, Role::GameMaster, Role::Admin].iter().map(|candidate| {
                let selected = if candidate.key() == current_role { " selected" } else { "" };
                format!("<option value='{}'{selected}>{}</option>", candidate.key(), candidate.label())
            }).collect();
            format!("<form method='post' class='actions' action='/api/admin/accounts/{id}/role'>{}
                    <select name='role' aria-label='Role {}'>{options}</select><button class='outline'>Simpan</button></form>",
                    csrf(&app), esc(handle))
        };
        format!("<tr><td>{}</td><td>{role}</td><td>{state}</td><td>{change}</td></tr>", esc(handle))
    }).collect();
    let content = format!(
        "{}{}",
        heading("ADMIN / MANAJEMEN AKUN & ROLE", "Manajemen Akun & Role", ""),
        super::member::table(
            &["Username", "Role Saat Ini", "Status Akun", "Ubah Role"],
            &rows
        )
    );
    Ok(page(
        &app,
        Some(&admin),
        "/admin/accounts",
        "Manajemen Akun & Role",
        Feedback::default(),
        content,
    ))
}
