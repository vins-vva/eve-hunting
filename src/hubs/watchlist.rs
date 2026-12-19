//! The watchlist: exits worth keeping an eye on, each with the skyhooks and hunting systems
//! added under it (right-click › Add to watchlist) and the points of interest within its range.
//!
//! It shows in a window of its own, tall and thin, opened from the nav. The main window keeps
//! the list (saved while each wormhole is up) and sends that window what to draw; the window
//! sends back what is removed from it.

use std::rc::Rc;

use rune::{AppHandle, AppSpec, PointerPress};

use super::*;
use crate::settings::{WatchExit, WatchSkyhook, WatchSpot};

/// A window with an arrow leaving it: the list opens in a window of its own.
static WINDOW_ICON: Icon = Icon {
    name: "page-watchlist",
    view: 16.0,
    body: r#"<path d="M9.5 2.75H13.25V6.5" stroke="currentColor" stroke-width="1.3" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M13 3L8 8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><path d="M11.5 9.5V12.25A1 1 0 0 1 10.5 13.25H3.75A1 1 0 0 1 2.75 12.25V5.5A1 1 0 0 1 3.75 4.5H6.5" stroke="currentColor" stroke-width="1.3" fill="none" stroke-linecap="round"/>"#,
};

/// An eye, for the window's own title.
static EYE_ICON: Icon = Icon {
    name: "watchlist-eye",
    view: 16.0,
    body: r#"<path d="M1.75 8C3.2 5.2 5.4 3.75 8 3.75S12.8 5.2 14.25 8C12.8 10.8 10.6 12.25 8 12.25S3.2 10.8 1.75 8Z" stroke="currentColor" stroke-width="1.3" fill="none" stroke-linejoin="round"/><circle cx="8" cy="8" r="2" fill="currentColor"/>"#,
};

/// An exit's section folded, and unfolded.
static CHEVRON_RIGHT: Icon = Icon {
    name: "watchlist-folded",
    view: 16.0,
    body: r#"<path d="M6 3.5L10.5 8L6 12.5" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static CHEVRON_DOWN: Icon = Icon {
    name: "watchlist-unfolded",
    view: 16.0,
    body: r#"<path d="M3.5 6L8 10.5L12.5 6" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

// ---------------------------------------------------------------------------------------------
// Right-click menus in the main window's tables

/// What a right-click on a row does.
pub type MenuFn = Rc<dyn Fn(&mut State, PointerPress, &mut Tx)>;

/// A table cell that opens its row's menu when right-clicked anywhere in it, padding included.
pub enum MenuCell {
    Text { text: String, color: Option<Color>, mono: bool, muted: bool },
    El(El),
}

impl MenuCell {
    pub fn text(t: impl Into<String>) -> MenuCell {
        MenuCell::Text { text: t.into(), color: None, mono: false, muted: false }
    }

    pub fn el(e: El) -> MenuCell {
        MenuCell::El(e)
    }

    pub fn mono(mut self) -> Self {
        if let MenuCell::Text { mono, .. } = &mut self {
            *mono = true;
        }
        self
    }

    pub fn muted(mut self) -> Self {
        if let MenuCell::Text { muted, .. } = &mut self {
            *muted = true;
        }
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        if let MenuCell::Text { color, .. } = &mut self {
            *color = Some(c);
        }
        self
    }

    /// The cell as the table draws its own (`end`: the column is aligned to its end), with `f`
    /// on a right-click.
    pub fn menu(self, k: &Kit, end: bool, f: &MenuFn) -> Cell {
        let style = rune_kit::TableStyle::from_kit(k);
        let content = match self {
            MenuCell::Text { text: t, color, mono, muted } => text(t.clone())
                .font(if mono { style.mono } else { style.font })
                .color(color.unwrap_or(if muted { style.muted } else { style.text }))
                .truncate()
                .shrink()
                .min_w(0.0)
                .help_when_truncated(t),
            MenuCell::El(e) => e,
        };
        let pad = style.cell_pad;
        let (a, b) = (f.clone(), f.clone());
        // The band covers the cell's padding too, so a right-click between columns still counts.
        let mut band = row().grow(1.0).h_full().min_w(0.0).center_y().child(
            el().key("menu-hit")
                .pin(Some(-pad), Some(0.0), Some(-pad), Some(0.0))
                .a11y_hidden()
                .on_secondary_press(move |s: &mut State, p: PointerPress, tx: &mut Tx| a(s, p, tx)),
        );
        if end {
            band = band.child(el().grow(1.0));
        }
        Cell::el(band.child(content).on_secondary_press(move |s: &mut State, p: PointerPress, tx: &mut Tx| b(s, p, tx)))
    }
}

/// "Add to watchlist", or "Remove from watchlist" when it's already there.
fn popup(tx: &mut Tx, p: PointerPress, on: bool, add: impl FnOnce(&mut State) + 'static, remove: impl FnOnce(&mut State) + 'static) {
    let item = if on {
        rune::PopupItem::new("remove", "Remove from watchlist")
    } else {
        rune::PopupItem::new("add", "Add to watchlist")
    };
    tx.popup_menu(rune::PopupMenu::new().item(item), p, move |s: &mut State, picked, _| match picked {
        Some("add") => add(s),
        Some("remove") => remove(s),
        _ => {}
    });
}

/// An exit's menu (the connections table).
pub fn exit_menu(sig: &str) -> MenuFn {
    let sig = sig.to_string();
    Rc::new(move |s: &mut State, p, tx| {
        let on = s.watch.iter().any(|w| w.sig == sig);
        let mine = s.manual.iter().any(|m| m.id == sig);
        let item = if on {
            rune::PopupItem::new("remove", "Remove from watchlist")
        } else {
            rune::PopupItem::new("add", "Add to watchlist")
        };
        let mut menu = rune::PopupMenu::new().item(item);
        if mine {
            menu = menu
                .separator()
                .item(rune::PopupItem::new("edit", "Edit my connection…"))
                .item(rune::PopupItem::new("forget", "Remove my connection"));
        }
        let sig = sig.clone();
        tx.popup_menu(menu, p, move |s: &mut State, picked, _| match picked {
            Some("add") => add_exit(s, &sig),
            Some("remove") => remove(s, &format!("x:{sig}")),
            Some("edit") => manual::open_edit(s, &sig),
            Some("forget") => manual::remove(s, &sig),
            _ => {}
        });
    })
}

/// A skyhook's menu, under the exit `sig` (the skyhooks page, a connection's skyhooks).
pub fn skyhook_menu(sig: &str, sky: WatchSkyhook) -> MenuFn {
    let sig = sig.to_string();
    Rc::new(move |s: &mut State, p, tx| {
        let on = find(s, &sig).is_some_and(|w| w.skyhooks.iter().any(|x| x.planet == sky.planet));
        let (a, item, b) = (sig.clone(), sky.clone(), format!("k:{sig}:{}", sky.planet));
        popup(tx, p, on, move |s| add_skyhook(s, &a, item), move |s| remove(s, &b));
    })
}

/// A hunting system's menu, under the exit `sig` (a connection's hunting spots).
pub fn spot_menu(sig: &str, spot: WatchSpot) -> MenuFn {
    let sig = sig.to_string();
    Rc::new(move |s: &mut State, p, tx| {
        let on = find(s, &sig).is_some_and(|w| w.spots.iter().any(|x| x.system == spot.system));
        let (a, item, b) = (sig.clone(), spot.clone(), format!("h:{sig}:{}", spot.system));
        popup(tx, p, on, move |s| add_spot(s, &a, item), move |s| remove(s, &b));
    })
}

// ---------------------------------------------------------------------------------------------
// The list, kept in the main window's state

fn find<'a>(s: &'a State, sig: &str) -> Option<&'a WatchExit> {
    s.watch.iter().find(|w| w.sig == sig)
}

/// The exit's entry, added (at the end) when it isn't listed yet.
fn entry<'a>(s: &'a mut State, sig: &str) -> &'a mut WatchExit {
    let i = match s.watch.iter().position(|w| w.sig == sig) {
        Some(i) => i,
        None => {
            s.watch.push(WatchExit { sig: sig.to_string(), ..WatchExit::default() });
            s.watch.len() - 1
        }
    };
    &mut s.watch[i]
}

/// An exit shows while it was added itself or holds a skyhook or a hunting system.
fn holds_anything(w: &WatchExit) -> bool {
    w.pinned || !w.skyhooks.is_empty() || !w.spots.is_empty()
}

pub fn add_exit(s: &mut State, sig: &str) {
    entry(s, sig).pinned = true;
    sync(s);
}

pub fn add_skyhook(s: &mut State, sig: &str, sky: WatchSkyhook) {
    let w = entry(s, sig);
    if !w.skyhooks.iter().any(|x| x.planet == sky.planet) {
        w.skyhooks.push(sky);
    }
    sync(s);
}

pub fn add_spot(s: &mut State, sig: &str, spot: WatchSpot) {
    let w = entry(s, sig);
    if !w.spots.iter().any(|x| x.system == spot.system) {
        w.spots.push(spot);
    }
    sync(s);
}

/// Removes a row by its key: an exit (and all under it), a skyhook, a hunting system, or a
/// point of interest (hidden under that exit from then on).
pub fn remove(s: &mut State, key: &str) {
    let parts: Vec<&str> = key.splitn(3, ':').collect();
    match parts[..] {
        ["x", sig] => s.watch.retain(|w| w.sig != sig),
        [kind, sig, id] => {
            let (Some(w), Ok(id)) = (s.watch.iter_mut().find(|w| w.sig == sig), id.parse::<u64>()) else { return };
            match kind {
                "k" => w.skyhooks.retain(|x| x.planet != id),
                "h" => w.spots.retain(|x| x.system != id),
                "p" if !w.hidden_pois.contains(&id) => w.hidden_pois.push(id),
                _ => {}
            }
        }
        _ => {}
    }
    s.watch.retain(holds_anything);
    sync(s);
}

/// Drops what is gone: exits whose wormhole collapsed or expired (once EVE-Scout's list has
/// come), and skyhooks whose window has passed (once ESI's list has come).
fn prune(s: &mut State) {
    if s.loaded_once {
        let now = s.now;
        let all = &s.all;
        s.watch.retain(|w| all.iter().any(|x| x.id == w.sig && x.expires_at > now));
    }
    if s.raidable_at.is_some() {
        let now = s.now;
        let raidable = &s.raidable;
        for w in &mut s.watch {
            w.skyhooks.retain(|k| raidable.iter().any(|r| r.planet_id == k.planet && r.end > now));
        }
    }
    s.watch.retain(holds_anything);
}

/// What one row of the window shows, besides its system.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Exit { region: String, sig: String, hub: &'static str, space: Space },
    Skyhook { planet: String, jumps: u32, window: Option<(DateTime<Utc>, DateTime<Utc>)> },
    Spot { jumps: u32, npc: Option<u32> },
    Poi { jumps: u32, comment: String, kind: Option<PoiKind> },
}

/// A row of the window: its key (for removing it), the system a click copies, and the rest.
#[derive(Clone, Debug, PartialEq)]
pub struct WatchRow {
    pub key: String,
    pub system: String,
    pub item: Item,
}

/// What the main window sends the watchlist's.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub rows: Vec<WatchRow>,
    pub theme: ThemeChoice,
}

/// The rows, each exit followed by its skyhooks, its hunting systems and the points of interest
/// within its range. Exits EVE-Scout no longer lists aren't shown.
pub fn rows(s: &State) -> Vec<WatchRow> {
    let mut out = Vec::new();
    for w in &s.watch {
        let Some(sig) = s.all.iter().find(|x| x.id == w.sig) else { continue };
        let region = if sig.in_region_name.is_empty() {
            universe::universe().system(sig.in_system_id).map(|x| x.region.clone()).unwrap_or_default()
        } else {
            sig.in_region_name.clone()
        };
        out.push(WatchRow {
            key: format!("x:{}", w.sig),
            system: sig.in_system_name.clone(),
            item: Item::Exit { region, sig: sig.out_signature.clone(), hub: hub_name(sig.hub()), space: sig.space() },
        });
        for k in &w.skyhooks {
            let window = s.raidable.iter().find(|r| r.planet_id == k.planet && r.end > s.now).map(|r| (r.start, r.end));
            out.push(WatchRow {
                key: format!("k:{}:{}", w.sig, k.planet),
                system: system_name(k.system).unwrap_or("?").to_string(),
                item: Item::Skyhook { planet: k.name.clone(), jumps: k.jumps, window },
            });
        }
        for x in &w.spots {
            let npc = s
                .hunts
                .get(&w.sig)
                .and_then(|h| h.spots.iter().find(|p| p.id == x.system))
                .map(|p| p.act.npc_kills)
                .or(s.stats.as_ref().map(|_| 0));
            out.push(WatchRow {
                key: format!("h:{}:{}", w.sig, x.system),
                system: x.name.clone(),
                item: Item::Spot { jumps: x.jumps, npc },
            });
        }
        for (p, d) in poi::near_exit(s, sig) {
            if w.hidden_pois.contains(&p.id) {
                continue;
            }
            out.push(WatchRow {
                key: format!("p:{}:{}", w.sig, p.id),
                system: p.name().to_string(),
                item: Item::Poi { jumps: d, comment: p.comment.clone(), kind: p.kind },
            });
        }
    }
    out
}

/// Brings the list up to date and sends the watchlist window what changed.
pub fn sync(s: &mut State) {
    prune(s);
    let snap = Snapshot { rows: rows(s), theme: s.theme };
    if s.watch_sent.as_ref() == Some(&snap) {
        return;
    }
    s.watch_sent = Some(snap.clone());
    if let Some(h) = &s.watch_app {
        h.update(move |w: &mut WatchState, _| w.snap = snap);
    }
}

/// The nav's Watchlist row: it opens the window (or brings it to the front).
pub fn nav_row(s: &State, k: &Kit) -> El {
    SidebarRow::new("Watchlist")
        .icon(&WINDOW_ICON)
        .height(32.0)
        .detail(s.watch.len().to_string())
        .on_select(|s: &mut State, _| {
            sync(s);
            if let Some(h) = &s.watch_app {
                h.open();
            }
        })
        .build(k)
        .key("nav-watchlist")
}

// ---------------------------------------------------------------------------------------------
// The watchlist window

/// The watchlist window's own state: what the main window sent, and its selection.
pub struct WatchState {
    pub snap: Snapshot,
    selected: Option<String>,
    /// The exits (row keys) whose section is folded.
    collapsed: HashSet<String>,
    flash: Option<String>,
    now: DateTime<Utc>,
    last_tick: f64,
    main: Option<AppHandle<State>>,
}

impl WatchState {
    pub fn new(main: Option<AppHandle<State>>) -> WatchState {
        WatchState { snap: Snapshot::default(), selected: None, collapsed: HashSet::new(), flash: None, now: Utc::now(), last_tick: 0.0, main }
    }
}

fn init_watch() -> WatchState {
    WatchState::new(None)
}

/// The window: tall and thin.
pub fn spec() -> AppSpec<WatchState> {
    AppSpec {
        min_size: Some((280.0, 320.0)),
        scenes: WATCH_SCENES,
        poll: Some(poll_watch),
        on_key: Some(on_key_watch),
        ..AppSpec::new("Watchlist", (360.0, 760.0), init_watch, view_watch)
    }
}

/// The clock, for the skyhooks' windows.
fn poll_watch(w: &mut WatchState, t: f64, tx: &mut Tx) -> bool {
    tx.wake_after(Duration::from_secs_f64(CLOCK_TICK));
    if t - w.last_tick < CLOCK_TICK || crate::HEADLESS.load(Ordering::Relaxed) {
        return false;
    }
    w.last_tick = t;
    w.now = Utc::now();
    true
}

/// Ctrl+C copies the selected row's system; Delete removes it; Left and Right fold and unfold
/// the selected exit's section.
fn on_key_watch(w: &mut WatchState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(key) = w.selected.clone() else { return false };
    // On an exit: Left folds its section, Right unfolds it.
    if key.starts_with("x:") && matches!(ev.key, Key::Left | Key::Right) {
        if ev.key == Key::Left { w.collapsed.insert(key) } else { w.collapsed.remove(&key) };
        return true;
    }
    if ev.is_command('c') {
        if let Some(r) = w.snap.rows.iter().find(|r| r.key == key) {
            let name = r.system.clone();
            copy(w, &name, tx);
        }
        return true;
    }
    if ev.key == Key::Delete {
        ask_remove(w, &key);
        return true;
    }
    false
}

fn copy(w: &mut WatchState, name: &str, tx: &mut Tx) {
    tx.copy(name.to_string());
    w.flash = Some(format!("\"{name}\" copied to the clipboard"));
}

/// The main window keeps the list: it removes the row and sends the list back.
fn ask_remove(w: &mut WatchState, key: &str) {
    if w.selected.as_deref() == Some(key) {
        w.selected = None;
    }
    if let Some(main) = &w.main {
        let key = key.to_string();
        main.update(move |s: &mut State, _| remove(s, &key));
    }
}

fn view_watch(w: &WatchState, cx: &mut Cx<WatchState>) -> El {
    let k = Kit::neutral(w.snap.theme.is_dark(cx.system_dark()));
    cx.caption_color(k.c.text_base);
    let caption = el().key("caption-space").w(cx.chrome_insets().trailing).h(1.0);
    let title = row()
        .key("watch-title")
        .gap(7.0)
        .center_y()
        .child(icon(&EYE_ICON, 16.0).color(k.c.warning.icon))
        .child(text("Watchlist").font(k.ty.ui_medium).color(k.c.text_base));
    let toolbar = Toolbar::new().leading(title).trailing(caption).build(&k);
    let body = if w.snap.rows.is_empty() {
        col().key("watch-empty").w_full().grow(1.0).padding(16.0).gap(6.0).child(
            text("Nothing watched yet. Right-click an exit, a skyhook or a hunting system › Add to watchlist.")
                .font(k.ty.text_small)
                .color(k.c.text_muted),
        )
    } else {
        let mut list = col().key("watch-rows").w_full().padding(8.0).gap(2.0);
        let mut folded = false;
        for (i, r) in w.snap.rows.iter().enumerate() {
            if matches!(r.item, Item::Exit { .. }) {
                if i > 0 {
                    list = list.child(el().w_full().h(1.0).my(6.0).fill(k.c.border_muted));
                }
                folded = w.collapsed.contains(&r.key);
                let under = w.snap.rows[i + 1..].iter().take_while(|x| !matches!(x.item, Item::Exit { .. })).count();
                list = list.child(watch_row(w, &k, r, Some((folded, under))));
            } else if !folded {
                list = list.child(watch_row(w, &k, r, None));
            }
        }
        let viewport = list.scroll(rune::ScrollSpec { stick_bottom: false }).w_full().grow(1.0).min_h(0.0);
        col().key("watch-body").w_full().grow(1.0).min_h(0.0).child(viewport)
    };
    let hint = w.flash.clone().unwrap_or_else(|| "Click a row to copy its system · right-click to remove".into());
    let footer = row()
        .key("watch-footer")
        .w_full()
        .h(30.0)
        .px(12.0)
        .center_y()
        .child(text(hint).font(k.ty.text_small).color(k.c.text_muted).truncate().shrink().min_w(0.0));
    let page = col()
        .key("watch-page")
        .w_full()
        .h_full()
        .fill(k.c.bg_base)
        .child(toolbar)
        .child(el().w_full().h(1.0).fill(k.c.border_muted))
        .child(body)
        .child(el().w_full().h(1.0).fill(k.c.border_muted))
        .child(footer);
    rune_kit::root(page, Vec::new())
}

/// A small tag before a child row: what kind of row it is.
fn tag(k: &Kit, label: &str, bg: Color, fg: Color) -> El {
    let style = TextStyle { weight: 650.0, ..k.ty.small };
    row().w(44.0).h(18.0).center().radius(4.0).fill(bg).child(text(label.to_string()).font(style).color(fg))
}

fn muted(k: &Kit, t: impl Into<String>) -> El {
    text(t.into()).font(k.ty.text_small).color(k.c.text_muted)
}

/// The button folding or unfolding an exit's section.
fn fold_button(k: &Kit, key: &str, folded: bool, under: usize) -> El {
    let key = key.to_string();
    let glyph = if folded { &CHEVRON_RIGHT } else { &CHEVRON_DOWN };
    let mut b = row()
        .key("fold")
        .role("button")
        .label(if folded { "Expand" } else { "Collapse" })
        .size(20.0, 20.0)
        .center()
        .radius(4.0)
        .hover(k.c.hover)
        .cursor(Cursor::Pointer)
        .child(icon(glyph, 14.0).color(k.c.icon_muted))
        .on_press(move |w: &mut WatchState| {
            if !w.collapsed.remove(&key) {
                w.collapsed.insert(key.clone());
            }
        });
    if under == 0 {
        // Nothing under it: nothing to fold.
        b = el().key("fold").size(20.0, 20.0);
    }
    b
}

/// A row; an exit's gets its fold button (`fold`: folded, and how many rows are under it).
fn watch_row(w: &WatchState, k: &Kit, r: &WatchRow, fold: Option<(bool, usize)>) -> El {
    let selected = w.selected.as_deref() == Some(r.key.as_str());
    let mut line = row().key(r.key.clone()).w_full().gap(8.0).center_y().radius(k.radius.sm).cursor(Cursor::Pointer);
    line = match &r.item {
        Item::Exit { region, sig, hub, space } => {
            let (folded, under) = fold.unwrap_or((false, 0));
            let mut line = line
                .h(32.0)
                .pl(2.0)
                .pr(8.0)
                .gap(6.0)
                .child(fold_button(k, &r.key, folded, under))
                // The exit's security: high, low, null or W-space, coloured as the Class column.
                .child(el().key("space-dot").size(8.0, 8.0).radius(4.0).fill(space_color(k, *space)).a11y_hidden())
                .child(text(r.system.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink().min_w(0.0))
                .child(text(region.clone()).font(k.ty.text_small).color(k.c.text_muted).truncate().shrink().min_w(0.0));
            // Folded: how many rows it hides.
            if folded {
                line = line.child(
                    row().h(18.0).px(6.0).center_y().radius(9.0).fill(k.c.layer_02).child(
                        text(under.to_string()).font(k.ty.small).color(k.c.text_muted),
                    ),
                );
            }
            line.child(el().grow(1.0))
            .child(muted(k, *hub))
            .child(hub_sig_pill(k, sig))
        }
        child => {
            let line = line.h(28.0).pl(20.0).pr(8.0);
            match child {
                Item::Skyhook { planet, jumps, window } => {
                    let when = match window {
                        Some((start, end)) if *start <= w.now => {
                            let left = *end - w.now;
                            let color = if left < TimeDelta::minutes(30) { k.c.danger.icon } else { k.c.success.icon };
                            text(format!("closes in {}", duration(left))).font(k.ty.mono).color(color)
                        }
                        Some((start, _)) => muted(k, format!("opens in {}", duration(*start - w.now))),
                        None => muted(k, "—"),
                    };
                    line.child(tag(k, "SKY", k.c.info.bg, k.c.info.fg))
                        .child(skyhook_page::planet_name(k, planet))
                        .child(el().grow(1.0))
                        .child(muted(k, jumps_label(*jumps)))
                        .child(when)
                }
                Item::Spot { jumps, npc } => {
                    let kills = match npc {
                        Some(n) => text(format!("{n} NPC"))
                            .font(k.ty.mono)
                            .color(if *n >= HOT_NPC { k.c.text_accent } else { k.c.text_base }),
                        None => muted(k, "…"),
                    };
                    line.child(tag(k, "HUNT", k.c.success.bg, k.c.success.fg))
                        .child(text(r.system.clone()).font(k.ty.text_small).color(k.c.text_base).truncate().shrink().min_w(0.0))
                        .child(el().grow(1.0))
                        .child(muted(k, jumps_label(*jumps)))
                        .child(kills)
                }
                Item::Poi { jumps, comment, .. } => line
                    .child(tag(k, "POI", k.c.warning.bg, k.c.warning.fg))
                    .child(text(r.system.clone()).font(k.ty.text_small).color(k.c.text_base))
                    .child(
                        text(comment.clone())
                            .font(k.ty.text_small)
                            .color(k.c.text_muted)
                            .truncate()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .help_when_truncated(comment.clone()),
                    )
                    .child(muted(k, jumps_label(*jumps))),
                Item::Exit { .. } => unreachable!(),
            }
        }
    };
    line = if selected { line.fill(k.alpha(k.c.text_accent, if k.dark { 0.24 } else { 0.2 })) } else { line.hover(k.c.hover) };
    let (key, name) = (r.key.clone(), r.system.clone());
    let (key2, name2) = (key.clone(), name.clone());
    line.label(name.clone())
        .on_press_tx(move |w: &mut WatchState, tx: &mut Tx| {
            w.selected = Some(key.clone());
            copy(w, &name, tx);
        })
        .on_secondary_press(move |w: &mut WatchState, p: PointerPress, tx: &mut Tx| {
            w.selected = Some(key2.clone());
            let (key, name) = (key2.clone(), name2.clone());
            let menu = rune::PopupMenu::new()
                .item(rune::PopupItem::new("copy", "Copy system name"))
                .separator()
                .item(rune::PopupItem::new("remove", "Remove from watchlist"));
            tx.popup_menu(menu, p, move |w: &mut WatchState, picked, tx| match picked {
                Some("copy") => copy(w, &name, tx),
                Some("remove") => ask_remove(w, &key),
                _ => {}
            });
        })
}

// ---------------------------------------------------------------------------------------------
// Headless scenes (`--window watchlist --scene watch-demo`)

const WATCH_SCENES: &[(&str, fn(&mut WatchState))] =
    &[("watch-demo", watch_demo), ("watch-folded", watch_folded), ("watch-empty", |_| {})];

/// The demo with its first exit folded.
fn watch_folded(w: &mut WatchState) {
    watch_demo(w);
    if let Some(r) = w.snap.rows.first() {
        w.collapsed.insert(r.key.clone());
    }
}

/// The demo's data with an exit's skyhooks and hunting systems watched, and another exit added
/// alone.
pub fn demo_watch_state(s: &mut State) {
    demo(s);
    let busiest = s.pages[0].rows.iter().max_by_key(|r| skyhook_counts(s, r)).cloned();
    if let Some(sig) = busiest {
        let near: Vec<WatchSkyhook> = skyhooks_near(s, &sig)
            .into_iter()
            .take(2)
            .map(|n| WatchSkyhook { planet: n.planet_id, name: n.planet.clone(), system: n.system_id, jumps: n.jumps })
            .collect();
        for sky in near {
            add_skyhook(s, &sig.id, sky);
        }
        let spots: Vec<WatchSpot> = s
            .hunts
            .get(&sig.id)
            .map(|h| h.spots.iter().take(2).map(|x| WatchSpot { system: x.id, name: x.name.clone(), jumps: x.distance }).collect())
            .unwrap_or_default();
        for spot in spots {
            add_spot(s, &sig.id, spot);
        }
    }
    // An exit near a point of interest, added alone.
    let near_poi = s.all.iter().find(|x| !poi::near_exit(s, x).is_empty()).map(|x| x.id.clone());
    if let Some(id) = near_poi {
        add_exit(s, &id);
    }
}

fn watch_demo(w: &mut WatchState) {
    let mut s = init();
    demo_watch_state(&mut s);
    w.now = s.now;
    w.snap = Snapshot { rows: rows(&s), theme: ThemeChoice::System };
    w.selected = w.snap.rows.get(1).map(|r| r.key.clone());
}

#[cfg(test)]
mod tests {
    use super::super::tests::loaded;
    use super::*;

    fn some_sky(s: &State) -> (String, WatchSkyhook) {
        let t = &s.sky_rows[0];
        (t.exit.clone(), WatchSkyhook { planet: t.planet_id, name: t.planet.clone(), system: t.system_id, jumps: t.jumps })
    }

    #[test]
    fn adding_a_child_adds_its_exit_and_removing_the_last_child_removes_it() {
        let mut s = loaded();
        let (sig, sky) = some_sky(&s);
        add_skyhook(&mut s, &sig, sky.clone());
        add_skyhook(&mut s, &sig, sky.clone());
        assert_eq!(s.watch.len(), 1);
        assert_eq!(s.watch[0].skyhooks.len(), 1, "added once");
        let r = rows(&s);
        assert_eq!(r[0].key, format!("x:{sig}"), "the exit first");
        assert!(matches!(r[1].item, Item::Skyhook { .. }));
        remove(&mut s, &format!("k:{sig}:{}", sky.planet));
        assert!(s.watch.is_empty(), "no child left, not added itself: the exit goes");
    }

    #[test]
    fn a_pinned_exit_stays_alone_and_removing_it_removes_its_children() {
        let mut s = loaded();
        let (sig, sky) = some_sky(&s);
        add_exit(&mut s, &sig);
        add_skyhook(&mut s, &sig, sky.clone());
        remove(&mut s, &format!("k:{sig}:{}", sky.planet));
        assert_eq!(s.watch.len(), 1, "added itself: it stays");
        add_skyhook(&mut s, &sig, sky);
        remove(&mut s, &format!("x:{sig}"));
        assert!(s.watch.is_empty());
    }

    #[test]
    fn children_group_under_their_exit_and_pois_show_under_it() {
        let mut s = init();
        demo_watch_state(&mut s);
        let r = rows(&s);
        let exits: Vec<_> = r.iter().filter(|x| matches!(x.item, Item::Exit { .. })).collect();
        assert_eq!(exits.len(), s.watch.len());
        assert!(r.iter().any(|x| matches!(x.item, Item::Spot { .. })));
        assert!(r.iter().any(|x| matches!(x.item, Item::Poi { .. })), "the exit near a POI lists it");
        // Every child follows its own exit.
        let mut exit = "";
        for x in &r {
            let sig = x.key.split(':').nth(1).unwrap();
            if matches!(x.item, Item::Exit { .. }) {
                exit = sig;
            }
            assert_eq!(sig, exit, "{}", x.key);
        }
        // A point of interest removed stays hidden under that exit.
        let poi = r.iter().find(|x| matches!(x.item, Item::Poi { .. })).unwrap().key.clone();
        remove(&mut s, &poi);
        assert!(!rows(&s).iter().any(|x| x.key == poi));
    }

    #[test]
    fn the_watchlist_is_kept_while_its_wormholes_are_up() {
        let mut s = loaded();
        let (sig, sky) = some_sky(&s);
        add_skyhook(&mut s, &sig, sky);
        let back = init_with(&snapshot(&s));
        assert_eq!(back.watch, s.watch);
        // The wormhole collapses: its exit goes.
        let list: Vec<_> = s.all.iter().filter(|x| x.id != sig).cloned().collect();
        let now = s.now;
        merge(&mut s, list, now);
        sync(&mut s);
        assert!(s.watch.is_empty());
    }
}
