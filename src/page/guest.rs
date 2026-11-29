use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Html,
};
use serde::Deserialize;

use super::layout::{action, artwork, cards, countdown, esc, heading, page, rupiah};
use crate::{
    auth,
    backend::db,
    models::{App, Error, Feedback, Result},
};

#[derive(Default, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    q: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    free: bool,
}

pub async fn home(
    State(app): State<App>,
    headers: HeaderMap,
    Query(filter): Query<Catalog>,
) -> Result<Html<String>> {
    if !matches!(filter.platform.as_str(), "" | "Epic" | "Steam" | "GOG") {
        return Err(Error::bad("Platform tidak dikenal."));
    }
    let session = auth::current(&app, &headers).await?;
    let query: String = filter.q.trim().chars().take(80).collect();
    let mut games = db::games(&app.db, &query, &filter.platform).await?;
    if filter.free {
        games.retain(|g| g.expires_at.is_some());
    }
    let hero = if let Some(game) = db::featured(&app.db).await? {
        let timer = game.expires_at.map(countdown).unwrap_or_default();
        let title = esc(&game.title);
        let detail = format!("/games/{}", game.id);
        let note = if app.demo {
            "<small class='subtle'>Promo simulasi lokal</small>"
        } else {
            ""
        };
        format!(
            "<section class='panel hero'>{}<div>
          <p class='actions'><span class='eyebrow'>SOROTAN HARI INI</span><strong class='tag accent'>Gratis 100%</strong></p>
          <h2>{title}</h2><p>{}</p>
          <div class='price-line'><strong>Rp 0</strong> <del class='subtle'>{}</del> <span class='tag'>{}</span></div>
          <div class='price-line subtle'>Berakhir dalam {timer}</div>
          <div class='actions'>{}<a role='button' class='outline secondary' href='/?free=true#katalog'>Game gratis</a></div>
          {note}</div></section>",
            artwork(&game),
            esc(&game.description),
            rupiah(game.price),
            esc(&game.platform),
            action("Lihat detail & spesifikasi", &detail)
        )
    } else if let Some(game) = games.first() {
        let detail = format!("/games/{}", game.id);
        format!("<section class='panel hero'>{}<div>
            <p class='actions'><span class='eyebrow'>SOROTAN KATALOG</span><span class='tag'>{}</span></p>
            <h2>{}</h2><p>{}</p><p><strong>{}</strong></p>
            <div class='actions'>{}</div></div></section>",
            artwork(game), esc(&game.platform), esc(&game.title), esc(&game.description),
            rupiah(game.price), action("Lihat detail & spesifikasi", &detail))
    } else {
        String::new()
    };
    let options: String = [
        ("", "Semua platform"),
        ("Epic", "Epic"),
        ("Steam", "Steam"),
        ("GOG", "GOG"),
    ]
    .into_iter()
    .map(|(value, label)| {
        let current = if value == filter.platform {
            " selected"
        } else {
            ""
        };
        format!("<option value='{value}'{current}>{label}</option>")
    })
    .collect();
    let checked = if filter.free { " checked" } else { "" };
    let body = format!(
        "{}{hero}
      <section id='katalog'><h2>Katalog Game</h2>
      <form class='filters' action='/#katalog' method='get'>
        <p><label>Cari di katalog <input type='search' name='q' maxlength='80' value='{}'></label></p>
        <p><label>Platform <select name='platform'>{options}</select></label></p>
        <p class='check-filter'><label><input name='free' type='checkbox' value='true'{checked}> Promo gratis</label></p>
        <div class='actions'><button type='submit'>Terapkan</button><a href='/#katalog'>Reset</a></div>
      </form><p class='status-copy subtle'>{} game ditemukan</p>{}</section>",
        heading(
            "BERANDA PUBLIK / TEMUKAN GAME",
            "Game gratis & katalog PC",
            "Telusuri game Epic, Steam, dan GOG. Cek spesifikasi PC sebelum memilih game."
        ),
        esc(&query),
        games.len(),
        cards(&games)
    );
    let public_user = session.as_ref();
    Ok(page(
        &app,
        public_user,
        "/",
        "Beranda",
        Feedback::default(),
        body,
    ))
}

#[derive(Deserialize)]
pub struct Specs {
    ram: Option<i64>,
    vram: Option<i64>,
    cores: Option<i64>,
    storage: Option<i64>,
}

pub async fn detail(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(specs): Query<Specs>,
) -> Result<Html<String>> {
    let game = db::game(&app.db, id).await?;
    let user = auth::current(&app, &headers).await?;
    let title = esc(&game.title);
    let price = match game.expires_at {
        Some(end) => format!(
            "<div class='price-line'><strong class='tag accent'>Gratis 100%</strong> <del class='subtle'>{}</del>{}</div>",
            rupiah(game.price),
            countdown(end)
        ),
        None => format!("<p>{}</p>", rupiah(game.price)),
    };
    let specifications = [
        ("RAM", "ram", game.ram, "GB", specs.ram),
        ("VRAM", "vram", game.vram, "GB", specs.vram),
        ("Inti CPU", "cores", game.cores, "inti", specs.cores),
        ("Ruang kosong", "storage", game.storage, "GB", specs.storage),
    ];
    let submitted = specifications.iter().any(|spec| spec.4.is_some());
    let mut fields = String::new();
    let mut minimum = String::new();
    let mut below = Vec::new();
    for (label, field, required, unit, entered) in specifications {
        if submitted {
            let entered = entered
                .filter(|value| (0..=16_384).contains(value))
                .ok_or_else(|| {
                    Error::bad("Isi keempat spesifikasi dengan angka 0 sampai 16.384.")
                })?;
            if entered < required {
                below.push(label);
            }
        }
        let value = entered.map(|value| value.to_string()).unwrap_or_default();
        fields.push_str(&format!("<p><label>{label} ({unit}) <input type='number' required name='{field}' min='0' max='16384' value='{value}'></label></p>"));
        minimum.push_str(&format!("<dt>{label}</dt><dd>{required} {unit}</dd>"));
    }
    let result = if !submitted {
        String::new()
    } else if below.is_empty() {
        "<p class='notice' role='status'><strong>Kapasitas yang dimasukkan memenuhi ambang minimum demo.</strong></p>".to_owned()
    } else {
        format!(
            "<p class='notice warning' role='status'><strong>Belum mencapai ambang minimum untuk {}.</strong></p>",
            below.join(", ")
        )
    };
    let content = format!("<p><a href='/#katalog'>← Kembali ke katalog</a></p>
      {}<section class='panel hero'>{}<div>{price}<p>{}</p>
      <a role='button' href='#kompatibilitas'>Cek spesifikasi PC</a></div></section>
      <section class='panel' id='kompatibilitas'><h2>Cek Kompatibilitas Spesifikasi PC</h2>
      <p>Perkiraan berdasarkan kapasitas perangkat. Model CPU/GPU, OS, dan dukungan driver juga memengaruhi performa.</p>
      <h3>Ambang minimum demo</h3><dl>{minimum}</dl>
      <form id='compatibility' method='get' action='/games/{id}#kompatibilitas'>
        <fieldset><legend>Spesifikasi PC kamu</legend><div class='form-grid'>{fields}</div><button type='submit'>Cek kompatibilitas</button></fieldset>
      </form>{result}</section>",
      heading("KATALOG / DETAIL GAME", &title, &format!("{} · {}", esc(&game.platform), esc(&game.genre))),
      artwork(&game), esc(&game.description));
    Ok(page(
        &app,
        user.as_ref(),
        "/games",
        &game.title,
        Feedback::default(),
        content,
    ))
}
