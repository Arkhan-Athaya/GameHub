use std::{process::Stdio, time::Duration};
use axum::{extract::State, http::{HeaderMap}, response::{Html, Redirect}, Form, Json};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use crate::{auth, models::{App, Error, Feedback, Result, Role}, views::layout::{csrf, esc, heading, page}};

static SYNC: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
struct Batch { source: String, ok: bool, offers: Vec<Offer>, error: Option<String> }
#[derive(Deserialize, FromRow)]
struct Offer { #[serde(rename="key")] offer_key: String, title: String, url: String, price: String, original: String, currency: String, discount: i32, end: i64 }

fn valid(source: &str, o: &Offer) -> bool {
    let prefix = match source {
        "Steam"=>"https://store.steampowered.com/app/",
        "Epic Games"=>"https://store.epicgames.com/en-US/p/",
        "GOG"=>"https://www.gog.com/en/game/",
        _=>return false
    };
    let Some(slug)=o.url.strip_prefix(prefix) else {return false;};
    !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b==b'-' || b==b'_')
        && !o.offer_key.is_empty() && o.offer_key.len()<=160 && o.title.chars().count()<=140
        && !o.title.trim().is_empty() && o.price.len()<=40 && o.original.len()<=40
        && !o.currency.is_empty() && o.currency.len()<=8 && o.currency.bytes().all(|b|b.is_ascii_uppercase())
        && (1..=100).contains(&o.discount) && o.end>=0 && o.url.len()<=512
}

async fn status(app: &App, source: &str, ok: bool, message: &str) -> Result<()> {
    sqlx::query("INSERT INTO marketplace_sync(source,attempted_at,ok,message) VALUES(?,UNIX_TIMESTAMP(),?,?)
        ON DUPLICATE KEY UPDATE attempted_at=VALUES(attempted_at),ok=VALUES(ok),message=VALUES(message)")
        .bind(source).bind(ok).bind(message).execute(&app.db).await?;
    Ok(())
}

async fn synchronize(app: &App) -> Result<()> {
    let _guard=SYNC.try_lock().map_err(|_|Error::conflict("Sinkronisasi sedang berjalan."))?;
    let python=std::env::var("GAMEHUB_PYTHON").unwrap_or_else(|_|if cfg!(windows){"python".into()}else{"python3".into()});
    let mut command=tokio::process::Command::new(python);
    command.arg(concat!(env!("CARGO_MANIFEST_DIR"),"/python_logic/marketplace.py"))
        .env("PYTHONIOENCODING","utf-8").stdin(Stdio::null()).kill_on_drop(true);
    let output=tokio::time::timeout(Duration::from_secs(50),command.output()).await;
    let batches: Option<Vec<Batch>>=match output {
        Ok(Ok(o)) if o.status.success()=>serde_json::from_slice(&o.stdout).ok(),
        _=>None
    };
    let Some(batches)=batches else {
        for source in ["Steam","Epic Games","GOG"] {status(app,source,false,"Python atau koneksi tidak tersedia.").await?;}
        return Ok(());
    };
    for source in ["Steam","Epic Games","GOG"] {
        let Some(batch)=batches.iter().find(|b|b.source==source) else {
            status(app,source,false,"Respons sumber tidak tersedia.").await?; continue;
        };
        if !batch.ok {
            let message=format!("Gagal mengambil data: {}",batch.error.as_deref().unwrap_or("unknown").chars().take(60).collect::<String>());
            status(app,source,false,&message).await?; continue;
        }
        let mut tx=app.db.begin().await?;
        sqlx::query("UPDATE marketplace_offers SET active=FALSE WHERE source=?").bind(source).execute(&mut *tx).await?;
        for o in batch.offers.iter().take(48).filter(|o|valid(source,o)) {
            sqlx::query("INSERT INTO marketplace_offers(source,offer_key,title,url,price,original,currency,discount,ends_at,seen_at,active)
                VALUES(?,?,?,?,?,?,?,?,?,UNIX_TIMESTAMP(),TRUE) ON DUPLICATE KEY UPDATE title=VALUES(title),url=VALUES(url),
                price=VALUES(price),original=VALUES(original),currency=VALUES(currency),discount=VALUES(discount),ends_at=VALUES(ends_at),seen_at=VALUES(seen_at),active=TRUE")
                .bind(source).bind(&o.offer_key).bind(&o.title).bind(&o.url).bind(&o.price).bind(&o.original)
                .bind(&o.currency).bind(o.discount).bind(o.end).execute(&mut *tx).await?;
            // Deduplicate alerts by source, product, observed price and promo end.
            let event=format!("{}|{}|{}|{}|{}",source,o.offer_key,o.currency,o.price,o.end);
            let inserted=sqlx::query("INSERT IGNORE INTO marketplace_events(event_key) VALUES(SHA2(?,256))")
                .bind(&event).execute(&mut *tx).await?;
            if inserted.rows_affected()==1 {
                let title=if o.discount==100 {"Promo gratis marketplace"} else {"Diskon marketplace"};
                let body=format!("{} · {} · {} {} · Diskon {}%. Lihat penawaran marketplace untuk detail.",o.title,source,o.currency,o.price,o.discount);
                let notice=sqlx::query("INSERT INTO notifications(title,body,created_at) VALUES(?,?,UNIX_TIMESTAMP())")
                    .bind(title).bind(body).execute(&mut *tx).await?;
                sqlx::query("UPDATE marketplace_events SET notification_id=? WHERE event_key=SHA2(?,256)")
                    .bind(notice.last_insert_id() as i64).bind(&event).execute(&mut *tx).await?;
            }
        }
        tx.commit().await?;
        status(app,source,true,"Sinkronisasi selesai.").await?;
    }
    Ok(())
}

pub async fn worker(app: App) {
    let mut interval=tokio::time::interval(Duration::from_secs(900));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Err(error)=synchronize(&app).await {eprintln!("Marketplace: {}",error.1);}
    }
}

#[derive(Deserialize)]
pub struct Token {csrf:String}

pub async fn sync_now(State(app):State<App>,headers:HeaderMap,Form(form):Form<Token>)->Result<Redirect>{
    auth::check_csrf(&app,&form.csrf)?;
    auth::require(&app,&headers,Role::Admin).await?;
    // Run in the server task; the lock prevents overlapping network fetches.
    tokio::spawn(async move {if let Err(error)=synchronize(&app).await{eprintln!("Marketplace: {}",error.1);}});
    Ok(Redirect::to("/admin/marketplace"))
}

pub async fn public_page(State(app):State<App>,headers:HeaderMap)->Result<Html<String>>{
    let user=auth::current(&app,&headers).await?;
    let content=offers_content(&app).await?;
    Ok(page(&app,user.as_ref(),"/marketplace","Marketplace Live",Feedback::default(),content))
}
pub async fn admin_page(State(app):State<App>,headers:HeaderMap)->Result<Html<String>>{
    let user=auth::require(&app,&headers,Role::Admin).await?;
    let content=format!("<form class='panel section-head' method='post' action='/admin/marketplace/sync'>{}<span>Sinkron otomatis setiap 15 menit saat server berjalan.</span><button>Sinkronkan sekarang</button></form>{}",csrf(&app),offers_content(&app).await?);
    Ok(page(&app,Some(&user),"/admin/marketplace","Integrasi Marketplace",Feedback::default(),content))
}
async fn offers_content(app:&App)->Result<String>{
    let statuses:Vec<(String,bool,String,String)>=sqlx::query_as("SELECT source,ok,message,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(attempted_at),INTERVAL 7 HOUR),'%d/%m %H:%i') FROM marketplace_sync ORDER BY source").fetch_all(&app.db).await?;
    let states:String=["Steam","Epic Games","GOG"].iter().map(|source|{
        let state=statuses.iter().find(|s|s.0.as_str()==*source);
        let msg=state.map(|s|format!("{} · {} WIB · {}",if s.1{"Terhubung"}else{"Gagal / cache lama"},esc(&s.3),esc(&s.2))).unwrap_or_else(||"Menunggu sinkronisasi".into());
        format!("<article><h3>{source}</h3><p>{msg}</p></article>")
    }).collect();
    let rows:Vec<OfferRow>=sqlx::query_as("SELECT source,title,url,price,original,currency,discount,ends_at FROM marketplace_offers WHERE active AND (ends_at=0 OR ends_at>UNIX_TIMESTAMP()) ORDER BY discount DESC,source,title LIMIT 144").fetch_all(&app.db).await?;
    let items:String=rows.iter().map(|o|{
        let end=if o.ends_at>0 {crate::views::layout::countdown(o.ends_at)}else{"Batas waktu tidak tersedia".into()};
        format!("<article class='panel'><span class='tag'>{}</span><h3>{}</h3><p><strong>{} {}</strong> <del>{}</del></p><p>Diskon {}% · {end}</p><a role='button' class='outline' href='{}' target='_blank' rel='noopener noreferrer'>Lihat di toko</a></article>",esc(&o.source),esc(&o.title),esc(&o.currency),esc(&o.price),esc(&o.original),o.discount,esc(&o.url))
    }).collect();
    let empty=if items.is_empty(){"<p>Belum ada penawaran yang berhasil diambil.</p>"}else{""};
    Ok(format!("{}<div class='portal-grid'>{states}</div><p class='subtle'>Harga dan ketersediaan mengikuti data terakhir dari masing-masing toko. GOG ditampilkan dalam mata uang sumber; harga tidak dikonversi. Promo gratis Steam tidak selalu berarti gratis permanen.</p><div class='portal-grid'>{items}</div>{empty}",heading("MARKETPLACE / LIVE","Promo Marketplace","Penawaran Steam, Epic Games dan GOG yang diambil oleh Python Logic.")))
}
#[derive(FromRow)]
struct OfferRow{source:String,title:String,url:String,price:String,original:String,currency:String,discount:i32,ends_at:i64}

#[derive(Serialize)]
pub struct Unread {count:i64}
pub async fn unread(State(app):State<App>,headers:HeaderMap)->Result<Json<Unread>>{
    let user=auth::require(&app,&headers,Role::Member).await?;
    let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM notifications n LEFT JOIN notification_reads r ON r.notification_id=n.id AND r.user_id=?
        WHERE r.notification_id IS NULL AND (n.user_id=? OR (n.user_id IS NULL AND COALESCE((SELECT enabled FROM notification_preferences WHERE user_id=?),TRUE)))")
        .bind(user.id).bind(user.id).bind(user.id).fetch_one(&app.db).await?;
    Ok(Json(Unread{count}))
}
pub async fn read_all(State(app):State<App>,headers:HeaderMap,Form(form):Form<Token>)->Result<Redirect>{
    auth::check_csrf(&app,&form.csrf)?;
    let user=auth::require(&app,&headers,Role::Member).await?;
    sqlx::query("INSERT IGNORE INTO notification_reads(user_id,notification_id) SELECT ?,n.id FROM notifications n
        WHERE n.user_id=? OR (n.user_id IS NULL AND COALESCE((SELECT enabled FROM notification_preferences WHERE user_id=?),TRUE))")
        .bind(user.id).bind(user.id).bind(user.id).execute(&app.db).await?;
    Ok(Redirect::to("/member/notifications"))
}
