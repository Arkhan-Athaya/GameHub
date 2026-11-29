use std::fmt::Write;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::Html,
};

use super::layout::{csrf, esc, giveaway_status, heading, page};
use crate::{
    auth,
    models::{App, Feedback, Result, Role},
};

pub async fn approval(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let entries: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT e.id,u.handle,g.title,e.status FROM giveaway_entries e
        JOIN users u ON u.id=e.user_id JOIN giveaways g ON g.id=e.giveaway_id
        ORDER BY (e.status<>'pending'),e.id DESC",
    )
    .fetch_all(&app.db)
    .await?;
    let stock: i64 = sqlx::query_scalar("SELECT count(*) FROM serial_keys WHERE owner_id IS NULL")
        .fetch_one(&app.db)
        .await?;
    let mut metrics = String::new();
    for (key, label) in [
        ("pending", "Menunggu approval"),
        ("approved", "Disetujui"),
        ("rejected", "Ditolak"),
    ] {
        write!(
            metrics,
            "<div class='panel metric'><span>{label}</span><strong>{}</strong></div>",
            entries.iter().filter(|entry| entry.3 == key).count()
        )
        .unwrap();
    }
    write!(
        metrics,
        "<div class='panel metric'><span>Stok key tersedia</span><strong>{stock}</strong></div>"
    )
    .unwrap();
    let mut rows = String::new();
    for (id, user, event, status) in entries {
        let control = if status == "pending" {
            format!(
                "<form class='inline-form' method='post' action='/api/gm/entries/{id}'>{}
              <button type='submit' name='decision' value='approve'>Approve</button>
              <button class='secondary outline' type='submit' name='decision' value='reject'>Reject</button></form>",
                csrf(&app)
            )
        } else {
            "Selesai".to_owned()
        };
        write!(
            rows,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{control}</td></tr>",
            esc(&user),
            esc(&event),
            giveaway_status(&status)
        )
        .unwrap();
    }
    if rows.is_empty() {
        rows = "<tr><td colspan='4'>Belum ada pendaftaran.</td></tr>".to_owned();
    }
    let content = format!("{}<section class='metric-grid'>{metrics}</section>
       <section class='table-scroll'><table><thead><tr><th>Pengguna</th><th>Giveaway</th><th>Status</th><th>Keputusan GM</th></tr></thead>
       <tbody>{rows}</tbody></table></section>
       <form class='panel' method='post' action='/api/gm/giveaways'>{}
       <h2>Terbitkan Giveaway</h2>
       <label>Judul<input name='title' required maxlength='100'></label>
       <label>Deskripsi<textarea name='description' required maxlength='1000' rows='3'></textarea></label>
       <label>Durasi (hari)<input type='number' name='days' min='1' max='60' value='7' required></label>
       <button type='submit'>Terbitkan giveaway</button></form>",
       heading("GAME MASTER / KOMUNITAS", "Antrean Approval Giveaway", "Tinjau pendaftaran anggota dan simpan keputusan."), csrf(&app));
    Ok(page(
        &app,
        Some(&gm),
        "/gm",
        "Approval Giveaway",
        feedback,
        content,
    ))
}

pub async fn stock(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let stock: Vec<(i64, String, String, i64, i64)> = sqlx::query_as(
        "SELECT r.id,r.title,r.platform,
        (SELECT count(*) FROM serial_keys WHERE reward_id=r.id AND owner_id IS NULL),
        (SELECT count(*) FROM serial_keys WHERE reward_id=r.id AND owner_id IS NOT NULL)
        FROM rewards r ORDER BY r.id",
    )
    .fetch_all(&app.db)
    .await?;
    let mut rows = String::new();
    let mut options = String::new();
    for (id, title, platform, available, allocated) in stock {
        let title = esc(&title);
        write!(options, "<option value='{id}'>{title}</option>").unwrap();
        write!(
            rows,
            "<tr><td>{title}</td><td>{}</td><td>{available}</td><td>{allocated}</td></tr>",
            esc(&platform)
        )
        .unwrap();
    }
    let content = format!("{}<div class='split'><div class='table-scroll'><table><thead>
      <tr><th>Hadiah</th><th>Platform</th><th>Tersedia</th><th>Dialokasikan</th></tr></thead><tbody>{rows}</tbody></table></div>
      <form class='panel' method='post' action='/api/gm/keys'><h2>Tambah stok serial</h2>{}
        <label>Hadiah<select name='reward_id' required>{options}</select></label>
        <label>Serial key<input name='code' required minlength='5' maxlength='128' pattern='(?:[A-Za-z0-9]|-)+' autocomplete='off'></label>
        <div><button type='submit'>Tambah stok</button></div></form></div>",
        heading("GAME MASTER / INVENTORI", "Stok Game Key", "Pantau serial yang tersedia untuk penukaran poin."),
        csrf(&app));
    Ok(page(
        &app,
        Some(&gm),
        "/gm/stock",
        "Stok Game Key",
        feedback,
        content,
    ))
}

pub async fn audit(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let log: Vec<(String, String, String, String)> = sqlx::query_as("SELECT u.handle,a.action,a.subject,datetime(a.created_at,'unixepoch','+7 hours')
        FROM audit a JOIN users u ON u.id=a.actor_id WHERE u.role IN ('member','gm') ORDER BY a.id DESC LIMIT 100")
        .fetch_all(&app.db).await?;
    let mut rows: String = log
        .iter()
        .map(|(actor, action, subject, date)| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} WIB</td></tr>",
                esc(actor),
                esc(action),
                esc(subject),
                esc(date)
            )
        })
        .collect();
    if rows.is_empty() {
        rows = "<tr><td colspan='4'>Belum ada aktivitas.</td></tr>".to_owned();
    }
    let content = format!("{}<div class='table-scroll'><table><thead>
       <tr><th>Akun</th><th>Aktivitas</th><th>Rincian</th><th>Waktu</th></tr></thead><tbody>{rows}</tbody></table></div>",
       heading("GAME MASTER / AUDIT", "Audit Klaim User", "100 aktivitas terakhir untuk survei, redeem, giveaway, dan stok."));
    Ok(page(
        &app,
        Some(&gm),
        "/gm/audit",
        "Audit Klaim User",
        Feedback::default(),
        content,
    ))
}
