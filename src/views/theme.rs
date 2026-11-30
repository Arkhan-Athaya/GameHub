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
    --aqua: #2ce6ea;
    --paper: #f5f2ff;
    --quiet: #8c85a6;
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

@font-face { font-family: "JetBrains Mono"; src: url("/static/fonts/jetbrains-mono-400.woff2") format("woff2"); font-weight: 400; font-display: block; }
@font-face { font-family: "JetBrains Mono"; src: url("/static/fonts/jetbrains-mono-700.woff2") format("woff2"); font-weight: 700; font-display: block; }
@font-face { font-family: Silkscreen; src: url("/static/fonts/silkscreen-400.woff2") format("woff2"); font-display: block; }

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
.promo-preview { margin-bottom: 14px; border: 1px solid var(--line); border-radius: 6px; }
.promo-preview[hidden] { display: none; }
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

/* Desktop mockup geometry. The layouts reflow at smaller viewport widths. */
.portal-nav ul { gap: 12px; padding-block: 0; }
.portal-nav a { display: flex; align-items: center; gap: 10px; min-height: 34px; }
.portal-nav a[aria-current]:not(:hover) { background: transparent; color: var(--paper); }
.nav-icon { display: inline-block; flex: none; vertical-align: middle; }
.session .tag { display: inline-flex; align-items: center; gap: 10px; }
.session .nav-icon { width: 13px; height: 13px; }
.brand-role { margin-left: 8px; font-family: var(--pico-font-family); font-size: 10px; color: var(--quiet); }
.site-header[data-portal="member"] .nav-search { max-width: 448px; }
.nav-search { max-width: 576px; }
.nav-search input[type="search"] { background-image: none; }
.staff-brand { display: grid; grid-template-columns: 1fr auto; align-items: center; }
.staff-brand > .staff-label { grid-row: 2; grid-column: 1; padding-left: 31px; font-size: 12px; }
.staff-brand > .staff-badge { grid-row: 1 / span 2; grid-column: 2; padding: 3px 6px; }
.staff-nav .portal-nav a[aria-current]:not(:hover) { background: var(--aqua); color: var(--night); }
.staff-nav .portal-nav a[aria-current] .nav-icon { filter: brightness(0); }
.staff-nav .portal-nav a { font-size: 12px; }
.staff-foot > p { font-size: 12px; line-height: 1.8; }
.staff-layout .page-title { margin-bottom: 32px; }
.staff-layout .page-title h1 { font-size: clamp(1.45rem, 2.5vw, 30px); margin-top: 4px; }
.catalog-header { position: relative; }
.catalog-header .page-title { margin: 0; }
.catalog-header .page-title h1 { font-size: clamp(1.45rem, 2.5vw, 30px); line-height: 44px; }
.catalog-header .page-title > p:last-child { font-size: 16px; line-height: 24px; margin-bottom: 0; }
.guest-mode { position: absolute; right: 0; top: 0; width: 164px; text-align: center; border-radius: 999px; color: var(--quiet); }
.guest-hero { margin-block: 32px; }
.guest-hero h2 { font-size: 18px; margin-block: 19px 24px; }
.guest-hero > div > p { font-size: 12px; }
.guest-hero .tag { border-radius: 999px; min-width: 103px; text-align: center; }
.guest-hero .price-line { gap: clamp(20px, 4vw, 68px); margin-block: 25px 30px; }
.guest-hero .price-line del, .guest-hero .price-line .subtle { font-size: 12px; }
.guest-hero .actions > a:first-child { min-width: 195px; }
.guest-hero .actions > a.outline { min-width: 129px; background: var(--panel); color: var(--paper); }
.filter-strip { min-height: 43px; margin-bottom: 32px; }
.filter-link { font-size: 12px; min-height: 31px; padding: 5px 14px; color: var(--quiet); background: var(--panel); }
.filter-link.is-active { background: var(--aqua); border-color: var(--aqua); color: var(--night); }
.filter-strip form > button { border-color: transparent; color: var(--quiet); font-size: 12px; }
.filter-strip form > select { font-size: 12px; background-color: var(--panel); }
.catalog .card-info { padding: 16px; min-height: 116px; }
.catalog .card-info .tag { min-width: 64px; text-align: center; }
.catalog .game-title { font-size: 15px; white-space: normal; }
.catalog .subtle { font-size: 12px; }
.guest-cta { min-height: 98px; }
.guest-cta h3 { font-size: 16px; }
.guest-cta p { padding-top: 6px; }
.member-dashboard article { padding: 16px; min-height: 178px; }
.member-dashboard h3 { margin-block: 8px 4px; font-size: 16px; }
.member-dashboard article > p { font-size: 12px; }
.member-dashboard article > .section-head { display: flex; padding: 16px 24px; min-height: 65px; background: var(--night); border-top: 1px solid var(--line); }
.member-recommendations .catalog .cover { aspect-ratio: 294 / 128; }
.member-summary { min-height: 130px; margin-bottom: 32px; }
.member-summary h1 { font-size: clamp(1.45rem, 2.5vw, 30px); }
.dashboard-section + .dashboard-section { margin-top: 32px; }

.detail-header .section-head > p { margin: 0; }
.detail-grid { display: grid; grid-template-columns: minmax(0, 705fr) minmax(0, 495fr); gap: 32px; align-items: start; }
.detail-grid article { margin: 0; }
.detail-info h1 { margin-block: 12px 8px; font-size: 24px; }
.detail-info p, .detail-info dd, .detail-info dt { font-size: 12px; }
.detail-info dl { display: grid; grid-template-columns: minmax(100px, auto) 1fr; gap: 6px; border-block: 1px solid var(--line); padding-block: 12px; }
.detail-info dd { margin: 0; text-align: right; }
.detail-info .price-line { margin-bottom: 18px; }
.detail-info .price-line strong { font-size: 20px; }
.detail-info :is(a[role="button"], button) { display: block; width: 100%; margin-bottom: 6px; }
.gallery-open { display: block; width: 100%; padding: 0; overflow: hidden; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; }
.detail-gallery figure { margin: 0; width: 100%; aspect-ratio: 705 / 320; background: var(--raised); }
.detail-gallery figure:not([hidden]) { display: grid; place-items: center; }
.detail-gallery .cover { width: 100%; height: 100%; aspect-ratio: auto; object-fit: contain; }
.detail-gallery figure > span { color: var(--quiet); font-size: 13px; }
.gallery-controls { margin-top: 12px; font-size: 12px; }
.gallery-dialog { width: min(720px, calc(100vw - 32px)); max-height: calc(100vh - 32px); margin: auto; padding: 26px; background: var(--night); border: 1px solid var(--line); border-radius: 8px; }
.gallery-dialog::backdrop { background: #0d0a1ab8; }
.gallery-dialog h2 { font: 700 21px var(--pico-font-family); }
.gallery-media { margin-top: 16px; overflow: hidden; border-radius: 6px; }
.gallery-media figure { aspect-ratio: 664 / 292; }

.gm-overview article { padding: 16px; }
.gm-overview h2, .moderation-title h2 { font-size: 17px; }
.gm-overview h3 { font-size: 15px; }
.gm-overview p, .moderation-title p { font-size: 11px; }
.giveaway-tile { padding: 14px 16px; margin-bottom: 10px; border: 1px solid var(--line); border-radius: 6px; }
.giveaway-tile h3 { margin-bottom: 0; }
.analytics-heading { position: relative; }
.analytics-period { position: absolute; right: 0; top: 20px; min-width: 158px; }
.analytics-heading:has(.analytics-period) h1 { padding-right: 170px; }
.dashboard-section h2 { font-size: 16px; }
.auth-shell { display: grid; place-items: center; min-height: 100vh; padding: 32px 16px; }
.auth-layout { width: min(448px, 100%); }
.auth-panel { width: 100%; max-width: 448px; margin: 0 auto; padding: clamp(20px, 4vw, 32px); }
.auth-masthead { margin-bottom: 24px; }
.auth-back { font-size: 12px; text-decoration: none; color: var(--quiet); }
.auth-tabs { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; padding: 4px; margin-bottom: 24px; border: 1px solid var(--line); border-radius: 6px; }
.auth-tabs a { padding: 5px 8px; text-align: center; text-decoration: none; color: var(--quiet); border: 1px solid transparent; border-radius: 6px; font-size: 12px; }
.auth-tabs a[aria-current] { border-color: var(--line); color: var(--paper); }
.auth-panel .page-title .eyebrow:empty { display: none; }
.auth-panel h1 { font-size: clamp(19px, 3vw, 24px); }
.auth-panel :is(p, label, .auth-alt, .section-head a) { font-size: 12px; }
.auth-panel :is(input, button) { height: 38px; }
.auth-panel input { background: var(--panel); border-color: var(--line); }
.auth-panel button[type="submit"] { width: 100%; }
.auth-alt:not(:empty) { margin-top: 24px; padding-top: 16px; border-top: 1px solid var(--line); background: transparent; color: var(--quiet); }
.auth-alt a { margin-left: 10px; }
.demo-link { font-size: 12px; }

@media (max-width: 1020px) {
    .nav-inner > span { display: none; }
    .staff-layout { grid-template-columns: 200px minmax(0, 1fr); }
}
@media (max-width: 800px) {
    .staff-layout, .split, .dashboard-row, .detail-grid { grid-template-columns: minmax(0, 1fr); gap: 0; }
    .staff-layout .page-content { padding: 24px; }
    .detail-grid { gap: 18px; }
    .analytics-period { position: static; }
    .analytics-heading:has(.analytics-period) h1 { padding-right: 0; }
    .detail-header > .section-head { flex-wrap: wrap; }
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
    .catalog .card-info { padding: 10px; }
    .guest-mode { position: static; display: block; margin-top: 8px; }
    .guest-hero .price-line { margin-block: 14px; }
    .catalog-header .page-title h1 { line-height: 1.25; }
    .nav-inner { display: grid; overflow-x: auto; }
    .portal-nav ul { flex-wrap: nowrap; }
    .portal-nav a { white-space: nowrap; }
}

.chat-heading { border-bottom: 1px solid var(--line); }
.chat-heading h1 { font-size: clamp(20px,3vw,30px); }
.chat-heading nav { border: 1px solid var(--line); border-radius: 6px; padding: 5px 10px; background: var(--panel); font-size: 12px; }
.chat-grid { display:grid; grid-template-columns: minmax(210px, 290px) minmax(0,1fr); gap:24px; }
.chat-sidebar { padding:16px; background:var(--night); font-size:12px; }
.chat-sidebar .filter-link { display:block; min-height:0; margin-bottom:4px; padding:3px 8px; }
.chat-sidebar .section-head { margin:0; }
.chat-room { padding:0; overflow:hidden; }
.chat-room header, .chat-compose { padding:14px 16px; border-bottom:1px solid var(--line); }
.chat-room small { color:var(--quiet); }
.chat-feed { min-height:240px; max-height:440px; overflow:auto; padding:12px 24px 24px; }
.chat-message { padding:9px 0; border-bottom:1px solid var(--line); }
.chat-message p { margin:0; color:var(--paper); white-space:pre-wrap; }
.chat-message button { padding:2px 5px; font-size:11px; }
.chat-compose { display:flex; gap:8px; align-items:center; border-top:1px solid var(--line); }
.chat-compose input { margin:0; min-width:0; }
.chat-compose button { flex:none; }
@media(max-width:750px) { .chat-grid { grid-template-columns:1fr; } .chat-heading { flex-wrap:wrap; } }
/* Shared UI stability: preserve mockup geometry while preventing layout shifts. */
[data-theme="dark"] {
    --pico-font-family-monospace: "JetBrains Mono", ui-monospace, monospace;
    --pico-transition: 0.12s ease-out;
}
html { scrollbar-gutter: stable; }
@supports not (scrollbar-gutter: stable) {
    html { overflow-y: scroll; }
}
body { background: var(--night); }
:where(button, input, select, textarea, code, pre, kbd, samp) {
    font-family: var(--pico-font-family);
}
:where(.metric strong, .game-price, .price-line, .session .tag, .countdown, td) {
    font-variant-numeric: tabular-nums;
}
.countdown { display: inline-block; min-inline-size: 17ch; }
.site-bar > .brand, .site-bar > .session { flex-shrink: 0; }
.nav-search, .nav-search input[type="search"] { min-width: 0; }
.site-header .portal-nav a[aria-current="page"] {
    box-shadow: inset 0 -2px var(--aqua);
}
.site-header .portal-nav a { white-space: nowrap; }
.nav-icon { flex: 0 0 auto; }
.section-head > *, .actions > *, .form-grid > *, .split > *, .dashboard-row > * {
    min-width: 0;
}
.table-wrap, .table-scroll { max-width: 100%; }
.table-wrap, .table-scroll, .chat-feed { scrollbar-gutter: stable; }
.catalog .game-card { display: flex; flex-direction: column; }
.catalog .card-info { display: flex; flex: 1; flex-direction: column; }
.catalog .card-info .section-head { margin-top: auto; padding-top: 14px; flex-wrap: wrap; }
.catalog .game-title { overflow-wrap: anywhere; }
.chat-feed {
    height: clamp(240px, 45vh, 440px);
}
.chat-compose { flex-wrap: nowrap; }
.chat-compose input { flex: 1; }
@media (min-width: 801px) {
    .nav-search { flex: 1 1 448px; }
    .staff-nav {
        position: sticky;
        top: 0;
        align-self: start;
        height: 100vh;
        height: 100dvh;
        overflow-y: auto;
        scrollbar-gutter: stable;
    }
}
@media (max-width: 800px) {
    .site-bar > .session { flex-shrink: 1; flex-wrap: wrap; white-space: normal; }
    .nav-search { max-width: none; }
    .site-header[data-portal="member"] .nav-search { max-width: none; }
    .staff-layout .page-content { min-width: 0; }
}
@media (prefers-reduced-motion: reduce) {
    [data-theme="dark"] { --pico-transition: 0s; }
    *, *::before, *::after { scroll-behavior: auto !important; }
}

/* Account personalization; original Figma palette remains the default. */
html[data-mode="light"] { --night:#f4f6fb; --panel:#fff; --raised:#e9edf5; --line:#c9d1e1; --paper:#182139; --quiet:#53617b;
    --aqua:#006b80; --pico-color-scheme:light; color-scheme:light;
    --pico-form-element-border-color:#a4afc4; --pico-form-element-color:var(--paper);
    --pico-h1-color:var(--paper); --pico-h2-color:var(--paper); --pico-h3-color:var(--paper);
    --pico-h4-color:var(--paper); --pico-h5-color:var(--paper); --pico-h6-color:var(--paper);
    --pico-secondary-inverse:var(--paper); }
@media (prefers-color-scheme: light) { html[data-mode="system"] { --night:#f4f6fb; --panel:#fff; --raised:#e9edf5; --line:#c9d1e1; --paper:#182139; --quiet:#53617b;
    --aqua:#006b80; --pico-color-scheme:light; color-scheme:light;
    --pico-form-element-border-color:#a4afc4; --pico-form-element-color:var(--paper);
    --pico-h1-color:var(--paper); --pico-h2-color:var(--paper); --pico-h3-color:var(--paper);
    --pico-h4-color:var(--paper); --pico-h5-color:var(--paper); --pico-h6-color:var(--paper);
    --pico-secondary-inverse:var(--paper); } }
html[data-accent="violet"] { --aqua:#b69bff; }
html[data-accent="green"] { --aqua:#75e6a0; }
html[data-accent="amber"] { --aqua:#ffc56c; }
html[data-accent="rose"] { --aqua:#ffa6c1; }
html[data-accent="blue"] { --aqua:#8dbbff; }
html[data-mode="light"][data-accent="violet"] { --aqua:#6941bf; }
html[data-mode="light"][data-accent="green"] { --aqua:#176c43; }
html[data-mode="light"][data-accent="amber"] { --aqua:#875000; }
html[data-mode="light"][data-accent="rose"] { --aqua:#a32b55; }
html[data-mode="light"][data-accent="blue"] { --aqua:#2459a6; }
@media (prefers-color-scheme: light) {
 html[data-mode="system"][data-accent="violet"] { --aqua:#6941bf; }
 html[data-mode="system"][data-accent="green"] { --aqua:#176c43; }
 html[data-mode="system"][data-accent="amber"] { --aqua:#875000; }
 html[data-mode="system"][data-accent="rose"] { --aqua:#a32b55; }
 html[data-mode="system"][data-accent="blue"] { --aqua:#2459a6; }
}
html[data-mode] {
    --pico-primary-hover:var(--aqua);
    --pico-primary-hover-background:var(--aqua);
    --pico-primary-hover-border:var(--aqua);
    --pico-primary-focus:color-mix(in srgb,var(--aqua) 35%,transparent);
    --pico-primary-underline:var(--aqua);
}
html[data-motion="on"] .game-card { transition: border-color .18s, box-shadow .18s; }
html[data-motion="on"] .game-card .cover { transition: filter .18s; }
html[data-motion="on"] .game-card:hover { box-shadow:0 0 0 1px var(--aqua); }
html[data-motion="on"] .game-card:hover .cover { filter:brightness(1.07); }
html[data-motion="on"] :is(button,a[role="button"]):active { transform:translateY(1px); }
@keyframes gamehub-enter { from { opacity:.82; transform:translateY(3px); } to { opacity:1; transform:none; } }
html[data-motion="on"] .page-title { animation:gamehub-enter .18s ease-out both; }
html[data-motion="off"] { --pico-transition:0s; }
html[data-motion="off"] *, html[data-motion="off"] *::before, html[data-motion="off"] *::after { animation:none !important; transition:none !important; }
@media (prefers-reduced-motion: reduce) {
 html[data-motion] { --pico-transition:0s; }
 html[data-motion] *, html[data-motion] *::before, html[data-motion] *::after { animation:none !important; transition:none !important; }
}

.spec-pass,.spec-fail,.spec-unknown { display:inline-block;font-size:.82rem;font-weight:700; }
.spec-pass { color:#61d993; } .spec-fail { color:#ff9b9b; } .spec-unknown { color:var(--quiet); }
html[data-mode="light"] .spec-pass { color:#176c43; }
html[data-mode="light"] .spec-fail { color:#a52032; }
@media(prefers-color-scheme:light) {
 html[data-mode="system"] .spec-pass { color:#176c43; }
 html[data-mode="system"] .spec-fail { color:#a52032; }
}
.unread-count { display:inline-flex;align-items:center;justify-content:center;min-width:1.6em;padding:0 4px;border-radius:20px;background:var(--aqua);color:var(--night);font-size:.74rem;font-weight:700; }
.unread-count[hidden] { display:none; }
.notification-item.is-unread { border-left:3px solid var(--aqua); }
.notification-toast { position:fixed;bottom:20px;right:20px;z-index:100;max-width:calc(100vw - 40px);padding:12px 18px;border:1px solid var(--aqua);border-radius:8px;background:var(--panel);box-shadow:0 4px 24px #0004; }

/* Storefront: independent, bounded catalog grid; no layout shifts from currency length. */
.storefront { display:grid;gap:24px;min-width:0; }
.store-heading {display:flex;justify-content:space-between;align-items:end;gap:16px;flex-wrap:wrap;}
.store-heading h1 {margin:4px 0 8px;font-size:clamp(1.55rem,3vw,2.1rem);}
.store-heading p,.store-list-heading h2 {margin:0;}
.store-hero {display:grid;grid-template-columns:minmax(0,1.3fr) minmax(0,1fr);gap:24px;padding:16px;border:1px solid var(--line);border-radius:10px;background:var(--panel);align-items:center;min-width:0;}
.store-hero>div:last-child {min-width:0;padding:8px 8px 8px 0;}
.store-hero h2 {font-size:clamp(1.2rem,2.5vw,1.8rem);overflow-wrap:anywhere;}
.store-hero-action {display:flex;flex-wrap:wrap;align-items:center;gap:12px;}
.store-art {position:relative;isolation:isolate;display:grid;place-items:center;aspect-ratio:460/215;background:linear-gradient(135deg,var(--raised),var(--night));overflow:hidden;min-width:0;}
.store-art span {text-align:center;padding:14px;color:var(--quiet);font-size:.85rem;overflow-wrap:anywhere;}
.store-art img {position:absolute;inset:0;width:100%;height:100%;object-fit:cover;display:block;}
.store-hero .store-art {border-radius:7px;}
.store-tabs {display:flex;gap:5px;flex-wrap:wrap;padding:4px;border-bottom:1px solid var(--line);}
.store-tabs a {padding:9px 15px;text-decoration:none;border-radius:5px;white-space:nowrap;}
.store-tabs a[aria-current] {color:var(--aqua);background:var(--raised);box-shadow:inset 0 -2px var(--aqua);}
.store-filters {display:grid;grid-template-columns:minmax(0,2fr) minmax(0,1fr) auto auto;gap:12px;align-items:end;margin:0;}
.store-filters label,.store-filters input,.store-filters select,.store-filters button {margin-bottom:0;min-width:0;}
.store-filters .store-free {white-space:nowrap;align-self:center;}
.store-list-heading,.store-pages {display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;}
.store-list-heading small {color:var(--quiet);}
.store-grid {display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px;align-items:stretch;}
.store-card {display:flex;flex-direction:column;padding:0;margin:0;min-width:0;background:var(--panel);border:1px solid var(--line);border-radius:9px;overflow:hidden;box-shadow:none;}
.store-art-link {display:block;color:inherit;text-decoration:none;}
.store-card-body {display:flex;flex-direction:column;flex:1;padding:14px;gap:8px;min-width:0;}
.store-card-meta {display:flex;justify-content:space-between;gap:6px;align-items:center;color:var(--quiet);font-size:.78rem;}
.store-discount {display:inline-flex;align-items:center;background:var(--aqua);color:var(--night);font-weight:700;padding:3px 8px;border-radius:4px;white-space:nowrap;}
.store-card h3 {font-family:var(--pico-font-family);font-size:1rem;line-height:1.35;margin:0;min-height:2.7em;overflow-wrap:anywhere;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;}
.store-end {font-size:.75rem;color:var(--quiet);overflow-wrap:anywhere;}
.store-end .countdown {min-inline-size:0;}
.store-card-bottom {display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:end;gap:10px;margin-top:auto;border-top:1px solid var(--line);padding-top:10px;}
.store-price {display:grid;gap:3px;min-width:0;font-variant-numeric:tabular-nums;}
.store-price strong {font-family:var(--pico-font-family);font-size:clamp(.9rem,1.5vw,1.15rem);color:var(--aqua);line-height:1.3;overflow-wrap:anywhere;}
.store-price del,.store-price small {font-size:.72rem;color:var(--quiet);overflow-wrap:anywhere;line-height:1.35;}
.store-buy {white-space:nowrap;font-size:.76rem;border:1px solid var(--line);border-radius:5px;padding:7px;text-decoration:none;}
.store-buy:hover,.store-card:focus-within {border-color:var(--aqua);}
.store-pages {justify-content:center;}
.store-info {font-size:.85rem;}
.store-status {display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;margin:12px 0;}
.store-status>div {padding:12px;border:1px solid var(--line);border-radius:6px;display:grid;gap:4px;min-width:0;}
.store-status small {overflow-wrap:anywhere;color:var(--quiet);}
html[data-motion="on"] .store-card {transition:border-color .15s;}
html[data-motion="on"] .store-card:hover {border-color:var(--aqua);}
@media(max-width:900px){.store-grid{grid-template-columns:repeat(2,minmax(0,1fr));}.store-filters{grid-template-columns:minmax(0,1fr) minmax(0,1fr);}}
@media(max-width:600px){.store-grid,.store-hero,.store-status{grid-template-columns:minmax(0,1fr);}.store-hero>div:last-child{padding:0;}.store-filters{grid-template-columns:minmax(0,1fr);}.store-card-bottom{grid-template-columns:minmax(0,1fr) auto;}.store-price strong{font-size:1.1rem;}}

/* Full Edition staff workspace only. Standard uses the original Figma shell. */
.full-staff {grid-template-columns:248px minmax(0,1fr);min-height:100vh;font-family:system-ui,-apple-system,"Segoe UI",sans-serif;font-size:14px;--ops-accent:var(--aqua);}
.full-staff :is(h1,h2,h3,h4,button,input,select,textarea,.metric strong) {font-family:inherit;letter-spacing:normal;}
.full-staff :is(h1,h2,h3) {font-weight:650;}
.full-staff h1 {font-size:clamp(22px,2.3vw,31px);line-height:1.2;}
.full-staff h2 {font-size:18px;}
.full-staff h3 {font-size:15px;}
.full-staff .ops-sidebar {background:var(--panel);padding:18px 14px;gap:24px;}
.ops-brand {display:grid;gap:8px;padding:4px 8px 18px;border-bottom:1px solid var(--line);}
.ops-brand>span {font-size:10px;color:var(--quiet);letter-spacing:.045em;}
.ops-brand .brand {font-family:Silkscreen,monospace;font-size:17px;}
.ops-nav-group {margin-bottom:18px;}
.ops-nav-group>span {display:block;padding:0 10px 6px;font-size:10px;font-weight:700;letter-spacing:.075em;color:var(--quiet);}
.full-staff .ops-sidebar .portal-nav a {min-height:38px;font-size:13px;padding:8px 10px;border-radius:6px;gap:10px;white-space:normal;}
.full-staff .ops-sidebar .portal-nav a[aria-current]:not(:hover) {background:var(--raised);color:var(--paper);box-shadow:inset 3px 0 var(--ops-accent);}
.full-staff .ops-sidebar .portal-nav a[aria-current] .nav-icon {filter:none;}
.ops-foot {display:grid;gap:10px;font-size:12px;}
.ops-foot>a {padding-inline:8px;text-decoration:none;}
.ops-account {display:flex;align-items:center;gap:10px;padding:12px 4px;border-top:1px solid var(--line);min-width:0;}
.ops-avatar {display:grid;place-items:center;width:32px;height:32px;border-radius:7px;background:var(--raised);color:var(--ops-accent);font-weight:700;flex:none;}
.ops-account div {display:grid;gap:2px;min-width:0;}
.ops-account strong {overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}
.ops-account small {color:var(--quiet);font-size:11px;}
.ops-workspace {min-width:0;}
.ops-topbar {display:flex;align-items:center;justify-content:space-between;gap:12px;min-height:58px;padding:12px 28px;border-bottom:1px solid var(--line);background:var(--panel);}
.ops-topbar>div {display:flex;align-items:center;gap:10px;min-width:0;flex-wrap:wrap;font-size:12px;}
.ops-topbar span {color:var(--quiet);}
.ops-topbar strong {font-size:12px;font-weight:600;}
.ops-role {font-size:10px;letter-spacing:.06em;border:1px solid var(--line);padding:4px 9px;border-radius:5px;white-space:nowrap;}
.full-staff .page-content {padding:28px;max-width:1560px;margin-inline:auto;min-width:0;}
.full-staff .page-content>*,.ops-dashboard> * {min-width:0;}
.full-staff .page-title h1 {font-size:clamp(22px,2.3vw,31px);line-height:1.2;}
.full-staff .page-title>p {font-size:13px;}
.full-staff .panel,.full-staff article,.full-staff .table-scroll {border-radius:8px;}
.full-staff :is(td,th) {padding:11px 12px;font-size:13px;}
.full-staff th {font-weight:600;}
.ops-dashboard {display:grid;gap:20px;}
.ops-heading {display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap;}
.ops-heading h1 {margin:5px 0 8px;}
.ops-heading p,.ops-panel-head p {margin:0;font-size:13px;}
.ops-metrics {display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px;}
.ops-metric {display:grid;gap:9px;min-width:0;background:var(--panel);border:1px solid var(--line);border-radius:8px;padding:16px;text-decoration:none;}
.ops-metric:hover {border-color:var(--ops-accent);}
.ops-metric-label {display:flex;align-items:center;gap:8px;color:var(--quiet);font-size:13px;}
.ops-metric>strong {font-size:clamp(22px,3vw,32px);line-height:1.1;color:var(--paper);font-variant-numeric:tabular-nums;}
.ops-metric small,.ops-source small {color:var(--quiet);font-size:12px;}
.ops-columns {display:grid;grid-template-columns:minmax(0,1.45fr) minmax(0,1fr);gap:16px;align-items:stretch;}
.ops-panel {min-width:0;padding:18px;border:1px solid var(--line);background:var(--panel);border-radius:8px;}
.ops-panel-head {display:flex;justify-content:space-between;align-items:flex-start;gap:12px;margin-bottom:16px;}
.ops-panel-head h2 {margin:0 0 5px;}
.ops-panel-head>a {font-size:12px;white-space:nowrap;color:var(--ops-accent);}
.ops-total {font-size:28px;font-variant-numeric:tabular-nums;}
.ops-chart {display:block;width:100%;height:auto;color:var(--quiet);font-size:11px;}
.ops-chart text {fill:currentColor;}
.ops-bar {fill:var(--ops-accent);}
.ops-gridlines {stroke:var(--line);stroke-width:1;fill:none;}
.ops-source {display:flex;align-items:center;justify-content:space-between;gap:10px;padding:12px 0;border-bottom:1px solid var(--line);min-width:0;}
.ops-source:last-child {border-bottom:0;}
.ops-source>div {display:grid;gap:4px;min-width:0;}
.ops-state {display:inline-block;font-size:10px;font-weight:600;line-height:1.4;padding:4px 7px;border:1px solid var(--line);border-radius:4px;overflow-wrap:anywhere;}
.ops-state.good {color:#70dfa1;}
.ops-state.warn {color:#ffbf75;}
.ops-state.idle {color:var(--quiet);}
html[data-mode="light"] .ops-state.good {color:#176c43;}
html[data-mode="light"] .ops-state.warn {color:#875000;}
@media(prefers-color-scheme:light){html[data-mode="system"] .ops-state.good{color:#176c43;}html[data-mode="system"] .ops-state.warn{color:#875000;}}
.ops-shortcuts {display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,210px),1fr));gap:12px;}
.ops-block {display:grid;gap:10px;border:1px solid var(--line);background:var(--panel);border-radius:8px;padding:16px;}
.ops-block h3 {margin:0 0 6px;}
.ops-block p {margin:0;font-size:13px;}
.ops-block a {justify-self:start;}
@media(max-width:1120px){.full-staff{grid-template-columns:208px minmax(0,1fr)}.ops-columns{grid-template-columns:minmax(0,1fr)}.full-staff .page-content{padding:20px;}}
@media(max-width:800px){.full-staff{grid-template-columns:minmax(0,1fr)}.full-staff .ops-sidebar{position:static;height:auto;gap:12px;}.ops-nav-group{margin-bottom:8px;}.ops-nav-group ul{flex-wrap:wrap;}.ops-metrics{grid-template-columns:repeat(2,minmax(0,1fr));}.ops-topbar{padding:12px 18px;}.ops-foot{grid-template-columns:repeat(2,minmax(0,1fr));}}
@media(max-width:480px){.ops-metrics{grid-template-columns:minmax(0,1fr);}.full-staff .page-content{padding:14px;}.ops-panel-head{flex-wrap:wrap;}}

"#;
