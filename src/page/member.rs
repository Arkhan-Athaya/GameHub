use std::fmt::Write;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::Html,
};
use sqlx::FromRow;

use super::layout::{action, cards, countdown, csrf, esc, giveaway_status, heading, page};
use crate::{
    auth,
    backend::db,
    models::{App, Feedback, Result, Role},
};

pub async fn home(State(app): State<App>, headers: HeaderMap) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let (count, points): (i64, i64) = sqlx::query_as("SELECT count(*),coalesce(sum(points),0) FROM surveys s
        WHERE active=1 AND NOT EXISTS(SELECT 1 FROM survey_answers a WHERE a.survey_id=s.id AND a.user_id=?)")
        .bind(user.id).fetch_one(&app.db).await?;
    let entries: i64 = sqlx::query_scalar("SELECT count(*) FROM giveaway_entries WHERE user_id=?")
        .bind(user.id)
        .fetch_one(&app.db)
        .await?;
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM serial_keys WHERE owner_id=?")
        .bind(user.id)
        .fetch_one(&app.db)
        .await?;
    let games = db::games(&app.db, "", "").await?;
    let content = format!("<section class='panel price-line summary'>{}<div class='metric'><span>Saldo Poin</span><strong>{} PTS</strong></div></section>
        <section class='portal-grid'>
        <article><p class='eyebrow'>SURVEI PERUSAHAAN</p><h2>{count} survei tersedia</h2><p>Hingga +{points} PTS</p>{}</article>
        <article><p class='eyebrow'>BRANKAS KEY AKTIVASI</p><h2>{keys} serial tersimpan</h2><p>Key dari penukaran poin</p>{}</article>
        <article><p class='eyebrow'>GIVEAWAY KOMUNITAS</p><h2>{entries} pendaftaran</h2><p>Lihat status persetujuan</p>{}</article>
        </section><section><h2>Rekomendasi Pilihan</h2>{}</section>",
        heading("BERANDA MEMBER", &format!("Selamat datang, {}", esc(&user.handle)),
            "Kumpulkan poin lewat survei sponsor dan tukarkan di GameHub."),
        user.points, action("Isi survei", "/member/surveys"), action("Buka brankas", "/member/vault"),
        action("Lihat giveaway", "/member/giveaways"), cards(&games[..games.len().min(4)]));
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
        (SELECT count(*) FROM serial_keys WHERE reward_id=r.id AND owner_id IS NULL) stock,
        EXISTS(SELECT 1 FROM serial_keys WHERE reward_id=r.id AND owner_id=?) owned FROM rewards r ORDER BY id")
        .bind(user.id).fetch_all(&app.db).await?;
    let mut tasks = String::new();
    for item in work {
        let control = if let Some(awarded) = item.awarded {
            format!("<p>Selesai · +{awarded} PTS</p>")
        } else {
            format!("<form method='post' action='/api/member/surveys/{}'>{}
              <label>{}<textarea name='answer' minlength='3' maxlength='1500' required rows='3'></textarea></label>
              <div><button type='submit'>Kirim jawaban · +{} PTS</button></div></form>",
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
            <strong>{} PTS</strong><form method='post' action='/api/member/rewards/{}'>{}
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
            "Survei & Tukar Poin",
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
        datetime(k.assigned_at,'unixepoch','+7 hours') FROM serial_keys k JOIN rewards r ON r.id=k.reward_id
        WHERE k.owner_id=? ORDER BY k.assigned_at DESC,k.id DESC",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let entries: String = keys.iter().map(|(title, platform, code, date)| {
        format!("<li class='panel'><strong>{}</strong><p class='subtle'>{} · {} WIB</p>
            <p><label>Serial aktivasi <input type='text' value='{}' readonly size='18' spellcheck='false'></label></p></li>",
            esc(title), esc(platform), esc(date), esc(code))
    }).collect();
    let inventory = if entries.is_empty() {
        format!(
            "<p>Belum ada key di brankas.</p>{}",
            action("Tukar poin", "/member/surveys")
        )
    } else {
        format!("<p>Untuk menyalin serial, pilih kolomnya lalu tekan Ctrl+A dan Ctrl+C. Di Mac, gunakan Command. Di HP, tekan lama serial untuk menyalin.</p>
            <ul class='portal-grid inventory'>{entries}</ul><p><small>Serial berawalan DEMO merupakan kode simulasi.</small></p>")
    };
    let content = format!(
        "{}{inventory}",
        heading(
            "MEMBER / INVENTORI",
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
    open: bool,
    status: Option<String>,
}

pub async fn giveaways(
    State(app): State<App>,
    headers: HeaderMap,
    Query(feedback): Query<Feedback>,
) -> Result<Html<String>> {
    let user = auth::require(&app, &headers, Role::Member).await?;
    let events = sqlx::query_as::<_, Giveaway>(
        "SELECT g.*,g.closes_at>unixepoch() open,e.status FROM giveaways g
        LEFT JOIN giveaway_entries e ON e.giveaway_id=g.id AND e.user_id=? ORDER BY g.id",
    )
    .bind(user.id)
    .fetch_all(&app.db)
    .await?;
    let mut rows = String::new();
    for event in events {
        let control = match event.status {
            Some(ref status) => format!("<span>{}</span>", giveaway_status(status)),
            None if event.open => format!(
                "<form method='post' action='/api/member/giveaways/{}'>{}
                <button type='submit'>Gabung giveaway</button></form>",
                event.id,
                csrf(&app)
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
