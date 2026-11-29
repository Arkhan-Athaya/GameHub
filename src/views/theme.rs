use std::sync::OnceLock;

use axum::{http::header, response::IntoResponse};

use super::pico::PICO;

pub async fn stylesheet() -> impl IntoResponse {
    static STYLESHEET: OnceLock<String> = OnceLock::new();
    let css = STYLESHEET.get_or_init(|| format!("{PICO}\n{GAMEHUB}"));
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        css.as_str(),
    )
}

const GAMEHUB: &str = r#"
[data-theme="dark"] {
    --night: #0d0a1a;
    --panel: #161229;
    --raised: #1c1733;
    --line: #352d54;
    --aqua: #26e5e9;
    --paper: #f5f2ff;
    --quiet: #a29ab8;
    --pico-font-family: "JetBrains Mono", ui-monospace, monospace;
    --pico-font-size: 87.5%;
    --pico-border-radius: .45rem;
    --pico-background-color: var(--night);
    --pico-color: var(--paper);
    --pico-muted-color: var(--quiet);
    --pico-muted-border-color: var(--line);
    --pico-card-background-color: var(--panel);
    --pico-card-border-color: var(--line);
    --pico-card-box-shadow: none;
    --pico-primary: var(--aqua);
    --pico-primary-background: var(--aqua);
    --pico-primary-border: var(--aqua);
    --pico-primary-hover: #96ffff;
    --pico-primary-hover-background: #96ffff;
    --pico-primary-hover-border: #96ffff;
    --pico-primary-focus: #2ce6ea55;
    --pico-primary-inverse: var(--night);
    --pico-primary-underline: #2ce6ea80;
    --pico-secondary: var(--quiet);
    --pico-secondary-background: var(--raised);
    --pico-secondary-border: var(--line);
    --pico-form-element-background-color: var(--night);
    --pico-form-element-border-color: #494065;
    --pico-form-element-active-background-color: var(--night);
    --pico-form-element-active-border-color: var(--aqua);
    --pico-form-element-placeholder-color: var(--quiet);
    --pico-table-border-color: var(--line);
    --pico-form-element-spacing-vertical: .55rem;
    --pico-form-element-spacing-horizontal: .8rem;
}

body {
    display: flex;
    flex-direction: column;
    min-height: 100vh;
    overflow-wrap: anywhere;
}

h1, h2, h3, p {
    margin-bottom: .7rem;
}

h1, h2 {
    color: var(--paper);
    letter-spacing: -.025em;
    line-height: 1.15;
}

h1 { font-size: clamp(1.65rem, 4vw, 2.7rem); }
h2 { font-size: clamp(1.2rem, 2.3vw, 1.55rem); }
h3 { font-size: 1.07rem; }
a { text-underline-offset: .18em; }
a[role="button"], button, form button[type="submit"] { width: auto; }
form button[type="submit"] { margin-bottom: 0; }
button:disabled { opacity: .5; cursor: not-allowed; }
form, fieldset, table { margin-bottom: 0; }

.container {
    width: min(calc(100% - 3rem), 1232px);
    max-width: none;
    padding-inline: 0;
}

@font-face { font-family: "JetBrains Mono"; src: url("/static/fonts/jetbrains-mono-400.woff2") format("woff2"); font-weight: 400; font-display: swap; }
@font-face { font-family: "JetBrains Mono"; src: url("/static/fonts/jetbrains-mono-700.woff2") format("woff2"); font-weight: 700; font-display: swap; }
@font-face { font-family: Silkscreen; src: url("/static/fonts/silkscreen-400.woff2") format("woff2"); font-display: swap; }

h1, h2, h3, .game-title, .brand { font-family: Silkscreen, ui-monospace, monospace; font-weight: 400; letter-spacing: 0; }
h1 { font-size: clamp(1.45rem, 3vw, 2.3rem); }
h2 { font-size: clamp(1.12rem, 2vw, 1.55rem); }
h3 { font-size: 1.12rem; }
p, label, .subtle { color: var(--quiet); }
a:where(:not([role="button"]):not(.game-card):not(.tag):not(.filter-link):not(.brand)) { color: var(--paper); }
a[role="button"], button { font-size: .9rem; padding: 7px 13px; }
a.outline, button.outline { --pico-color: var(--paper); --pico-border-color: var(--line); }
a:focus-visible, button:focus-visible, summary:focus-visible { outline: 2px solid var(--aqua); outline-offset: 2px; }
.skip { position: absolute; clip-path: inset(50%); z-index: 2; }
.skip:focus { clip-path: none; background: var(--night); padding: 6px; }
.countdown { color: var(--aqua); font-variant-numeric: tabular-nums; white-space: nowrap; }

.site-bar, .session, .actions, .role-switch, .inline-form, .price-line {
    display: flex; align-items: center; flex-wrap: wrap; gap: 8px;
}
.site-header, .site-footer { border-block: 1px solid var(--line); }
.site-header { background: var(--night); padding: 0; border-top: 0; }
.site-footer { padding-block: 14px; margin-top: auto; border-bottom: 0; color: var(--quiet); font-size: .85rem; }
.site-bar { min-height: 54px; flex-wrap: nowrap; justify-content: space-between; gap: 16px; }
.site-bar .brand, .staff-brand .brand { display: inline-flex; align-items: center; white-space: nowrap; }
.brand { color: var(--paper); text-decoration: none; font-size: 1.05rem; }
.brand img { margin-right: 12px; }
.brand strong { color: var(--aqua); font-weight: inherit; }
.nav-search { display: flex; align-items: center; gap: 5px; padding: 3px 5px 3px 24px; width: min(100%, 560px);
  background: var(--panel) url("/static/art/search.svg") no-repeat 8px center / 13px; border: 1px solid var(--line); border-radius: 7px; }
.nav-search input[type="search"] { background: transparent; border: 0; margin: 0; height: 29px; padding: 0 6px; font-size: .87rem; appearance: none; }
.nav-search button, .session button, .staff-foot button { padding: 3px 10px; font-size: .85rem; white-space: nowrap; }
.session { flex-wrap: nowrap; white-space: nowrap; }
.nav-rail { border-top: 1px solid var(--line); }
.nav-inner { display: flex; justify-content: space-between; align-items: center; gap: 10px; }
.nav-inner > span { white-space: nowrap; color: var(--quiet); font-size: .8rem; }
.portal-nav ul { gap: 8px; margin: 0; padding: 4px 0; flex-wrap: wrap; }
.portal-nav li { padding: 0; }
.portal-nav a { display: block; margin: 0; font-size: .85rem; padding: 6px 8px; }
.portal-nav a:hover, .portal-nav a[aria-current] { background: var(--raised); }
.role-switch { gap: 4px; flex-wrap: nowrap; }
.role-switch button { font-size: .68rem; padding: 3px 6px; white-space: nowrap; }
.role-switch button[aria-current] { color: var(--night); border-color: var(--aqua); background: var(--aqua); }
@media (max-width: 1200px) { .nav-inner { flex-wrap: wrap; gap: 4px; padding-bottom: 5px; } }

.page-content { padding-block: 32px; flex: 1; min-width: 0; }
.page-content > * { margin-bottom: 26px; }
.page-title > p { margin-bottom: 8px; }
.page-title > p:last-child { max-width: 105ch; }
.page-title h1 { margin-block: 8px; }
.eyebrow { color: var(--quiet); font-size: .82rem; letter-spacing: .045em; }
.section-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.section-head :is(h2, p) { margin-bottom: 0; }
.staff-layout { display: grid; grid-template-columns: 256px minmax(0, 1fr); min-height: 100vh; }
.staff-layout .page-content { padding: 32px; }
.staff-nav { display: flex; flex-direction: column; gap: 14px; padding: 16px; border-right: 1px solid var(--line); }
.staff-brand { padding: 6px 0 20px; border-bottom: 1px solid var(--line); }
.staff-brand > span { display: block; padding-left: 31px; }
.staff-nav .portal-nav ul { display: block; }
.staff-nav .portal-nav a { margin-bottom: 4px; }
.staff-nav .portal-nav a[aria-current] { background: var(--aqua); color: var(--night); }
.staff-foot { margin-top: auto; padding-top: 16px; border-top: 1px solid var(--line); }
.staff-foot button { width: 100%; }
.staff-foot .role-switch { margin-top: 8px; flex-wrap: wrap; }
.staff-foot .role-switch button { width: auto; }
.staff-layout .page-title { padding-bottom: 12px; border-bottom: 1px solid var(--line); }
.panel, article, .game-card, .table-scroll { border: 1px solid var(--line); border-radius: 8px; background: var(--panel); box-shadow: none; }
.panel { padding: clamp(12px, 2vw, 24px); }
.panel > :last-child, article > :last-child { margin-bottom: 0; }
.hero { display: grid; grid-template-columns: minmax(0, 40.5%) minmax(0, 1fr); align-items: center; padding: 24px; gap: 24px; }
.hero .cover { aspect-ratio: 478 / 256; border-radius: 5px; }
.hero h2 { margin-block: 12px 18px; }
.hero .price-line { margin-block: 18px; gap: 24px; }
.hero :is(p, del) { color: var(--quiet); }
.cover { display: block; width: 100%; height: auto; aspect-ratio: 294 / 144; object-fit: cover; background: var(--raised); }
.cover-text { display: grid; align-items: end; padding: .8rem; color: var(--aqua); }
.tag { display: inline-block; padding: 3px 8px; font-size: .82rem; border-radius: 5px; text-decoration: none; white-space: nowrap; background: var(--raised); border: 1px solid var(--line); color: var(--paper); }
.tag.accent { color: var(--night); border-color: var(--aqua); background: var(--aqua); }
.filter-strip, .guest-cta { display: flex; justify-content: space-between; gap: 12px; align-items: center; }
.filter-strip { border-bottom: 1px solid var(--line); padding-bottom: 7px; }
.filter-strip select { width: auto; height: auto; margin: 0; padding: 4px 25px 4px 7px; font-size: .84rem; }
.filter-link { border: 1px solid var(--line); border-radius: 5px; color: var(--paper); padding: 5px 9px; text-decoration: none; }
.filter-link:hover { border-color: var(--aqua); }
.catalog, .portal-grid, .metric-grid { display: grid; gap: 16px; grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr)); }
.catalog { margin-block: 14px; grid-template-columns: repeat(4, minmax(0, 1fr)); }
.portal-grid > *, .metric-grid > * { min-width: 0; margin: 0; }
.game-card { display: block; overflow: hidden; color: var(--paper); text-decoration: none; }
.game-card:hover { color: var(--paper); border-color: var(--aqua); }
.card-info { min-height: 112px; padding: 14px 16px; }
.card-info span { display: block; }
.card-info .game-title { margin-bottom: 3px; }
.card-info .subtle { font-size: .85rem; }
.card-info .game-price { color: var(--paper); font-weight: 700; }
.card-info .section-head { margin-top: 14px; }
.guest-cta { padding: 18px 24px; }
.guest-cta :is(h3,p) { margin: 0; }
.guest-cta p { font-size: .85rem; }
.form-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px 12px; margin-bottom: 10px; }
.sanction-fields { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.form-grid :is(p,input,select) { margin: 0; }
.split { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); gap: 12px; align-items: start; }
.summary .page-title { margin-bottom: 0; }
.summary .page-title > :last-child { margin-bottom: 0; }
.summary .actions { flex-shrink: 0; }
.metric strong { display: block; font-size: 1.5rem; color: var(--paper); }
.metric span { color: var(--quiet); font-size: .85rem; }
.notice { border: 1px solid var(--aqua); border-radius: 6px; background: var(--panel); color: var(--aqua); padding: 10px 12px; }
.notice.warning { border-color: #ffcb86; color: #ffcb86; }
.table-wrap, .table-scroll { overflow: auto; padding: 0; }
.table-wrap table, .table-scroll table { margin: 0; }
.table-wrap :is(td,th), .table-scroll :is(td,th) { background: transparent; border-color: var(--line); }
.table-wrap thead, .table-scroll thead { background: var(--night); }
.dashboard-row { display: grid; grid-template-columns: 1.4fr 1fr; gap: 18px; }
.dashboard-bottom { grid-template-columns: 1fr 1.4fr; }
.traffic-bars { display: flex; align-items: flex-end; justify-content: space-around; gap: 8px; min-height: 205px; border-bottom: 1px solid var(--line); }
.traffic-bars > div { flex: 1; text-align: center; color: var(--quiet); }
.traffic-bars span { display: block; border-radius: 6px 6px 0 0; background: var(--raised); }
.traffic-bars > div:first-child span { background: var(--aqua); }
.bar-96 { height: 96px; } .bar-112 { height: 112px; } .bar-128 { height: 128px; }
.bar-144 { height: 144px; } .bar-160 { height: 160px; } .bar-176 { height: 176px; }
.auth-panel { max-width: 32rem; margin-inline: auto; padding: clamp(14px, 3vw, 24px); }
.inventory { padding-left: 0; list-style: none; }
.inventory li { list-style: none; }
.inventory .copy-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 8px; }
.inventory .copy-row input { margin: 0; }
.inventory .copy-row [role="status"] { grid-column: 1 / -1; }
#kompatibilitas h3, #sync-status { margin-top: 12px; }
@media (max-width: 1020px) {
    .nav-inner > span { display: none; }
    .staff-layout { grid-template-columns: 200px minmax(0, 1fr); }
}
@media (max-width: 800px) {
    .staff-layout, .split, .dashboard-row { grid-template-columns: minmax(0, 1fr); gap: 0; }
    .staff-layout .page-content { padding: 24px; }
    .summary { align-items: flex-start; flex-direction: column; }
    .staff-nav .portal-nav ul { display: flex; }
    .staff-foot { margin-top: 0; }
    .staff-foot button { width: auto; }
    .catalog { grid-template-columns: repeat(3, minmax(0, 1fr)); }
    .site-bar { flex-wrap: wrap; padding-block: 8px; }
    .nav-search { order: 3; width: 100%; }
    .filter-strip, .guest-cta { align-items: flex-start; flex-direction: column; }
}
@media (max-width: 600px) {
    .container { width: calc(100% - 2rem); }
    .hero, .filters, .sanction-fields { grid-template-columns: minmax(0, 1fr); }
    .catalog { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
    .card-info { padding: 10px; }
    .nav-inner { display: grid; overflow-x: auto; }
    .portal-nav ul { flex-wrap: nowrap; }
    .portal-nav a { white-space: nowrap; }
}
"#;
