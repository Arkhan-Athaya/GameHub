use std::{process::Stdio, time::Duration};
use axum::{extract::{Query, State}, http::{HeaderMap}, response::{Html, Redirect}, Form, Json};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use crate::{auth, models::{App, Error, Feedback, Result, Role}, views::layout::{csrf, esc, heading, page}};

static SYNC: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
struct Batch { source: String, ok: bool, offers: Vec<Offer>, error: Option<String> }
#[derive(Deserialize, FromRow)]
struct Offer { #[serde(rename="key")] offer_key: String, title: String, url: String, price: String, original: String, currency: String, discount: i32, end: i64, #[serde(default)] idr: Option<i64>, #[serde(default)] original_idr: Option<i64>, #[serde(default)] cover: String, #[serde(default)] rate_date: String }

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
            let idr=o.idr.filter(|v|(0..=1_000_000_000_000).contains(v));
            let original=o.original_idr.filter(|v|(0..=1_000_000_000_000).contains(v));
            let cover=if safe_cover(&o.cover){o.cover.as_str()}else{""};
            let rate_date=if o.rate_date.len()==10 && o.rate_date.bytes().all(|b|b.is_ascii_digit()||b==b'-'){o.rate_date.as_str()}else{""};
            sqlx::query("INSERT INTO marketplace_presentation(source,offer_key,idr,original_idr,cover,rate_date)
                VALUES(?,?,?,?,?,?) ON DUPLICATE KEY UPDATE idr=VALUES(idr),original_idr=VALUES(original_idr),cover=VALUES(cover),rate_date=VALUES(rate_date)")
                .bind(source).bind(&o.offer_key).bind(idr).bind(original).bind(cover).bind(rate_date)
                .execute(&mut *tx).await?;
            // Deduplicate alerts by source, product, observed price and promo end.
            let event=format!("{}|{}|{}|{}|{}",source,o.offer_key,o.currency,o.price,o.end);
            let inserted=sqlx::query("INSERT IGNORE INTO marketplace_events(event_key) VALUES(SHA2(?,256))")
                .bind(&event).execute(&mut *tx).await?;
            if inserted.rows_affected()==1 {
                let title=if o.discount==100 {"Promo gratis marketplace"} else {"Diskon marketplace"};
                let price=idr.map(|v|if v==0{"Gratis".into()}else{crate::views::layout::rupiah(v)}).unwrap_or_else(||format!("{} {}",o.currency,o.price));
                let body=format!("{} · {} · {} · Diskon {}%. Lihat penawaran marketplace untuk detail.",o.title,source,price,o.discount);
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

fn safe_cover(url:&str)->bool{
    const HOSTS:&[&str]=&["cdn.akamai.steamstatic.com","cdn.cloudflare.steamstatic.com","shared.akamai.steamstatic.com","shared.fastly.steamstatic.com","shared.cloudflare.steamstatic.com","cdn.fastly.steamstatic.com","store.akamai.steamstatic.com","store.fastly.steamstatic.com","store.cloudflare.steamstatic.com","images.gog-statics.com","cdn1.epicgames.com","cdn2.unrealengine.com","cdn1.unrealengine.com"];
    url.len()<=1024 && url.strip_prefix("https://").and_then(|s|s.split_once('/')).is_some_and(|(host,_)|HOSTS.contains(&host))
        && !url.chars().any(|c|c.is_control()||c.is_whitespace())
}

#[derive(Default,Deserialize)]
pub struct StoreFilter {
    #[serde(default)] q:String,
    #[serde(default)] store:String,
    #[serde(default)] sort:String,
    #[serde(default)] page:usize,
    #[serde(default)] free:bool,
}

fn encode(value:&str)->String {
    let mut result=String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric()||matches!(byte,b'-'|b'_'|b'.'|b'~'){result.push(byte as char)}
        else{result.push_str(&format!("%{byte:02X}"))}
    }
    result
}
fn filter_url(f:&StoreFilter,store:&str,p:usize)->String{
    format!("/marketplace?store={}&q={}&sort={}&page={}&free={}",encode(store),encode(&f.q),encode(&f.sort),p,f.free)
}
fn money(n:i64)->String{
    if n==0{return "Gratis".into()}
    if n<1_000_000 {return crate::views::layout::rupiah(n)}
    let (unit,divisor)=if n>=1_000_000_000{("M",1_000_000_000)}else{("jt",1_000_000)};
    let rounded=(n*100+divisor/2)/divisor;
    let whole=rounded/100;
    let frac=rounded%100;
    if frac==0{format!("Rp {whole} {unit}")}else if frac%10==0{format!("Rp {whole},{} {unit}",frac/10)}else{format!("Rp {whole},{frac:02} {unit}")}
}
fn price_markup(o:&OfferRow)->String{
    let current=o.idr.map(|n|money(n)).unwrap_or_else(||"Kurs belum tersedia".into());
    let exact=o.idr.map(crate::views::layout::rupiah).unwrap_or_else(||format!("{} {}",o.currency,o.price));
    let previous=o.original_idr.filter(|n|Some(*n)!=o.idr).map(|n|format!("<del title='{}'>{}</del>",esc(&crate::views::layout::rupiah(n)),esc(&money(n)))).unwrap_or_default();
    let detail=if o.currency=="IDR"{"Harga regional IDR".into()}else if o.rate_date.is_empty(){format!("{} {}",esc(&o.currency),esc(&o.price))}else{format!("Estimasi · {} {} · kurs {}",esc(&o.currency),esc(&o.price),esc(&o.rate_date))};
    format!("<div class='store-price' title='{}'>{previous}<strong>{}</strong><small>{detail}</small></div>",esc(&exact),esc(&current))
}
fn artwork(o:&OfferRow,priority:bool)->String{
    let img=o.cover.as_deref().filter(|s|safe_cover(s)).map(|s|format!("<img data-store-cover src='{}' alt='' width='460' height='215' {} decoding='async' referrerpolicy='no-referrer'>",esc(s),if priority{"fetchpriority='high'"}else{"loading='lazy'"})).unwrap_or_default();
    format!("<div class='store-art'><span>{}</span>{img}</div>",esc(&o.title))
}
fn offer_card(o:&OfferRow)->String{
    let end=if o.ends_at>0 {format!("<small class='store-end'>Berakhir {}</small>",crate::views::layout::countdown(o.ends_at))}else{String::new()};
    format!("<article class='store-card'><a class='store-art-link' href='{}' target='_blank' rel='noopener noreferrer'>{}</a><div class='store-card-body'><div class='store-card-meta'><span>{}</span><span class='store-discount'>-{}%</span></div><h3 title='{}'>{}</h3>{end}<div class='store-card-bottom'>{}<a class='store-buy' href='{}' target='_blank' rel='noopener noreferrer'>Lihat toko ↗</a></div></div></article>",esc(&o.url),artwork(o,false),esc(&o.source),o.discount,esc(&o.title),esc(&o.title),price_markup(o),esc(&o.url))
}

pub async fn public_page(State(app):State<App>,headers:HeaderMap,Query(filter):Query<StoreFilter>)->Result<Html<String>>{
    let user=auth::current(&app,&headers).await?;
    let content=offers_content(&app,filter).await?;
    Ok(page(&app,user.as_ref(),"/marketplace","Marketplace Live",Feedback::default(),content))
}
pub async fn admin_page(State(app):State<App>,headers:HeaderMap)->Result<Html<String>>{
    let user=auth::require(&app,&headers,Role::Admin).await?;
    let content=format!("{}<form class='panel section-head' method='post' action='/admin/marketplace/sync'>{}<span>Sinkron otomatis setiap 15 menit pada mode Full. Mode standar dapat sinkron manual.</span><button>Sinkronkan sekarang</button></form>{}<a role='button' class='outline' href='/marketplace'>Buka storefront</a>",heading("ADMIN / INTEGRASI","Integrasi Marketplace","Status sumber data dan sinkronisasi Python."),csrf(&app),source_status(&app).await?);
    Ok(page(&app,Some(&user),"/admin/marketplace","Integrasi Marketplace",Feedback::default(),content))
}
async fn source_status(app:&App)->Result<String>{
    let statuses:Vec<(String,bool,String,String)>=sqlx::query_as("SELECT source,ok,message,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(attempted_at),INTERVAL 7 HOUR),'%d/%m %H:%i') FROM marketplace_sync ORDER BY source").fetch_all(&app.db).await?;
    let states:String=["Steam","Epic Games","GOG"].iter().map(|source|{
        let state=statuses.iter().find(|s|s.0.as_str()==*source);
        let msg=state.map(|s|format!("{} · {} WIB · {}",if s.1{"Terhubung"}else{"Gagal / cache lama"},esc(&s.3),esc(&s.2))).unwrap_or_else(||"Menunggu sinkronisasi".into());
        format!("<div><strong>{source}</strong><small>{msg}</small></div>")
    }).collect();
    Ok(format!("<div class='store-status'>{states}</div>"))
}
async fn offers_content(app:&App,mut f:StoreFilter)->Result<String>{
    if !matches!(f.store.as_str(),""|"Steam"|"Epic Games"|"GOG"){f.store.clear()}
    if !matches!(f.sort.as_str(),"discount"|"price"|"title"){f.sort="discount".into()}
    f.q=f.q.trim().chars().take(80).collect();
    let mut rows:Vec<OfferRow>=sqlx::query_as("SELECT o.source,o.title,o.url,o.price,o.original,o.currency,o.discount,o.ends_at,p.idr,p.original_idr,p.cover,COALESCE(p.rate_date,'') AS rate_date FROM marketplace_offers o LEFT JOIN marketplace_presentation p ON p.source=o.source AND p.offer_key=o.offer_key WHERE o.active AND (o.ends_at=0 OR o.ends_at>UNIX_TIMESTAMP()) ORDER BY o.discount DESC,o.source,o.title LIMIT 144").fetch_all(&app.db).await?;
    // The storefront is a bounded snapshot, not a claim of a complete store catalog.
    let query=f.q.to_lowercase();
    rows.retain(|o|(f.store.is_empty()||o.source==f.store)&&o.title.to_lowercase().contains(&query)&&(!f.free||o.idr==Some(0)||o.discount==100));
    match f.sort.as_str(){"price"=>rows.sort_by_key(|o|o.idr.unwrap_or(i64::MAX)),"title"=>rows.sort_by(|a,b|a.title.to_lowercase().cmp(&b.title.to_lowercase())),_=>{}}
    let hero=if f.store.is_empty()&&f.q.is_empty()&&!f.free&&f.page<=1&&f.sort=="discount" {
        rows.iter().find(|o|o.source=="Epic Games"&&o.discount==100&&o.cover.as_deref().is_some_and(safe_cover))
            .or_else(||rows.iter().find(|o|o.cover.as_deref().is_some_and(safe_cover))).map(|o|format!("<section class='store-hero'>{}<div><p class='eyebrow'>SOROTAN · {}</p><h2>{}</h2><p>Penawaran pilihan dari katalog live.</p><div class='store-hero-action'>{}<a role='button' href='{}' target='_blank' rel='noopener noreferrer'>Buka marketplace ↗</a></div></div></section>",artwork(o,true),esc(&o.source),esc(&o.title),price_markup(o),esc(&o.url))).unwrap_or_default()
    }else{String::new()};
    let tabs:String=["","Steam","Epic Games","GOG"].iter().map(|store|format!("<a href='{}' {}>{}</a>",esc(&filter_url(&f,store,1)),if f.store==*store{"aria-current='page'"}else{""},if store.is_empty(){"Semua toko"}else{store})).collect();
    let options:String=[("discount","Diskon terbesar"),("price","Harga terendah"),("title","Nama A–Z")].iter().map(|(key,label)|format!("<option value='{key}' {}>{label}</option>",if f.sort==*key{"selected"}else{""})).collect();
    let total=rows.len();
    const SIZE:usize=12;
    let pages=total.div_ceil(SIZE).max(1);
    let current=f.page.clamp(1,pages);
    let start=(current-1)*SIZE;
    let items:String=rows.iter().skip(start).take(SIZE).map(offer_card).collect();
    let previous=if current>1{format!("<a class='filter-link' href='{}'>← Sebelumnya</a>",esc(&filter_url(&f,&f.store,current-1)))}else{String::new()};
    let next=if current<pages{format!("<a class='filter-link' href='{}'>Selanjutnya →</a>",esc(&filter_url(&f,&f.store,current+1)))}else{String::new()};
    let empty=if items.is_empty(){"<p class='panel'>Belum ada penawaran yang cocok. Ubah filter atau tunggu sinkronisasi.</p>"}else{""};
    let status=source_status(app).await?;
    Ok(format!("<section class='storefront'><header class='store-heading'><div><p class='eyebrow'>GAMEHUB / MARKETPLACE</p><h1>Jelajahi Penawaran Game</h1><p>Steam, Epic Games dan GOG · dalam Rupiah</p></div><a class='filter-link' href='/catalog'>Katalog lokal</a></header>{hero}
    <nav class='store-tabs' aria-label='Pilih marketplace'>{tabs}</nav>
    <form class='store-filters' method='get' action='/marketplace'><input type='hidden' name='store' value='{}'><label>Cari game<input type='search' name='q' maxlength='80' placeholder='Judul game...' value='{}'></label><label>Urutkan<select name='sort'>{options}</select></label><label class='store-free'><input type='checkbox' name='free' value='true' {}> Gratis saja</label><button>Filter</button></form>
    <div class='store-list-heading'><h2>Penawaran</h2><small>{total} hasil · Halaman {current}/{pages}</small></div><div class='store-grid'>{items}</div>{empty}<nav class='store-pages'>{previous}<span>{current} / {pages}</span>{next}</nav>
    <details class='panel store-info'><summary>Status sumber dan kurs</summary>{status}<p>Harga IDR dari toko dipakai apa adanya. Mata uang asing memakai estimasi kurs referensi Frankfurter pada tanggal yang ditampilkan; harga akhir, pajak dan ketersediaan mengikuti toko. Nilai jutaan disingkat; angka lengkap tersedia pada tooltip. Promo gratis tidak selalu berarti lisensi permanen.</p></details></section>",esc(&f.store),esc(&f.q),if f.free{"checked"}else{""}))
}
#[derive(FromRow)]
struct OfferRow{source:String,title:String,url:String,price:String,original:String,currency:String,discount:i32,ends_at:i64,idr:Option<i64>,original_idr:Option<i64>,cover:Option<String>,rate_date:String}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rupiah_compact(){assert_eq!(money(249500),"Rp 249.500");assert_eq!(money(1250000),"Rp 1,25 jt");assert_eq!(money(0),"Gratis");}
    #[test]fn cover_allowlist(){assert!(safe_cover("https://images.gog-statics.com/a.jpg"));assert!(!safe_cover("https://images.gog-statics.com.evil.test/a.jpg"));}
}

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
