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
    --quiet: #aaa3c4;
    --pico-font-family: system-ui, sans-serif;
    --pico-font-size: 100%;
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
    width: min(calc(100% - 2rem), 76rem);
    max-width: none;
    padding-inline: 0;
}

.site-header, .site-footer {
    padding-block: .8rem;
    border-block: 1px solid var(--line);
}

.site-header { border-top: 0; background: var(--panel); }
.site-footer { border-bottom: 0; margin-top: auto; color: var(--quiet); }

.site-bar, .session, .actions, .role-switch, .inline-form, .price-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: .55rem;
}

.site-bar { justify-content: space-between; }
.session { font-size: .875rem; }
.session p, .price-line p { margin: 0; }

.brand {
    color: var(--paper);
    font: 750 1.15rem ui-monospace, monospace;
    letter-spacing: .11em;
    text-decoration: none;
}

.brand strong { color: var(--aqua); }

.skip {
    position: absolute;
    clip-path: inset(50%);
}

.skip:focus {
    position: static;
    clip-path: none;
}

.role-switch button, .session button, .site-footer, .eyebrow, .tag, .status-copy {
    font-size: .82rem;
}

.role-switch button[aria-current] {
    color: var(--night);
    border-color: var(--aqua);
    background: var(--aqua);
}

.portal-nav ul {
    padding: .35rem 0;
    margin: 0;
    flex-wrap: wrap;
    gap: .3rem;
}

.portal-nav li { padding: 0; }
.portal-nav a {
    display: block;
    padding: .45rem .7rem;
    margin: 0;
    color: var(--quiet);
    font-size: .9rem;
    white-space: normal;
}

.portal-nav a:hover, .portal-nav a[aria-current] {
    color: var(--aqua);
    background: var(--raised);
}

.page-content { padding-block: clamp(1rem, 3vw, 2rem); }
.page-title { margin-bottom: 1.4rem; }
.page-title > :last-child, .subtle { color: var(--quiet); }
.page-title > :last-child { max-width: 64ch; }
.eyebrow {
    color: var(--quiet);
    font-family: ui-monospace, monospace;
    letter-spacing: .06em;
}

.staff-layout {
    display: grid;
    grid-template-columns: 12rem minmax(0, 1fr);
    gap: 1.2rem;
}

.staff-nav { padding-top: 1.6rem; }
.staff-nav .portal-nav ul { display: block; }
.staff-nav .portal-nav a { margin-bottom: .3rem; }
.staff-layout .page-content { min-width: 0; }

.panel, article, .game-card, .table-scroll {
    border: 1px solid var(--line);
    border-radius: var(--pico-border-radius);
    background: var(--panel);
    box-shadow: none;
}

.panel { padding: clamp(.85rem, 2vw, 1.25rem); }
.panel > :last-child, article > :last-child { margin-bottom: 0; }

.hero {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
    align-items: center;
    gap: clamp(.8rem, 3vw, 1.55rem);
}

.hero .cover { border-radius: .35rem; }
.hero p, .hero .actions { margin-top: .5rem; }
.hero .actions { margin-bottom: .5rem; }

.cover {
    display: block;
    width: 100%;
    aspect-ratio: 460 / 215;
    object-fit: cover;
    background: var(--raised);
}

.cover-text {
    display: grid;
    align-items: end;
    padding: .8rem;
    color: var(--aqua);
    font-weight: 700;
    background: linear-gradient(145deg, var(--raised), var(--line));
}

.tag {
    display: inline-block;
    padding: .17rem .52rem;
    border-radius: 100vmax;
    background: var(--raised);
    border: 1px solid var(--line);
    color: var(--quiet);
}

.tag.accent { color: var(--aqua); border-color: var(--aqua); }
.countdown { width: 11rem; height: 1.8rem; border: 0; vertical-align: middle; }
.countdown-body {
    color: var(--aqua);
    background: var(--panel);
    font: 700 .9rem ui-monospace, monospace;
    min-height: 100vh;
    align-items: start;
    justify-content: center;
}

.catalog, .portal-grid, .metric-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 15rem), 1fr));
    gap: .85rem;
}

.catalog { grid-template-columns: repeat(4, minmax(0, 1fr)); }
.portal-grid > *, .metric-grid > * { min-width: 0; margin: 0; }
.game-card { display: block; overflow: hidden; color: var(--paper); text-decoration: none; }
.game-card:hover { color: var(--paper); border-color: var(--aqua); }
.card-info { padding: .8rem; }
.card-info span { display: block; }
.card-info .game-title { margin-bottom: .28rem; font-weight: 700; }
.card-info .subtle { font-size: .85rem; }
.card-info .game-price { margin-top: .48rem; color: var(--aqua); }

.filters {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr) auto auto;
    align-items: end;
    gap: .65rem;
}

.filters > *, .filters :is(input, select), .form-grid :is(p, input, select) { margin: 0; }
.filters .check-filter { align-self: center; }
.filters + .status-copy { margin-top: .65rem; margin-bottom: .65rem; }

.form-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: .6rem .8rem;
    margin-bottom: .75rem;
}

.split {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: .85rem;
    align-items: start;
}

.summary { justify-content: space-between; }
.summary .page-title { margin-bottom: 0; }
.metric strong { display: block; font: 700 1.3rem ui-monospace, monospace; color: var(--aqua); }
.metric span { color: var(--quiet); font-size: .85rem; }
.notice {
    border: 1px solid var(--aqua);
    border-radius: var(--pico-border-radius);
    background: var(--panel);
    color: var(--aqua);
    padding: .65rem .8rem;
}
.notice.warning { border-color: #ffcb86; color: #ffcb86; }
.table-scroll { overflow-x: auto; margin-bottom: 1rem; }
.table-scroll table { min-width: 28rem; }
.table-scroll tr:last-child :is(td, th) { border-bottom: 0; }
.table-scroll td, .table-scroll th { background: transparent; }
.auth-panel { max-width: 32rem; margin-inline: auto; padding: clamp(1rem, 3vw, 1.7rem); }
.inventory { padding-left: 0; list-style: none; }
.inventory li { list-style: none; }
.inventory input { font-family: ui-monospace, monospace; }
#compatibility { margin-top: 1rem; }
#kompatibilitas .notice { margin-top: .8rem; }
#sync-status { margin-top: .8rem; }

@media (max-width: 850px) {
    .staff-layout, .split { grid-template-columns: minmax(0, 1fr); gap: 0; }
    .staff-nav { padding-top: .4rem; }
    .staff-nav .portal-nav ul { display: flex; }
    .staff-nav .portal-nav a { margin-bottom: 0; }
    .filters { grid-template-columns: 1fr 1fr; }
    .catalog { grid-template-columns: repeat(3, minmax(0, 1fr)); }
}

@media (max-width: 600px) {
    .hero, .filters { grid-template-columns: minmax(0, 1fr); }
    .catalog { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .site-header { padding-block: .65rem; }
    .countdown { max-width: 100%; }
}
"#;
