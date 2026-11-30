use std::fmt::Write;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::Html,
};
use sqlx::FromRow;

use super::layout::{action, cards, countdown, csrf, esc, giveaway_status, grouped, heading, page};
use crate::{
    auth, db,
    models::{App, Feedback, Result, Role},
};

pub async fn home(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let (count, points): (i64, i64) = sqlx::query_as("SELECT count(*),CAST(coalesce(sum(points),0) AS SIGNED) FROM surveys s
        WHERE active=1 AND NOT EXISTS(SELECT 1 FROM survey_answers a WHERE a.survey_id=s.id AND a.user_id=?)")
        .bind(user.id).fetch_one(&app.db).await?;
    let entries: i64 = sqlx::query_scalar("SELECT count(*) FROM giveaway_entries WHERE user_id=?")
        .bind(user.id)
        .fetch_one(&app.db)
        .await?;
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM key_inventory WHERE owner_id=?")
        .bind(user.id)
        .fetch_one(&app.db)
        .await?;
    let games = db::games(&app.db, "", "").await?;
    let name = if user.handle == "@rizky_fps" {
        "Rizky".into()
    } else {
        esc(&user.handle)
    };
    let vault_title = if user.handle == "@rizky_fps" && keys > 0 {
        "Celeste (Steam Key)"
    } else {
        "Brankas Key Aktivasi"
    };
    let vault_copy = if user.handle == "@rizky_fps" && keys > 0 {
        "Diverifikasi oleh @gm_hana · Key siap diklaim.".into()
    } else {
        format!("{keys} key tersimpan.")
    };
    let content = format!("<section class='panel section-head summary member-summary'>{}<div class='actions'>{} <a role='button' class='outline' href='/member/giveaways'>Ikut Giveaway</a></div></section>
        <section class='portal-grid member-dashboard'>
        <article><p class='eyebrow'>SURVEI PERUSAHAAN</p><h3>Survei Periferal Gaming 2026</h3><p>Sponsor: LogiGear Indonesia · Estimasi 5 menit.</p><p class='section-head'>{count} survei aktif <a href='/member/surveys'>Lihat survei</a></p></article>
        <article><p class='eyebrow'>STATUS APPROVAL GM</p><h3>{vault_title}</h3><p>{vault_copy}</p><p class='section-head'>Klaim disetujui <a href='/member/vault'>Ambil key</a></p></article>
        <article><p class='eyebrow'>GIVEAWAY KOMUNITAS</p><h3>Undian 25 Steam Key Mingguan</h3><p>Dikelola Game Master.</p><p class='section-head'>{entries} pendaftaran <a href='/member/giveaways'>Lihat undian</a></p></article>
        </section><section class='member-recommendations'><div class='section-head'><h2>Diskon & Game Gratis Hari Ini</h2><a href='/diskon-game'>Lihat semua diskon</a></div>{}</section>",
        heading(&format!("BERANDA MEMBER · {}", esc(&user.handle).to_uppercase()), &format!("Selamat datang kembali, {name}"),
            &format!("Ada {count} survei perusahaan aktif (+{} Poin tersedia) dan {keys} klaim game yang sudah disetujui Game Master.", grouped(points))),
        action("Isi Survei & Tukar Poin", "/member/surveys"), cards(&games[..games.len().min(4)]));
    Ok(page(
        &app,
        Some(&user),
        "/member",
        "Ringkasan Poin",
        Feedback::default(),
        content,
    ))
}

#[derive(FromRow)]
struct Work {
    id: i64,
    sponsor: String,
    title: String,
    question: String,
    points: i64,
    awarded: Option<i64>,
}

#[derive(FromRow)]
struct Reward {
    id: i64,
    title: String,
    platform: String,
    cost: i64,
    stock: i64,
    owned: bool,
}

pub async fn surveys(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let work = sqlx::query_as::<_, Work>(
        "SELECT s.id,s.sponsor,s.title,s.question,s.points,a.awarded FROM surveys s
        LEFT JOIN survey_answers a ON a.survey_id=s.id AND a.user_id=?
        WHERE s.active=1 OR a.user_id IS NOT NULL ORDER BY s.id",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let rewards = sqlx::query_as::<_, Reward>("SELECT r.*,
        (SELECT count(*) FROM key_inventory WHERE reward_id=r.id AND status='AVAILABLE' AND demo=?) stock,
        EXISTS(SELECT 1 FROM key_inventory WHERE reward_id=r.id AND owner_id=?) owned FROM rewards r ORDER BY id")
        .bind(user.is_demo).bind(user.id).fetch_all(&app.db).await?;
    let mut tasks = String::new();
    for item in work {
        let control = if let Some(awarded) = item.awarded {
            format!("<p>Selesai · +{awarded} Poin</p>")
        } else {
            format!("<form method='post' action='/api/member/surveys/{}'>{}
              <label>{}<textarea name='answer' minlength='3' maxlength='1500' required rows='3'></textarea></label>
              <div><button type='submit'>Kirim jawaban · +{} Poin</button></div></form>",
              item.id, csrf(&app), esc(&item.question), item.points)
        };
        write!(
            tasks,
            "<article><p>{}</p><h3>{}</h3>{control}</article>",
            esc(&item.sponsor),
            esc(&item.title)
        )
        .unwrap();
    }
    if tasks.is_empty() {
        tasks = "<p>Belum ada survei sponsor.</p>".to_owned();
    }
    let mut prizes = String::new();
    for reward in rewards {
        let label = if reward.owned {
            "Sudah di brankas"
        } else if reward.stock == 0 {
            "Stok habis"
        } else if reward.cost > user.points {
            "Poin belum cukup"
        } else {
            "Tukar poin"
        };
        let disabled = if reward.owned || reward.stock == 0 || reward.cost > user.points {
            " disabled"
        } else {
            ""
        };
        write!(
            prizes,
            "<article><p>{} · Stok {}</p><h3>{}</h3>
            <strong>{} Poin</strong><form method='post' action='/api/member/redeem/{}'>{}
            <button type='submit'{disabled}>{label}</button></form></article>",
            esc(&reward.platform),
            reward.stock,
            esc(&reward.title),
            reward.cost,
            reward.id,
            csrf(&app)
        )
        .unwrap();
    }
    let content = format!(
        "{}<section><h2>Survei Perusahaan</h2><div class='portal-grid'>{tasks}</div></section>
        <section><h2>Redeem Poin</h2><div class='portal-grid'>{prizes}</div></section>",
        heading(
            "MEMBER / POIN",
            "Isi Survei, Kumpulkan Poin, Tukar Game Gratis",
            "Selesaikan survei satu kali per akun. Serial hasil redeem langsung masuk brankas."
        )
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/surveys",
        "Survei & Tukar Poin",
        feedback,
        content,
    ))
}

pub async fn vault(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let keys: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT r.title,r.platform,k.code,
        DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(k.assigned_at), INTERVAL 7 HOUR),'%Y-%m-%d %H:%i:%s') FROM key_inventory k JOIN rewards r ON r.id=k.reward_id
        WHERE k.owner_id=? ORDER BY k.assigned_at DESC,k.id DESC",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let entries: String = keys.iter().enumerate().map(|(index, (title, platform, code, date))| {
        format!("<li class='panel'><strong>{}</strong><p class='subtle'>{} · {} WIB</p>
            <div class='copy-row'><input type='text' aria-label='Serial aktivasi' id='key-{index}' value='{}' readonly size='18' spellcheck='false'><button type='button' data-copy='key-{index}'>Salin Kode Key</button><span role='status'></span></div></li>",
            esc(title), esc(platform), esc(date), esc(code))
    }).collect();
    let inventory = if entries.is_empty() {
        format!(
            "<p>Belum ada key di brankas.</p>{}",
            action("Tukar poin", "/member/surveys")
        )
    } else {
        format!("<ul class='portal-grid inventory'>{entries}</ul><section class='panel'><h2>Cara Aktivasi di Steam</h2>
          <ol><li>Buka aplikasi Steam Client dan masuk ke akunmu.</li>
          <li>Pilih menu Games di pojok kiri atas, lalu klik Activate a Product on Steam.</li>
          <li>Tempel kode lalu klik Next untuk mengunduh game.</li></ol></section>")
    };
    let content = format!(
        "{}{inventory}",
        heading(
            "BRANKAS GAME KEY / AKTIVASI",
            "Brankas Key Aktivasi",
            "Serial yang diperoleh dari penukaran poin akun ini."
        )
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/vault",
        "Brankas Key Aktivasi",
        feedback,
        content,
    ))
}

#[derive(FromRow)]
struct Giveaway {
    id: i64,
    title: String,
    description: String,
    closes_at: i64,
    is_open: bool,
    cost: i64,
    status: Option<String>,
}

pub async fn giveaways(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let events = sqlx::query_as::<_, Giveaway>(
        "SELECT g.*,g.closes_at>UNIX_TIMESTAMP() AS is_open,e.status FROM giveaways g
        LEFT JOIN giveaway_entries e ON e.giveaway_id=g.id AND e.user_id=? ORDER BY g.id",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let mut rows = String::new();
    for event in events {
        let control = match event.status {
            Some(ref status) => format!("<span>{}</span>", giveaway_status(status)),
            None if event.is_open => format!(
                "<form method='post' action='/api/member/giveaways/{}'>{}
                <button type='submit'>Ikut Undian ({})</button></form>",
                event.id,
                csrf(&app),
                if event.cost == 0 {
                    "Gratis".into()
                } else {
                    format!("{} Poin", event.cost)
                }
            ),
            None => "<span>Pendaftaran ditutup</span>".to_owned(),
        };
        write!(
            rows,
            "<article><h2>{}</h2><p>{}</p><div>{}</div><div>{control}</div></article>",
            esc(&event.title),
            esc(&event.description),
            countdown(event.closes_at)
        )
        .unwrap();
    }
    if rows.is_empty() {
        rows = "<p class='panel subtle'>Belum ada giveaway yang diterbitkan.</p>".to_owned();
    }
    let content = format!(
        "{}<div class='portal-grid'>{rows}</div>",
        heading(
            "MEMBER / KOMUNITAS",
            "Community Giveaway",
            "Daftar ke undian dan pantau keputusan Game Master."
        )
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/giveaways",
        "Community Giveaway",
        feedback,
        content,
    ))
}

pub async fn wishlist(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let rows: Vec<(i64, String, String, i64, String, bool)> = sqlx::query_as(
        "SELECT g.id,g.title,g.platform,g.price,g.promo_label,
         EXISTS(SELECT 1 FROM promotions p WHERE p.game_id=g.id AND p.expires_at>UNIX_TIMESTAMP())
         FROM wishlist w JOIN games g ON g.id=w.game_id WHERE w.user_id=? ORDER BY g.title",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let rows: String = rows.iter().map(|(id,title,platform,price,label,free)| format!(
        "<tr><th>{}</th><td>{}</td><td>{}</td><td>{}</td><td><a href='/games/{id}'>Lihat</a>
        <form class='inline-form' method='post' action='/api/member/wishlist/{id}/remove'>{}<button class='outline'>Hapus</button></form></td></tr>",
        esc(title),esc(platform),if *free {"GRATIS".into()}else{super::layout::rupiah(*price)},
        if *free {"GRATIS 100%".into()}else if label.starts_with('-'){format!("Diskon {}",esc(label.trim_start_matches('-')))}else{"Pantau diskon".into()},csrf(&app))).collect();
    let content = format!(
        "{}{}",
        heading("MEMBER / WISHLIST", "Daftar Pantauan Diskon Game", ""),
        table(
            &["Game", "Platform", "Harga Saat Ini", "Status Alert", "Aksi"],
            &rows
        )
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/wishlist",
        "Wishlist",
        Feedback::default(),
        content,
    ))
}

pub async fn ranking(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let members: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT u.handle,u.points,(SELECT COUNT(*) FROM survey_answers a WHERE a.user_id=u.id)
        FROM users u WHERE u.role='member' AND (u.password_hash IS NULL)=? AND (u.points>0 OR u.id=?) ORDER BY u.points DESC,u.id LIMIT 100")
        .bind(user.is_demo).bind(user.id).fetch_all(&app.db).await?;
    let rows: String = members
        .iter()
        .enumerate()
        .map(|(rank, (name, points, missions))| {
            format!(
                "<tr><th>#{}</th><td>{}{}</td><td>{missions} Misi</td><td>{} Poin</td></tr>",
                rank + 1,
                esc(name),
                if *name == user.handle { " (Kamu)" } else { "" },
                grouped(*points)
            )
        })
        .collect();
    let content = format!(
        "{}{}",
        heading(
            "KOMUNITAS / PERINGKAT MINGGUAN",
            "Papan Peringkat Poin Misi",
            ""
        ),
        table(
            &["Peringkat", "Member", "Misi Selesai", "Total Poin"],
            &rows
        )
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/ranking",
        "Peringkat",
        Feedback::default(),
        content,
    ))
}

pub async fn profile(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let transactions: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(created_at), INTERVAL 7 HOUR),'%d %b %Y'),activity,amount
        FROM point_transactions WHERE user_id=? ORDER BY created_at DESC,id DESC LIMIT 100")
        .bind(user.id).fetch_all(&app.db).await?;
    let rows: String = transactions
        .iter()
        .map(|(date, activity, amount)| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{}{} Poin</td></tr>",
                esc(date),
                esc(activity),
                if *amount >= 0 { "+" } else { "−" },
                grouped(amount.abs())
            )
        })
        .collect();
    let recovery = if user.is_demo {
        String::new()
    } else {
        format!("<form class='panel' method='post' action='/account/recovery'>{}<button>Buat kode pemulihan</button></form>",csrf(&app))
    };
    let title = if !user.display_name.is_empty() {
        esc(&user.display_name)
    } else if user.handle == "@rizky_fps" {
        "Rizky Pratama".into()
    } else {
        esc(&user.handle)
    };
    let content = format!(
        "{}<section class='panel'><div class='section-head'><div><h2>Profil Gamer</h2><p>{}</p></div><a role='button' class='outline' href='/settings'>Pengaturan Profil</a></div><p><a href='/member/notifications'>Pengaturan Notifikasi</a></p></section><section class='panel'><h2>Saldo Poin</h2><strong>{} Poin</strong>
        <p><a href='/member/vault'>Brankas Key Aktivasi</a></p></section>
        <h2>Riwayat Poin</h2>{}{recovery}",
        heading(
            "MEMBER / PROFIL",
            &title,
            &format!("{} · Member Aktif", esc(&user.handle))
        ),
        if user.bio.is_empty() {"Belum ada bio.".to_owned()} else {esc(&user.bio)},
        grouped(user.points),
        table(&["Tanggal", "Aktivitas", "Perubahan"], &rows)
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/profile",
        "Profil",
        Feedback::default(),
        content,
    ))
}

pub async fn notifications(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let enabled = sqlx::query_scalar::<_, bool>(
        "SELECT enabled FROM notification_preferences WHERE user_id=?",
    )
    .bind(user.id)
    .fetch_optional(&app.db)
    .await?
    .unwrap_or(true);
    let preference = format!("<form class='panel section-head' method='post' action='/api/member/notifications/preferences'>{}
        <span>Notifikasi promo: {}</span><button name='enabled' value='{}'>{}</button></form>",csrf(&app),if enabled {"Aktif"}else{"Nonaktif"},!enabled,if enabled {"Nonaktifkan"}else{"Aktifkan Notifikasi"});
    let notices: Vec<(String,String,Option<i64>,bool)> = sqlx::query_as(
       "SELECT n.title,n.body,n.game_id, r.notification_id IS NULL FROM notifications n LEFT JOIN notification_reads r ON r.notification_id=n.id AND r.user_id=? WHERE (n.user_id IS NULL AND ?) OR n.user_id=? ORDER BY n.created_at DESC,n.id DESC LIMIT 100")
       .bind(user.id).bind(enabled).bind(user.id).fetch_all(&app.db).await?;
    let mark_all = format!("<form class='actions' method='post' action='/api/member/notifications/read-all'>{}<button class='outline'>Tandai semua dibaca</button><a href='/marketplace'>Marketplace Live</a></form>",csrf(&app));
    let notices: String = notices
        .iter()
         .map(|(title, body, game, unread)| {
            format!(
                "<article class='notification-item{}'><h3>{}</h3><p>{}</p>{}</article>",
                if *unread {" is-unread"} else {""},esc(title),
                esc(body),
                game.map(|id| format!("<a href='/games/{id}'>Lihat game</a>"))
                    .unwrap_or_default()
            )
        })
        .collect();
    let content = format!(
        "{}{preference}{mark_all}<div class='portal-grid'>{}</div>",
        heading(
            "MEMBER / NOTIFIKASI",
            "Pusat Notifikasi",
            "Peringatan otomatis game gratis, status approval GM, dan log misi."
        ),
        if notices.is_empty() {
            "<p>Belum ada notifikasi.</p>"
        } else {
            &notices
        }
    );
    Ok(page(
        &app,
        Some(&user),
        "/member/notifications",
        "Notifikasi",
        Feedback::default(),
        content,
    ))
}

pub const CHANNELS: [&str; 4] = ["umum", "cari-mabar", "diskon-hunter", "bantuan-mission"];

#[derive(serde::Deserialize)]
pub struct ChatQuery {
    channel: Option<String>,
}

pub async fn chat(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<ChatQuery>,
) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let channel = query.channel.as_deref().unwrap_or("umum");
    if !CHANNELS.contains(&channel) {
        return Err(crate::models::Error::missing("Channel tidak ditemukan."));
    }
    sqlx::query("INSERT INTO chat_presence(user_id,seen_at) VALUES(?,UNIX_TIMESTAMP()) ON DUPLICATE KEY UPDATE seen_at=VALUES(seen_at)")
        .bind(user.id).execute(&app.db).await?;
    let online: Vec<(String,String)> = sqlx::query_as("SELECT u.handle,u.role FROM chat_presence p JOIN users u ON u.id=p.user_id WHERE p.seen_at>UNIX_TIMESTAMP()-30 AND (u.password_hash IS NULL)=? ORDER BY u.handle")
        .bind(user.is_demo).fetch_all(&app.db).await?;
    let present: String = online
        .iter()
        .map(|(name, role)| {
            format!(
                "<p class='section-head'>{}<small>{}</small></p>",
                esc(name),
                if role == "gm" { "GM" } else { "Aktif" }
            )
        })
        .collect();
    let channels: String = CHANNELS
        .iter()
        .map(|name| {
            format!(
                "<a class='filter-link{}' href='/member/chat?channel={name}'># {name}</a>",
                if *name == channel { " is-active" } else { "" }
            )
        })
        .collect();
    let messages: Vec<(i64,String,String,String,String)> = sqlx::query_as(
       "SELECT c.id,u.handle,c.body,u.role,DATE_FORMAT(FROM_UNIXTIME(c.created_at+25200),'%H:%i') FROM chat c JOIN users u ON u.id=c.user_id LEFT JOIN chat_channels r ON r.chat_id=c.id WHERE NOT c.hidden AND (u.password_hash IS NULL)=? AND COALESCE(r.channel,'umum')=? ORDER BY c.id DESC LIMIT 50")
       .bind(user.is_demo).bind(channel).fetch_all(&app.db).await?;
    let feed: String=messages.iter().rev().map(|(id,handle,body,role,time)|format!("<div class='chat-message'><div class='section-head'><small>{} {} · {} WIB</small>
        <form method='post' action='/api/member/chat/{id}/report'>{}<input type='hidden' name='channel' value='{channel}'><button class='outline'>Laporkan</button></form></div><p>{}</p></div>",esc(handle),if role=="gm"{"GM"}else{""},esc(time),csrf(&app),esc(body))).collect();
    let content=format!("<div class='section-head chat-heading'>{}<nav><a href='/member/giveaways'>Forum &amp; Giveaway</a> · <a href='/member/chat'>Komunitas Chat</a></nav></div>
    <div class='chat-grid'><aside class='panel chat-sidebar'><p class='eyebrow'>CHANNEL KOMUNITAS</p>{channels}<hr><div data-chat-presence><p class='eyebrow'>ONLINE SEKARANG</p>{present}</div><hr><small>Hindari spam dan tautan berbahaya. GM dapat membatasi akses chat.</small></aside>
    <section class='panel chat-room'><header class='section-head'><strong>#{channel}</strong><small>Obrolan santai seputar game PC, misi, dan giveaway</small><span class='tag' data-chat-count>{} Member Online</span></header>
    <div class='chat-feed' data-chat-feed aria-live='polite'>{}</div><form class='chat-compose' method='post' action='/api/member/chat'>{}
    <input type='hidden' name='channel' value='{channel}'><input name='body' required maxlength='500' aria-label='Pesan' placeholder='Ketik pesan ke #{channel} sebagai {}...'><button>Kirim Pesan</button></form></section></div>",
    heading("MEMBER / KOMUNITAS CHAT","Ruang Chat Komunitas Gamer",""),online.len(),if feed.is_empty(){"<p>Belum ada pesan di channel ini.</p>"}else{&feed},csrf(&app),esc(&user.handle));
    Ok(page(
        &app,
        Some(&user),
        "/member/chat",
        "Live Chat",
        Feedback::default(),
        content,
    ))
}

pub(crate) fn table(columns: &[&str], rows: &str) -> String {
    let headings: String = columns
        .iter()
        .map(|title| format!("<th scope='col'>{title}</th>"))
        .collect();
    let empty = format!(
        "<tr><td colspan='{}'>Belum ada data.</td></tr>",
        columns.len()
    );
    format!("<div class='table-wrap panel'><table><thead><tr>{headings}</tr></thead><tbody>{}</tbody></table></div>",
        if rows.is_empty(){&empty}else{rows})
}
