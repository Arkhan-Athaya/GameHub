use axum::{extract::{Query, State}, http::HeaderMap, response::Html};
use crate::{auth, models::{App, Feedback, Result, Role}};
use super::layout::{esc, grouped, icon, page};

fn metric(label: &str, value: i64, detail: &str, href: &str, glyph: &str) -> String {
    format!("<a class='ops-metric' href='{href}'><div class='ops-metric-label'>{}<span>{label}</span></div><strong>{}</strong><small>{detail}</small></a>", icon(glyph), grouped(value))
}
fn block(title: &str, detail: &str, url: &str, label: &str) -> String {
    format!("<section class='ops-block'><div><h3>{title}</h3><p>{detail}</p></div><a class='filter-link' href='{url}'>{label} ↗</a></section>")
}
fn empty_row(columns: usize, text: &str, rows: String) -> String {
    if rows.is_empty() {format!("<tr><td colspan='{columns}' class='subtle'>{text}</td></tr>")} else {rows}
}
async fn traffic(app: &App) -> Result<String> {
    let days: Vec<(String,i64)> = sqlx::query_as(
        "WITH RECURSIVE days(day,n) AS (SELECT DATE(UTC_TIMESTAMP()+INTERVAL 7 HOUR),0
         UNION ALL SELECT day-INTERVAL 1 DAY,n+1 FROM days WHERE n<6)
         SELECT DATE_FORMAT(d.day,'%d/%m'),COALESCE(t.hits,0) FROM days d LEFT JOIN traffic_daily t ON t.day=d.day ORDER BY d.day"
    ).fetch_all(&app.db).await?;
    let max=days.iter().map(|(_,n)|*n).max().unwrap_or(0).max(1);
    let sum:i64=days.iter().map(|(_,n)|*n).sum();
    let bars:String=days.iter().enumerate().map(|(i,(date,n))|{
        let x=35+i*76;
        let height=(*n as f64/max as f64*118.0).round() as u32;
        let y=150-height;
        format!("<g><title>{}: {} pageviews</title><rect x='{x}' y='{y}' width='42' height='{height}' rx='3' class='ops-bar'/><text x='{}' y='{}' text-anchor='middle'>{}</text><text x='{}' y='172' text-anchor='middle'>{}</text></g>",esc(date),n,x+21,y-6,grouped(*n),x+21,esc(date))
    }).collect();
    Ok(format!("<section class='ops-panel'><div class='ops-panel-head'><div><h2>Aktivitas storefront</h2><p>Pageviews 7 hari terakhir · WIB</p></div><a href='/admin/analytics'>Lihat analitik ↗</a></div><strong class='ops-total'>{}</strong><svg class='ops-chart' viewBox='0 0 560 182' role='img' aria-label='Grafik pageviews tujuh hari'><path d='M16 150H544 M16 91H544 M16 32H544' class='ops-gridlines'/>{bars}</svg></section>",grouped(sum)))
}
pub async fn admin_home(State(app):State<App>,headers:HeaderMap,Query(feedback):Query<Feedback>)->Result<Html<String>> {
    if !app.full || feedback.notice.is_some() {return super::admin::promotions(State(app),headers,Query(feedback)).await;}
    let admin=auth::require(&app,&headers,Role::Admin).await?;
    let counts:(i64,i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM users WHERE role='member' AND password_hash IS NOT NULL),
        (SELECT COUNT(*) FROM games),
        (SELECT COUNT(*) FROM marketplace_offers WHERE active AND (ends_at=0 OR ends_at>UNIX_TIMESTAMP())),
        (SELECT COUNT(*) FROM promotions WHERE expires_at>UNIX_TIMESTAMP()),
        (SELECT COUNT(*) FROM surveys WHERE active),
        (SELECT COUNT(*) FROM survey_answers s JOIN users u ON u.id=s.user_id WHERE u.password_hash IS NOT NULL)"
    ).fetch_one(&app.db).await?;
    let stats=[
        metric("Member terdaftar",counts.0,"Akun non-demo","/admin/accounts","accounts"),
        metric("Game lokal",counts.1,"Katalog yang dikelola","/admin/catalog","catalog"),
        metric("Penawaran live",counts.2,"Snapshot aktif marketplace","/admin/marketplace","free"),
        metric("Promo lokal aktif",counts.3,"Belum berakhir","/admin/promotions","free"),
        metric("Survei aktif",counts.4,"Kampanye tersedia","/admin/surveys","sponsor"),
        metric("Jawaban survei",counts.5,"Respons akun non-demo","/admin/surveys","analytics"),
    ].join("");
    let statuses:Vec<(String,bool,String,String)>=sqlx::query_as("SELECT source,ok,message,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(attempted_at),INTERVAL 7 HOUR),'%d/%m %H:%i') FROM marketplace_sync").fetch_all(&app.db).await?;
    let sources:String=["Steam","Epic Games","GOG"].iter().map(|name|{
        let state=statuses.iter().find(|s|s.0.as_str()==*name);
        let (cls,label,detail)=match state {
            Some(s) if s.1=>("good","Sinkron terakhir berhasil",format!("{} WIB",esc(&s.3))),
            Some(s)=>("warn","Gagal / cache sebelumnya",format!("{} · {} WIB",esc(&s.2),esc(&s.3))),
            None=>("idle","Belum sinkron","Belum ada hasil koneksi".into()),
        };
        format!("<div class='ops-source'><div><strong>{name}</strong><small>{detail}</small></div><span class='ops-state {cls}'>{label}</span></div>")
    }).collect();
    let log:Vec<(String,String,String,String)>=sqlx::query_as("SELECT u.handle,a.action,a.subject,DATE_FORMAT(DATE_ADD(FROM_UNIXTIME(a.created_at),INTERVAL 7 HOUR),'%d/%m %H:%i') FROM audit a JOIN users u ON u.id=a.actor_id WHERE u.password_hash IS NOT NULL ORDER BY a.id DESC LIMIT 10").fetch_all(&app.db).await?;
    let rows:String=log.iter().map(|(who,action,subject,date)|format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",esc(who),esc(action),esc(subject),esc(date))).collect();
    let rows=empty_row(4,"Belum ada aktivitas tercatat.",rows);
    let chart=traffic(&app).await?;
    let content=format!("<div class='ops-dashboard'><header class='ops-heading'><div><p class='eyebrow'>OPERATIONS / ADMINISTRATOR</p><h1>Ringkasan Operasional</h1><p>Pantau katalog, kampanye, akun, dan kesehatan integrasi dari satu tempat.</p></div><a role='button' href='/admin/promotions'>+ Terbitkan promo</a></header>
        <div class='ops-metrics'>{stats}</div><div class='ops-columns'>{chart}<section class='ops-panel'><div class='ops-panel-head'><div><h2>Kesehatan marketplace</h2><p>Status percobaan sinkronisasi terakhir</p></div><a href='/admin/marketplace'>Kelola ↗</a></div>{sources}</section></div>
        <section class='ops-panel'><div class='ops-panel-head'><div><h2>Aktivitas terbaru</h2><p>10 tindakan terakhir dari audit lokal</p></div></div><div class='table-wrap'><table><thead><tr><th>Akun</th><th>Tindakan</th><th>Rincian</th><th>Waktu (WIB)</th></tr></thead><tbody>{rows}</tbody></table></div></section>
        <div class='ops-shortcuts'>{}{}</div></div>",block("Python Logic","Jalankan simulasi OOP dan periksa hasil integrasi.","/admin/bridge","Buka Python"),block("Storefront","Lihat penawaran yang diterima pengguna.","/marketplace","Buka toko"));
    Ok(page(&app,Some(&admin),"/admin","Ringkasan Operasional",feedback,content))
}
pub async fn gm_home(State(app):State<App>,headers:HeaderMap,Query(feedback):Query<Feedback>)->Result<Html<String>>{
    if !app.full || feedback.notice.is_some(){return super::gm::approval(State(app),headers,Query(feedback)).await;}
    let gm=auth::require(&app,&headers,Role::GameMaster).await?;
    let counts:(i64,i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM giveaway_entries e JOIN users u ON u.id=e.user_id WHERE e.status='pending' AND u.password_hash IS NOT NULL),
        (SELECT COUNT(*) FROM chat c JOIN users u ON u.id=c.user_id WHERE c.reported AND NOT c.hidden AND u.password_hash IS NOT NULL),
        (SELECT COUNT(*) FROM key_inventory WHERE status='AVAILABLE' AND demo=FALSE),
        (SELECT COUNT(*) FROM giveaways WHERE closes_at>UNIX_TIMESTAMP()),
        (SELECT COUNT(*) FROM sanctions s JOIN users u ON u.id=s.user_id WHERE (s.ends_at IS NULL OR s.ends_at>UNIX_TIMESTAMP()) AND u.password_hash IS NOT NULL),
        (SELECT COUNT(*) FROM key_inventory WHERE status='CLAIMED' AND demo=FALSE)"
    ).fetch_one(&app.db).await?;
    let stats=[
        metric("Antrean approval",counts.0,"Pendaftaran belum diproses","/gm/approval","approval"),
        metric("Laporan chat",counts.1,"Konten perlu ditinjau","/gm/moderation","moderation"),
        metric("Key tersedia",counts.2,"Inventori siap klaim","/gm/stock","stock"),
        metric("Giveaway aktif",counts.3,"Event belum berakhir","/gm/moderation","community"),
        metric("Sanksi aktif",counts.4,"Mute atau ban berlaku","/gm/moderation","moderation"),
        metric("Key diklaim",counts.5,"Inventori teralokasi","/gm/audit","approval"),
    ].join("");
    let entries:Vec<(String,String)>=sqlx::query_as("SELECT u.handle,g.title FROM giveaway_entries e JOIN users u ON u.id=e.user_id JOIN giveaways g ON g.id=e.giveaway_id WHERE e.status='pending' AND u.password_hash IS NOT NULL ORDER BY e.id LIMIT 8").fetch_all(&app.db).await?;
    let pending:String=entries.iter().map(|(handle,title)|format!("<tr><td>{}</td><td>{}</td><td><span class='ops-state warn'>Menunggu</span></td></tr>",esc(handle),esc(title))).collect();
    let pending=empty_row(3,"Tidak ada pendaftaran menunggu.",pending);
    let stock:Vec<(String,i64)>=sqlx::query_as("SELECT r.title,COUNT(k.id) FROM rewards r LEFT JOIN key_inventory k ON r.id=k.reward_id AND k.status='AVAILABLE' AND k.demo=FALSE GROUP BY r.id,r.title ORDER BY COUNT(k.id),r.title LIMIT 8").fetch_all(&app.db).await?;
    let inventory:String=stock.iter().map(|(title,n)|format!("<div class='ops-source'><div><strong>{}</strong><small>{} key tersedia</small></div><span class='ops-state {}'>{}</span></div>",esc(title),grouped(*n),if *n==0{"warn"}else{"good"},if *n==0{"Habis"}else{"Tersedia"})).collect();
    let inventory=if inventory.is_empty(){"<p>Belum ada inventori.</p>".into()}else{inventory};
    let content=format!("<div class='ops-dashboard'><header class='ops-heading'><div><p class='eyebrow'>COMMUNITY / GAME MASTER</p><h1>Community Operations</h1><p>Prioritaskan antrean pengguna, moderasi dan distribusi game key.</p></div><a role='button' href='/gm/approval'>Kelola approval</a></header>
        <div class='ops-metrics'>{stats}</div><div class='ops-columns'><section class='ops-panel'><div class='ops-panel-head'><div><h2>Antrean keputusan</h2><p>8 pendaftaran tertua yang menunggu</p></div><a href='/gm/approval'>Tinjau semua ↗</a></div><div class='table-wrap'><table><thead><tr><th>Member</th><th>Giveaway</th><th>Status</th></tr></thead><tbody>{pending}</tbody></table></div></section>
        <section class='ops-panel'><div class='ops-panel-head'><div><h2>Stok prioritas</h2><p>Judul dengan jumlah stok terendah</p></div><a href='/gm/stock'>Kelola ↗</a></div>{inventory}</section></div>
        <div class='ops-shortcuts'>{}{}{}</div></div>",block("Moderasi komunitas","Tinjau laporan chat dan sanksi pengguna.","/gm/moderation","Tinjau"),block("Giveaway","Terbitkan event baru dan proses pendaftaran.","/gm/approval","Kelola"),block("Audit aktivitas","Tinjau rekam jejak klaim dan tindakan staf.","/gm/audit","Buka audit"));
    Ok(page(&app,Some(&gm),"/gm","Community Operations",feedback,content))
}
