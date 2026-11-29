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
        datetime(p.published_at,'unixepoch','+7 hours'),p.expires_at,p.expires_at>unixepoch()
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
      <form class='panel' method='post' action='/api/admin/promotions'><h2>Terbitkan promo gratis</h2>{}
      <p><label>Judul game<input name='title' maxlength='100' required></label></p>
      <div class='form-grid'><p><label>Platform<select name='platform'><option>Epic</option><option>Steam</option><option>GOG</option></select></label></p>
      <p><label>Genre<input name='genre' maxlength='60' required></label></p></div>
      <p><label>Deskripsi<textarea name='description' maxlength='1200' required rows='3'></textarea></label></p>
      <div class='form-grid'><p><label>Harga reguler (Rp)<input name='price' type='number' min='1' max='10000000' required></label></p>
      <p><label>Durasi (hari)<input name='days' type='number' min='1' max='60' value='7' required></label></p>
      <p><label>RAM (GB)<input name='ram' type='number' min='1' max='512' value='8' required></label></p>
      <p><label>VRAM (GB)<input name='vram' type='number' min='0' max='128' value='2' required></label></p>
      <p><label>Inti CPU<input name='cores' type='number' min='1' max='128' value='4' required></label></p>
      <p><label>Penyimpanan (GB)<input name='storage' type='number' min='1' max='4096' value='30' required></label></p></div>
      <div><button type='submit'>Terbitkan & umumkan</button></div></form>
      <section><h2>Riwayat Broadcast Otomatis</h2>{log}</section></div>",
      heading("ADMIN / OTOMASI NOTIFIKASI GAME GRATIS", "Panel Notifikasi Otomatis Game Gratis",
          "Publikasi membuat pengumuman di Beranda Guest dan memilih promo terbaru sebagai sorotan."), csrf(&app));
    Ok(page(
        &app,
        Some(&admin),
        "/admin",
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
        "SELECT payload,datetime(synced_at,'unixepoch','+7 hours') FROM oop_sync WHERE id=1",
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
       <form method='post' action='/api/internal/sync-oop'>{}{selection}<button type='submit'>Jalankan simulasi</button></form>
       <p id='sync-status' role='status'>{status}</p><details open><summary>Hasil simulasi</summary><p><samp>{initial}</samp></p></details></section>",
       heading("ADMIN / INTEGRASI LOKAL", "Python OOP Bridge", "Jalankan simulasi OOP memakai saldo akun Member yang dipilih. Hasil simulasi tersimpan di SQLite tanpa mengubah saldo atau stok."),
       csrf(&app));
    Ok(page(
        &app,
        Some(&admin),
        "/admin/bridge",
        "Python OOP Bridge",
        Feedback::default(),
        content,
    ))
}
