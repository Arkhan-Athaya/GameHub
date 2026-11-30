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
        WHERE (?=FALSE OR u.password_hash IS NOT NULL)
        ORDER BY (e.status<>'pending'),e.id DESC",
    )
    .bind(app.full)
    .fetch_all(&app.db)
    .await?;
    let stock: i64 =
        sqlx::query_scalar("SELECT count(*) FROM key_inventory WHERE owner_id IS NULL AND (?=FALSE OR (status='AVAILABLE' AND demo=FALSE))")
            .bind(app.full)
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
        if app.full { "/gm/approval" } else { "/gm" },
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
        "SELECT r.id,r.title,r.platform,r.cost,
        (SELECT count(*) FROM key_inventory WHERE reward_id=r.id AND status='AVAILABLE' AND demo=?)
        FROM rewards r ORDER BY r.id",
    )
    .bind(gm.is_demo)
    .fetch_all(&app.db)
    .await?;
    let mut rows = String::new();
    let mut options = String::new();
    let total: i64 = stock.iter().map(|item| item.4).sum();
    for (id, title, platform, price, available) in stock {
        let title = esc(&title);
        write!(options, "<option value='{id}'>{title}</option>").unwrap();
        write!(
            rows,
            "<tr><td>{title}</td><td>{}</td><td>{} Poin</td><td>{available} Key</td></tr>",
            esc(&platform),
            super::layout::grouped(price)
        )
        .unwrap();
    }
    let content = format!("{}<section><h2>Ketersediaan Key per Judul</h2>{}</section>
      <form class='panel' method='post' action='/api/gm/keys'><h2>Tambah Stok Key Baru</h2>{}
        <label>Pilih Game Target<select name='reward_id' required>{options}</select></label>
        <label>Tempel Daftar Key (1 Baris = 1 Key)<textarea name='code' rows='4' maxlength='13000' required autocomplete='off'></textarea></label>
        <button>Simpan ke Inventori</button></form>",
        heading("GAME MASTER / INVENTORI GAME KEY", "Stok Game Key", &format!("Total Ready: {total} Key")),
        super::member::table(&["Game","Platform","Harga Poin","Sisa Stok"], &rows),csrf(&app));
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
    let log: Vec<(String, String, String, String)> = sqlx::query_as("SELECT u.handle,a.action,a.subject,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(a.created_at), INTERVAL 7 HOUR),'%Y-%m-%d %H:%i:%s')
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

pub async fn moderation(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let gm = auth::require(&app, &headers, Role::GameMaster).await?;
    let reports: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT c.id,u.handle,c.body FROM chat c JOIN users u ON u.id=c.user_id
        WHERE c.reported AND NOT c.hidden AND (u.password_hash IS NULL)=? ORDER BY c.id DESC LIMIT 100")
        .bind(gm.is_demo).fetch_all(&app.db).await?;
    let reports: String = reports.iter().map(|(id,who,body)|format!(
        "<tr><td>{}</td><td>{}</td><td><form class='actions' method='post' action='/api/gm/chat/{id}'>{}
        <button name='decision' value='hide'>Hapus Konten</button><button class='outline' name='decision' value='dismiss'>Abaikan Laporan</button></form></td></tr>",
        esc(who),esc(body),csrf(&app))).collect();
    let sanctions: Vec<(i64, String,String,String)> = sqlx::query_as(
        "SELECT u.id,u.handle,s.reason,s.kind FROM sanctions s JOIN users u ON u.id=s.user_id
        WHERE (u.password_hash IS NULL)=? AND (s.ends_at IS NULL OR s.ends_at>UNIX_TIMESTAMP()) ORDER BY u.handle")
        .bind(gm.is_demo).fetch_all(&app.db).await?;
    let sanctions: String = sanctions.iter().map(|(id,who,reason,kind)|format!(
        "<tr><td>{}</td><td>{}</td><td>{}</td><td><form method='post' action='/api/gm/sanctions/{id}/remove'>{}
        <button class='outline'>{}</button></form></td></tr>",esc(who),esc(reason),if kind=="mute" {
          "Mute Chat 24 Jam"
        }else{"Banned Permanen"},csrf(&app),if kind=="mute"{"Cabut Mute"}else{"Cabut Ban"})).collect();
    let giveaways: Vec<(i64, String, i64, i64, Option<String>)> = sqlx::query_as(
        "SELECT g.id,g.title,g.closes_at,
         (SELECT COUNT(*) FROM giveaway_entries e JOIN users a ON a.id=e.user_id WHERE e.giveaway_id=g.id AND (a.password_hash IS NULL)=?),
         u.handle FROM giveaways g LEFT JOIN giveaway_winners w ON w.giveaway_id=g.id AND w.demo=?
         LEFT JOIN users u ON u.id=w.user_id ORDER BY (g.closes_at>UNIX_TIMESTAMP()) DESC,g.id LIMIT ?")
        .bind(gm.is_demo).bind(gm.is_demo).bind(if app.full {50_i64}else{1_i64}).fetch_all(&app.db).await?;
    let giveaway: String = giveaways.into_iter().map(|(id, title, end, entries, winner)| {
        let control = if let Some(winner) = winner {
            format!("<span class='tag'>Pemenang: {}</span>",esc(&winner))
        } else {
            format!("<form method='post' action='/api/gm/giveaways/{id}/draw'>{}<button>Acak Pemenang</button></form>",csrf(&app))
        };
        format!("<div class='giveaway-tile section-head'><div><h3>{}</h3><p>{entries} Peserta · {}</p></div>{control}</div>",
            esc(&title),super::layout::countdown(end))
    }).collect();
    let inventory: Vec<(String, i64)> = sqlx::query_as(
        "SELECT r.title,COUNT(k.id) FROM rewards r LEFT JOIN key_inventory k
        ON r.id=k.reward_id AND k.status='AVAILABLE' AND k.demo=? WHERE (?=TRUE OR r.id IN (1,3,4))
        GROUP BY r.id,r.title ORDER BY r.id",
    )
    .bind(gm.is_demo)
    .bind(app.full)
    .fetch_all(&app.db)
    .await?;
    let inventory: String = inventory
        .iter()
        .map(|(title, count)| {
            format!(
                "<p class='section-head'><span>{}</span><span>{count} Key</span></p>",
                esc(title)
            )
        })
        .collect();
    let content=format!("{}<h2>Laporan Konten Komunitas</h2>{}
        <div class='portal-grid gm-overview'><article><h2>Undian Giveaway Aktif</h2>{giveaway}<a href='{}'>Kelola Giveaway</a></article>
        <article><h2>Stok Game Key GM</h2>{inventory}<a href='/gm/stock'>Stok Game Key</a></article></div>
        <div class='section-head moderation-title'><h2>Sanksi, Hukuman &amp; Banned User Nakal</h2><p>Tindak akun bot survei, spam chat, atau penyalahgunaan redeem</p></div>
        <form class='panel' method='post' action='/api/gm/sanctions'>{}<div class='form-grid sanction-fields'>
          <label>Username Target<input name='handle' placeholder='@akun_spam01' required maxlength='64'></label>
          <label>Jenis Hukuman<select name='kind'><option value='ban'>Banned Permanen</option><option value='mute'>Mute Chat 24 Jam</option></select></label>
          <label>Alasan Pelanggaran<input name='reason' placeholder='Bot Survei &amp; Spam Phishing' required maxlength='250'></label>
        </div><button>Terapkan Sanksi</button></form>{}",
        heading("GAME MASTER / KONTROL KOMUNITAS & GIVEAWAY","Moderasi Komunitas, Giveaway & Stok Key",""),
        super::member::table(&["Pelapor / Akun","Topik Dilaporkan","Tindakan GM"],&reports),if app.full {"/gm/approval"} else {"/gm"},csrf(&app),
        super::member::table(&["Username","Pelanggaran","Status Sanksi","Aksi GM"],&sanctions));
    Ok(page(
        &app,
        Some(&gm),
        "/gm/moderation",
        "Moderasi Live Chat",
        Feedback::default(),
        content,
    ))
}
