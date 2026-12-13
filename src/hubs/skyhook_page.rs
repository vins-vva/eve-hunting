//! The skyhooks page: the Orbital Skyhooks ESI lists as raidable now or soon, within range of a
//! Thera or Turnur exit, with what their planet harvests and their vulnerability window.
//! The reagents and the range are chosen in the settings' Skyhooks tab.

use super::*;
use crate::skyhooks::{Phase, Target};

static SKYHOOK_ICON: Icon = Icon {
    name: "page-skyhooks",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="3.6" stroke="currentColor" stroke-width="1.3" fill="none"/><ellipse cx="8" cy="8" rx="6.6" ry="2.4" transform="rotate(-20 8 8)" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

/// The nav's Skyhooks row: how many are listed.
pub fn nav_row(s: &State, k: &Kit) -> El {
    SidebarRow::new("Skyhooks")
        .icon(&SKYHOOK_ICON)
        .height(32.0)
        .selected(s.view == View::Skyhooks)
        .detail(s.reach.targets.len().to_string())
        .on_select(|s: &mut State, tx| show_view(s, View::Skyhooks, tx))
        .build(k)
        .key("nav-skyhooks")
}

/// The rows from the skyhooks in reach, in the page's sort; the selection kept while listed.
pub fn refresh_rows(s: &mut State) {
    s.sky_rows = s.reach.targets.clone();
    let (col, dir) = s.sky_sort.clone();
    sort_rows(s, &col, dir);
    if s.sky_selected.is_some_and(|id| !s.sky_rows.iter().any(|t| t.planet_id == id)) {
        s.sky_selected = None;
    }
}

/// Open windows first, closing soonest; then those to come, opening soonest.
fn window_key(t: &Target, now: DateTime<Utc>) -> (Phase, DateTime<Utc>) {
    skyhooks::window_key(t.start, t.end, now)
}

/// "closes in 1h 12m" (red under half an hour), or "opens in 8m".
fn window_cell(k: &Kit, phase: Phase, start: DateTime<Utc>, end: DateTime<Utc>, now: DateTime<Utc>) -> SkyCell {
    match phase {
        Phase::Open => {
            let left = end - now;
            let c = SkyCell::text(format!("closes in {}", duration(left))).mono();
            if left < TimeDelta::minutes(30) { c.color(k.c.danger.icon) } else { c.color(k.c.success.icon) }
        }
        Phase::Soon => SkyCell::text(format!("opens in {}", duration(start - now))).mono().muted(),
    }
}

/// A row's faint tint: green when marked Done, orange when marked Low amount.
fn row_tint(s: &State, k: &Kit, planet: u64) -> Option<Color> {
    let strength = if k.dark { 0.12 } else { 0.14 };
    if is_done(s, planet) {
        Some(k.alpha(k.c.success.icon, strength))
    } else if is_low(s, planet) {
        Some(k.alpha(k.c.warning.icon, strength))
    } else {
        None
    }
}

/// A table cell that can carry its row's tint. Without one it is the table's own cell; with one,
/// the tint fills the whole cell, padding included, so the row reads as one band.
pub(super) enum SkyCell {
    Text { text: String, color: Option<Color>, mono: bool, muted: bool },
    El(El),
}

impl SkyCell {
    pub(super) fn text(t: impl Into<String>) -> SkyCell {
        SkyCell::Text { text: t.into(), color: None, mono: false, muted: false }
    }

    pub(super) fn el(e: El) -> SkyCell {
        SkyCell::El(e)
    }

    pub(super) fn mono(mut self) -> Self {
        if let SkyCell::Text { mono, .. } = &mut self {
            *mono = true;
        }
        self
    }

    pub(super) fn muted(mut self) -> Self {
        if let SkyCell::Text { muted, .. } = &mut self {
            *muted = true;
        }
        self
    }

    pub(super) fn color(mut self, c: Color) -> Self {
        if let SkyCell::Text { color, .. } = &mut self {
            *color = Some(c);
        }
        self
    }

    fn build(self, k: &Kit, tint: Option<Color>, column: &str) -> Cell {
        let Some(tint) = tint else {
            return match self {
                SkyCell::Text { text, color, mono, muted } => {
                    let mut c = Cell::text(text);
                    if mono {
                        c = c.mono();
                    }
                    if muted {
                        c = c.muted();
                    }
                    if let Some(color) = color {
                        c = c.color(color);
                    }
                    c
                }
                SkyCell::El(e) => Cell::el(e),
            };
        };
        // As the table draws its own cells (rune_kit's TableStyle::from_kit, not exported).
        let content = match self {
            SkyCell::Text { text: t, color, mono, muted } => text(t.clone())
                .font(if mono { k.ty.mono.features("'tnum' 1") } else { k.ty.text_small })
                .color(color.unwrap_or(if muted { k.c.text_muted } else { k.c.text_base }))
                .truncate()
                .shrink()
                .min_w(0.0)
                .help_when_truncated(t),
            SkyCell::El(e) => e,
        };
        let pad = 10.0;
        let mut band = row()
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .center_y()
            .child(el().key("tint").pin(Some(-pad), Some(0.0), Some(-pad), Some(0.0)).fill(tint).a11y_hidden());
        if matches!(column, "per_hour" | "capacity" | "sec" | "jumps") {
            band = band.child(el().grow(1.0));
        }
        Cell::el(band.child(content))
    }
}

fn sort_rows(s: &mut State, col: &str, dir: SortDir) {
    s.sky_sort = (col.to_string(), dir);
    let now = s.now;
    s.sky_rows.sort_by(|a, b| {
        let o = match col {
            "window" => window_key(a, now).cmp(&window_key(b, now)),
            "planet" => rune_kit::natural_cmp(&a.planet, &b.planet),
            "reagent" => a.reagent.label().cmp(b.reagent.label()),
            "per_hour" => a.per_hour.cmp(&b.per_hour),
            "capacity" => a.surplus_capacity.cmp(&b.surplus_capacity),
            "sec" => a.sec.total_cmp(&b.sec),
            "region" => a.region.cmp(&b.region),
            "exit" => (hub_name(a.hub), &a.exit_name).cmp(&(hub_name(b.hub), &b.exit_name)),
            "jumps" => a.jumps.cmp(&b.jumps),
            _ => std::cmp::Ordering::Equal,
        };
        dir.apply(o.then_with(|| window_key(a, now).cmp(&window_key(b, now))))
    });
}

fn row_id(planet_id: u64) -> String {
    format!("sky-{planet_id}")
}

fn planet_of(row_id: &str) -> Option<u64> {
    row_id.strip_prefix("sky-").and_then(|x| x.parse().ok())
}

fn selected(s: &State) -> Option<&Target> {
    s.sky_selected.and_then(|id| s.sky_rows.iter().find(|t| t.planet_id == id))
}

fn reagent_color(k: &Kit, r: Reagent) -> Color {
    match r {
        Reagent::Magmatic => k.c.warning.icon,
        Reagent::Superionic => k.c.info.icon,
    }
}

/// "Open" on green while the bay can be stolen from, "Soon" before.
fn state_pill(k: &Kit, phase: Phase) -> El {
    let (label, bg, fg) = match phase {
        Phase::Open => ("OPEN", k.c.success.bg, k.c.success.fg),
        Phase::Soon => ("SOON", k.c.layer_02, k.c.text_muted),
    };
    let style = TextStyle { weight: 650.0, ..k.ty.small };
    row().h(20.0).px(7.0).center_y().radius(4.0).fill(bg).child(text(label).font(style).color(fg))
}

/// "1,234" for 1234.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The connections' Skyhooks column, and its card

/// The connections table's Skyhooks cell: those open now, and in parentheses those opening soon.
/// Clicking it lists them (`exit_card`). `None` when there are none.
pub fn exit_cell(s: &State, k: &Kit, sig: &Signature) -> Option<El> {
    let (open, soon) = skyhook_counts(s, sig);
    if open + soon == 0 {
        return None;
    }
    let id = sig.id.clone();
    let shown = s.sky_hint.as_deref() == Some(id.as_str());
    let mut label = format!("{open} raidable skyhook{} now", plural(open));
    let mut cell = row()
        .key(format!("sky-hint-{id}"))
        .role("button")
        .h(22.0)
        .px(4.0)
        .mx(-4.0)
        .gap(4.0)
        .center_y()
        .radius(4.0)
        .fill(if shown { k.c.hover } else { Color::TRANSPARENT })
        .hover(k.c.hover)
        .cursor(Cursor::Pointer)
        .child(
            text(open.to_string())
                .font(k.ty.mono)
                .color(if open > 0 { k.c.text_accent } else { k.c.text_muted })
                .a11y_hidden(),
        );
    if s.skyhook_filter.soon_minutes > 0 {
        label = format!("{label}, {soon} opening soon");
        cell = cell.child(text(format!("({soon})")).font(k.ty.mono).color(k.c.text_muted).a11y_hidden());
    }
    Some(cell.label(label).on_press(move |s: &mut State| toggle_hint(s, &id)))
}

/// A click on a count: opens its card, or closes it when it is the one open.
fn toggle_hint(s: &mut State, id: &str) {
    let again = s.sky_hint.as_deref() == Some(id);
    close_hint(s);
    poi::close_hint(s);
    if !again {
        s.sky_hint = Some(id.to_string());
    }
}

/// Closes the card: its ✕, its count, Esc, a click elsewhere.
pub fn close_hint(s: &mut State) {
    if s.sky_hint.is_some() && route_card::holds_card(s) {
        route_card::close(s);
    }
    s.sky_hint = None;
}

/// The skyhooks within range of the clicked exit, open first, under its count: each with its
/// reagent, units per hour, window and jumps (click them for the route).
pub fn exit_card(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(sig) = s.sky_hint.as_ref().and_then(|id| s.all.iter().find(|x| &x.id == id)) else { return };
    let mut near = skyhooks_near(s, sig);
    if near.is_empty() {
        return;
    }
    near.sort_by_key(|n| (!n.is_open(s.now), n.jumps, std::cmp::Reverse(n.per_hour)));
    let header = row()
        .w_full()
        .h(22.0)
        .gap(6.0)
        .center_y()
        .child(
            text(format!("Raidable skyhooks ≤{} jumps from {}", s.skyhook_filter.jumps, sig.in_system_name))
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate()
                .shrink(),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .key("sky-card-close")
                .role("button")
                .label("Close")
                .size(22.0, 22.0)
                .center()
                .radius(k.radius.sm)
                .hover(k.c.hover)
                .cursor(Cursor::Pointer)
                .child(icon(k.glyph.clear, 14.0).color(k.c.icon_muted))
                .on_press(close_hint),
        );
    let mut rows = col().key("sky-card-rows").w_full().gap(8.0);
    for n in &near {
        let open = n.is_open(s.now);
        let head = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(state_pill(k, n.phase(s.now)))
            .child(text(n.planet.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink())
            .child(text(format!("{:.1}", n.sec)).font(k.ty.mono).color(space_color(k, n.space)))
            .child(mark_pills(s, k, n.planet_id))
            .child(el().grow(1.0))
            .child(route_card::jumps(
                s,
                k,
                format!("route-card-sky-{}", n.planet_id),
                sig.in_system_id,
                n.system_id,
                jumps_label(n.jumps),
                k.c.text_accent,
            ));
        let window = if open {
            format!("closes in {}", duration(n.end - s.now))
        } else {
            format!("opens in {}", duration(n.start - s.now))
        };
        let detail = row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(text(n.reagent.label()).font(k.ty.small).color(reagent_color(k, n.reagent)))
            .child(text(format!("· {} units/h · {window}", thousands(n.per_hour))).font(k.ty.small).color(k.c.text_muted));
        rows = rows.child(col().w_full().gap(3.0).child(head).child(detail));
    }
    // Long lists scroll: about seven skyhooks show at once.
    let height = (near.len().min(7) as f32) * 43.0 - 8.0;
    let viewport = rows.scroll(rune::ScrollSpec { stick_bottom: false }).w_full().h(height);
    let body = col()
        .key("sky-card-body")
        .w(360.0)
        .padding(10.0)
        .gap(8.0)
        .child(header)
        .child(el().w_full().h(1.0).fill(k.c.border_muted))
        .child(rune_kit::scroll_bar(k, "sky-card-area", "sky-card-scroll", viewport).w_full().h(height));
    let anchor = format!("sky-hint-{}", sig.id);
    // A click anywhere else closes it (and only that).
    layer.push(rune_kit::scrim("sky-card-scrim", close_hint));
    let card = rune_kit::popover::raised(k, body, k.radius.md)
        .key("sky-card")
        // A hit target, so the rows under it neither light up nor take its clicks.
        .on_press(|_: &mut State| {});
    layer.push(rune_kit::popover::anchored(k, card, &anchor, Placement::BottomStart, 4.0));
}

// ---------------------------------------------------------------------------------------------
// The selected connection's skyhooks, under the connections

/// The selected connection's skyhooks (open, then opening soon as the settings count them), in
/// the table's sort.
pub fn exit_rows(s: &State) -> Vec<&skyhooks::Near> {
    let Some(sig) = selected_signature(s) else { return Vec::new() };
    let mut rows = skyhooks_near(s, sig);
    let now = s.now;
    let window = |n: &skyhooks::Near| skyhooks::window_key(n.start, n.end, now);
    let (col, dir) = &s.exit_sky_sort;
    rows.sort_by(|a, b| {
        let o = match col.as_str() {
            "window" => window(a).cmp(&window(b)),
            "planet" => rune_kit::natural_cmp(&a.planet, &b.planet),
            "reagent" => a.reagent.label().cmp(b.reagent.label()),
            "per_hour" => a.per_hour.cmp(&b.per_hour),
            "sec" => a.sec.total_cmp(&b.sec),
            "jumps" => a.jumps.cmp(&b.jumps),
            _ => std::cmp::Ordering::Equal,
        };
        dir.apply(o.then_with(|| window(a).cmp(&window(b))))
    });
    rows
}

/// The header in its Skyhooks mode: the switch, the range and the counts, and the selected
/// skyhook's links.
pub fn exit_header(s: &State, k: &Kit, tabs: El) -> El {
    let f = s.skyhook_filter;
    let sig = selected_signature(s);
    let mut none_listed = false;
    let title = match sig {
        Some(sig) => format!("≤{} jumps from {}", f.jumps, sig.in_system_name),
        None => format!("≤{} jumps", f.jumps),
    };
    let info = match sig {
        None => exit_empty(s),
        Some(sig) if sig.space() == Space::Wormhole => "W-space exit: no stargates, no skyhooks reached".into(),
        Some(_) if s.raidable_error.is_some() => "ESI skyhooks unavailable".into(),
        Some(_) if s.raidable_at.is_none() => "Loading the raidable skyhooks…".into(),
        Some(sig) => {
            let (open, soon) = skyhook_counts(s, sig);
            if open + soon == 0 {
                none_listed = true;
            }
            let soon = match f.soon_minutes {
                0 => String::new(),
                m => format!(", {soon} opening within {}", settings::new_minutes_label(m)),
            };
            let reagents = match (f.magmatic, f.superionic) {
                (true, true) => "",
                (true, false) => " · Magmatic Gas only",
                (false, true) => " · Superionic Ice only",
                (false, false) => " · no reagent chosen in the settings",
            };
            format!("{open} raidable now{soon}{reagents}")
        }
    };
    let info = if none_listed { exit_empty(s) } else { info };
    let mut bar = row()
        .key("spots-header")
        .w_full()
        .h(32.0)
        .min_h(32.0)
        .center_y()
        .gap(12.0)
        .child(tabs)
        .child(text(title).font(k.ty.body_medium).color(k.c.text_base))
        .child(text(info).font(k.ty.text_small).color(k.c.text_muted).truncate().min_w(0.0).shrink())
        .child(el().grow(1.0));
    let rows = exit_rows(s);
    let picked = s.exit_sky_selected.and_then(|id| rows.into_iter().find(|n| n.planet_id == id));
    if let Some((n, sys)) = picked.and_then(|n| Some((n, universe::universe().system(n.system_id)?))) {
        bar = bar.child(system_actions(k, &sys.name, &sys.region, n.system_id, n.space));
    }
    bar
}

/// The selected connection's skyhooks: window, planet, reagent, units per hour and the jumps
/// from its exit (click them for the route).
pub fn exit_table(s: &State, k: &Kit) -> El {
    let ck = k.clone();
    Table::new(
        |s: &State| &s.exit_sky_table,
        |s: &mut State| &mut s.exit_sky_table,
        |s: &State| exit_rows(s).len(),
        |s: &State, i| Cow::Owned(row_id(exit_rows(s)[i].planet_id)),
    )
    .name("Skyhooks of the selected connection")
    .column(TableColumn::new("state", "").width(64.0).resizable(false))
    .column(TableColumn::new("window", "Window").width(150.0).sortable())
    .column(TableColumn::new("planet", "Planet").flex(1.0).min(110.0).sortable())
    .column(TableColumn::new("sec", "Sec").width(56.0).align(Align::End).sortable())
    .column(TableColumn::new("region", "Region").flex(0.8).min(90.0))
    .column(TableColumn::new("reagent", "Reagent").width(130.0).sortable())
    .column(TableColumn::new("per_hour", "Units/h").width(84.0).align(Align::End).sortable())
    .column(TableColumn::new("jumps", "Distance").width(88.0).align(Align::End).sortable())
    .column(TableColumn::new("low", "Low amount").width(100.0).resizable(false))
    .column(TableColumn::new("done", "Done").width(64.0).resizable(false))
    .cell(move |s: &State, i, column| {
        let rows = exit_rows(s);
        let n = rows[i];
        let k = &ck;
        let phase = n.phase(s.now);
        let cell = match column {
            "state" => SkyCell::el(state_pill(k, phase)),
            "window" => window_cell(k, phase, n.start, n.end, s.now),
            "planet" if is_done(s, n.planet_id) => SkyCell::text(&n.planet).muted(),
            "planet" => SkyCell::text(&n.planet),
            "low" | "done" => match selected_signature(s) {
                Some(sig) => {
                    let mark = if column == "low" { Mark::Low } else { Mark::Done };
                    SkyCell::el(mark_cell(s, k, n.planet_id, mark, &sig.id))
                }
                None => SkyCell::text(""),
            },
            "sec" => SkyCell::text(format!("{:.1}", n.sec)).mono().color(space_color(k, n.space)),
            "region" => SkyCell::text(universe::universe().system(n.system_id).map_or("", |x| x.region.as_str())).muted(),
            "reagent" => SkyCell::text(n.reagent.label()).color(reagent_color(k, n.reagent)),
            "per_hour" => SkyCell::text(thousands(n.per_hour)).mono(),
            "jumps" => match selected_signature(s) {
                Some(sig) => SkyCell::el(route_card::jumps(
                    s,
                    k,
                    format!("route-exit-sky-{}", n.planet_id),
                    sig.in_system_id,
                    n.system_id,
                    jumps_label(n.jumps),
                    k.c.text_base,
                )),
                None => SkyCell::text(jumps_label(n.jumps)).mono(),
            },
            _ => SkyCell::text(""),
        };
        cell.build(k, row_tint(s, k, n.planet_id), column)
    })
    .on_sort(|s: &mut State, col, dir, _| s.exit_sky_sort = (col.to_string(), dir))
    .on_select(|s: &mut State, id, _| s.exit_sky_selected = planet_of(id))
    .on_open(|s: &mut State, id, tx| {
        let id = planet_of(id);
        let name = exit_rows(s).into_iter().find(|n| Some(n.planet_id) == id).and_then(|n| system_name(n.system_id));
        if let Some(name) = name {
            tx.copy(name.to_string());
            s.flash = Some(format!("\"{name}\" copied to the clipboard"));
        }
    })
    .zebra(true)
    .build(s, k)
    .grow(1.0)
    .min_h(0.0)
}

/// Why the selected connection lists no skyhook.
fn exit_empty(s: &State) -> String {
    match selected_signature(s) {
        None => "Select a connection to see the skyhooks within its range".into(),
        Some(sig) if sig.space() == Space::Wormhole => "W-space exit: no stargates".into(),
        Some(_) if s.raidable_at.is_none() => "Loading the raidable skyhooks…".into(),
        Some(_) => "No raidable skyhook within range · Settings › Skyhooks for reagents, range and how soon".into(),
    }
}

// ---------------------------------------------------------------------------------------------
// Marks: "Low amount" and "Done", while the wormhole they were set through is up

/// A mark the user puts on a skyhook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Low,
    Done,
}

/// Whether a skyhook's marks still hold: their wormhole hasn't expired, and EVE-Scout still
/// lists it (once its list has come).
fn holds(s: &State, m: &settings::SkyhookMark) -> bool {
    s.now < m.expires && (!s.loaded_once || s.all.iter().any(|x| x.id == m.wormhole))
}

fn mark_of(s: &State, planet: u64) -> Option<&settings::SkyhookMark> {
    s.sky_marks.get(&planet).filter(|m| holds(s, m))
}

pub fn is_done(s: &State, planet: u64) -> bool {
    mark_of(s, planet).is_some_and(|m| m.done)
}

pub fn is_low(s: &State, planet: u64) -> bool {
    mark_of(s, planet).is_some_and(|m| m.low)
}

/// The marks to save: those whose wormhole is still up, by planet.
pub fn saved_marks(s: &State) -> Vec<settings::SkyhookMark> {
    let mut list: Vec<_> = s.sky_marks.values().filter(|m| holds(s, m) && (m.low || m.done)).cloned().collect();
    list.sort_by_key(|m| m.planet);
    list
}

/// A click on a checkbox, through the wormhole `exit` (signature id): the mark on or off. The
/// skyhook's marks then last as long as that wormhole.
pub fn toggle_mark(s: &mut State, planet: u64, mark: Mark, exit: &str) {
    let Some(sig) = s.all.iter().find(|x| x.id == exit) else { return };
    let (wormhole, expires) = (sig.id.clone(), sig.expires_at);
    let (mut low, mut done) = (is_low(s, planet), is_done(s, planet));
    match mark {
        Mark::Low => low ^= true,
        Mark::Done => done ^= true,
    }
    if low || done {
        s.sky_marks.insert(planet, settings::SkyhookMark { planet, wormhole, expires, low, done });
    } else {
        s.sky_marks.remove(&planet);
    }
}

/// A grid's "Low" or "Done" checkbox; its marks last as long as the wormhole `exit`.
fn mark_cell(s: &State, k: &Kit, planet: u64, mark: Mark, exit: &str) -> El {
    let exit = exit.to_string();
    let (on, label) = match mark {
        Mark::Low => (is_low(s, planet), "Low amount"),
        Mark::Done => (is_done(s, planet), "Done"),
    };
    Checkbox::new(on)
        .label(label)
        .hide_label()
        .on_toggle(move |s: &mut State| toggle_mark(s, planet, mark, &exit))
        .build(k)
}

fn mark_pill(k: &Kit, label: &str, bg: Color, fg: Color) -> El {
    let style = TextStyle { weight: 650.0, ..k.ty.small };
    row().h(18.0).px(6.0).center_y().radius(4.0).fill(bg).child(text(label.to_string()).font(style).color(fg))
}

/// "LOW" and "DONE", as marked (in the Skyhooks column's card).
fn mark_pills(s: &State, k: &Kit, planet: u64) -> El {
    let mut r = row().gap(4.0).center_y();
    if is_low(s, planet) {
        r = r.child(mark_pill(k, "LOW", k.c.warning.bg, k.c.warning.fg));
    }
    if is_done(s, planet) {
        r = r.child(mark_pill(k, "DONE", k.c.layer_02, k.c.text_muted));
    }
    r
}

// ---------------------------------------------------------------------------------------------
// The page

pub fn page(s: &State, k: &Kit) -> El {
    let frame = col()
        .key("sky-frame")
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .radius(k.radius.md)
        .fill(k.c.bg_base)
        .clip_rounded(k.radius.md)
        .child(table(s, k));
    col()
        .key("sky-page")
        .w_full()
        .h_full()
        .padding(12.0)
        .gap(10.0)
        .child(status(s, k))
        .child(details(s, k))
        .child(frame)
}

fn status(s: &State, k: &Kit) -> El {
    let f = s.skyhook_filter;
    let n = s.sky_rows.len();
    let open = s.sky_rows.iter().filter(|t| t.is_open(s.now)).count();
    let reagents = match (f.magmatic, f.superionic) {
        (true, true) => "",
        (true, false) => " · Magmatic Gas only",
        (false, true) => " · Superionic Ice only",
        (false, false) => " · no reagent chosen in the settings",
    };
    let line = match (&s.raidable_error, s.raidable_at, s.last_update) {
        (Some(e), _, _) => text(format!("ESI skyhooks unavailable: {e}")).color(k.c.danger.icon),
        (None, None, _) => text("Loading the raidable skyhooks from ESI…").color(k.c.text_muted),
        (None, Some(_), None) => text("Loading EVE-Scout data…").color(k.c.text_muted),
        (None, Some(at), Some(_)) => text(format!(
            "{n} raidable skyhook{} within {} jumps of {}, {open} open now{reagents} · out of {} listed by ESI, {} ago",
            plural(n),
            f.jumps,
            match f.hubs {
                HubFilter::Both => "a Thera or Turnur exit",
                HubFilter::Thera => "a Thera exit",
                HubFilter::Turnur => "a Turnur exit",
            },
            s.raidable.iter().filter(|r| r.end > s.now).count(),
            ago(s.now, at)
        ))
        .color(k.c.text_muted),
    };
    row()
        .key("sky-status")
        .w_full()
        .center_y()
        .gap(10.0)
        .child(line.font(k.ty.text_small).truncate().shrink().min_w(0.0))
        .child(el().grow(1.0))
        .child(hub_filter(s, k))
        .child(
            Button::new("Reagents and range…")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut State| {
                    s.settings_open = true;
                    s.settings_tab = SettingsTab::Skyhooks;
                })
                .build(k)
                .key("sky-settings"),
        )
}

/// Thera, Turnur or both: the exits the page measures from.
fn hub_filter(s: &State, k: &Kit) -> El {
    SegmentedControl::new(&HubFilter::ALL.map(HubFilter::label), Some(s.skyhook_filter.hubs.index()))
        .label("Exits of")
        .fit()
        .on_pick(|s: &mut State, i, _| {
            s.skyhook_filter.hubs = HubFilter::ALL[i];
            recompute_skyhooks(s);
        })
        .build(k)
        .key("sky-hubs")
}

fn details(s: &State, k: &Kit) -> El {
    let bar = row().key("sky-details").w_full().h(32.0).min_h(32.0).center_y().gap(10.0);
    let Some(t) = selected(s) else {
        let hint = s.flash.clone().unwrap_or_else(|| {
            "Select a skyhook for its links · double-click or Enter copies the system name · click the jumps for the route".into()
        });
        return bar.child(text(hint).font(k.ty.text_small).color(k.c.text_muted));
    };
    let window = match t.phase(s.now) {
        Phase::Open => format!("raidable for {} more", duration(t.end - s.now)),
        Phase::Soon => format!("raidable in {}", duration(t.start - s.now)),
    };
    let summary = format!(
        "{} ({}, {}) · {} {}/h · {} · {} from {} via {}",
        t.planet,
        t.region,
        t.reagent.planet_kind(),
        thousands(t.per_hour),
        t.reagent.label(),
        window,
        jumps_label(t.jumps),
        t.exit_name,
        hub_name(t.hub),
    );
    let mut bar = bar.child(text(summary).font(k.ty.text_small).color(k.c.text_base).truncate().grow(1.0).min_w(0.0));
    if let Some(flash) = &s.flash {
        bar = bar.child(text(flash.clone()).font(k.ty.text_small).color(k.c.text_muted));
    }
    bar.child(system_actions(k, &t.system, &t.region, t.system_id, t.space))
}

fn table(s: &State, k: &Kit) -> El {
    let ck = k.clone();
    Table::new(
        |s: &State| &s.sky_table,
        |s: &mut State| &mut s.sky_table,
        |s: &State| s.sky_rows.len(),
        |s: &State, i| Cow::Owned(row_id(s.sky_rows[i].planet_id)),
    )
    .name("Raidable skyhooks")
    .column(TableColumn::new("state", "").width(64.0).resizable(false))
    .column(TableColumn::new("window", "Window").width(150.0).sortable())
    .column(TableColumn::new("planet", "Planet").flex(1.0).min(110.0).sortable())
    .column(TableColumn::new("reagent", "Reagent").width(130.0).sortable())
    .column(TableColumn::new("per_hour", "Units/h").width(84.0).align(Align::End).sortable())
    .column(TableColumn::new("capacity", "Surplus max").width(104.0).align(Align::End).sortable())
    .column(TableColumn::new("sec", "Sec").width(56.0).align(Align::End).sortable())
    .column(TableColumn::new("region", "Region").flex(0.8).min(90.0).sortable())
    .column(TableColumn::new("exit", "Closest exit").flex(1.0).min(120.0).sortable())
    .column(TableColumn::new("jumps", "Jumps").width(80.0).align(Align::End).sortable())
    .column(TableColumn::new("low", "Low amount").width(100.0).resizable(false))
    .column(TableColumn::new("done", "Done").width(64.0).resizable(false))
    .cell(move |s: &State, i, column| {
        let t = &s.sky_rows[i];
        let k = &ck;
        let phase = t.phase(s.now);
        let cell = match column {
            "state" => SkyCell::el(state_pill(k, phase)),
            "window" => window_cell(k, phase, t.start, t.end, s.now),
            "planet" if is_done(s, t.planet_id) => SkyCell::text(&t.planet).muted(),
            "planet" => SkyCell::text(&t.planet),
            "low" => SkyCell::el(mark_cell(s, k, t.planet_id, Mark::Low, &t.exit)),
            "done" => SkyCell::el(mark_cell(s, k, t.planet_id, Mark::Done, &t.exit)),
            "reagent" => SkyCell::text(t.reagent.label()).color(reagent_color(k, t.reagent)),
            "per_hour" => SkyCell::text(thousands(t.per_hour)).mono(),
            "capacity" => SkyCell::text(thousands(t.surplus_capacity)).mono().muted(),
            "sec" => SkyCell::text(format!("{:.1}", t.sec)).mono().color(space_color(k, t.space)),
            "region" => SkyCell::text(&t.region).muted(),
            "exit" => SkyCell::text(format!("{} › {}", hub_name(t.hub), t.exit_name)),
            "jumps" => SkyCell::el(route_card::jumps(
                s,
                k,
                format!("route-sky-{}", t.planet_id),
                t.exit_system_id,
                t.system_id,
                jumps_label(t.jumps),
                k.c.text_base,
            )),
            _ => SkyCell::text(""),
        };
        cell.build(k, row_tint(s, k, t.planet_id), column)
    })
    .on_sort(|s: &mut State, col, dir, _| sort_rows(s, col, dir))
    .on_select(|s: &mut State, id, _| s.sky_selected = planet_of(id))
    .on_open(|s: &mut State, id, tx| {
        let id = planet_of(id);
        if let Some(name) = s.sky_rows.iter().find(|t| Some(t.planet_id) == id).map(|t| t.system.clone()) {
            tx.copy(name.clone());
            s.flash = Some(format!("\"{name}\" copied to the clipboard"));
        }
    })
    .zebra(true)
    .build(s, k)
    .grow(1.0)
    .min_h(0.0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::loaded;
    use super::*;

    #[test]
    fn the_page_lists_the_skyhooks_in_reach_open_ones_first() {
        let s = loaded();
        assert!(!s.sky_rows.is_empty());
        assert_eq!(s.sky_rows.len(), s.reach.targets.len());
        let keys: Vec<_> = s.sky_rows.iter().map(|t| window_key(t, s.now)).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]));
        for phase in [Phase::Open, Phase::Soon] {
            assert!(s.sky_rows.iter().any(|t| t.phase(s.now) == phase), "the demo has {phase:?}");
        }
    }

    #[test]
    fn the_reagent_settings_filter_the_page_and_the_exits_counts() {
        let mut s = loaded();
        let all = s.sky_rows.len();
        s.skyhook_filter.superionic = false;
        recompute_skyhooks(&mut s);
        assert!(s.sky_rows.iter().all(|t| t.reagent == Reagent::Magmatic));
        assert!(s.sky_rows.len() < all);
        s.skyhook_filter.magmatic = false;
        recompute_skyhooks(&mut s);
        assert!(s.sky_rows.is_empty());
        assert!(s.all.iter().all(|x| skyhooks_near(&s, x).is_empty()));
    }

    #[test]
    fn the_exits_column_counts_the_skyhooks_in_range() {
        let mut s = loaded();
        let u = universe::universe();
        let range = s.skyhook_filter.jumps;
        let soon_minutes = s.skyhook_filter.soon_minutes.into();
        for sig in s.all.iter().filter(|x| x.space() != Space::Wormhole) {
            let near = u.within(sig.in_system_id, range);
            let n = s
                .raidable
                .iter()
                .filter(|r| r.end > s.now && r.start - s.now <= TimeDelta::minutes(soon_minutes))
                .filter(|r| near.iter().any(|(id, _)| *id == r.system_id))
                .count();
            let (open, soon) = skyhook_counts(&s, sig);
            assert_eq!(open + soon, n, "{}", sig.in_system_name);
        }
        sort(&mut s, 0, "skyhooks", SortDir::Descending);
        let counts: Vec<(usize, usize)> = s.pages[0].rows.iter().map(|r| skyhook_counts(&s, r)).collect();
        assert!(counts.windows(2).all(|w| w[0] >= w[1]), "most open first: {counts:?}");
        assert!(counts.iter().any(|c| c.0 > 0) && counts.iter().any(|c| c.1 > 0), "the demo has both: {counts:?}");
        // Without the soon ones, only the open ones count.
        s.skyhook_filter.soon_minutes = 0;
        assert!(s.all.iter().all(|x| skyhook_counts(&s, x).1 == 0));
        assert!(s.all.iter().all(|x| skyhooks_near(&s, x).iter().all(|n| n.is_open(s.now))));
        // Within 30 minutes: fewer soon than within 8 hours, none opening later.
        let soon = |s: &State| s.all.iter().map(|x| skyhook_counts(s, x).1).sum::<usize>();
        s.skyhook_filter.soon_minutes = 480;
        let later = soon(&s);
        s.skyhook_filter.soon_minutes = 30;
        assert!(soon(&s) < later, "{} < {later}", soon(&s));
        for x in &s.all {
            assert!(skyhooks_near(&s, x).iter().all(|n| n.is_open(s.now) || n.start - s.now <= TimeDelta::minutes(30)));
        }
    }

    #[test]
    fn the_hub_choice_lists_that_hubs_exits_only() {
        let mut s = loaded();
        let both = s.sky_rows.len();
        s.skyhook_filter.hubs = HubFilter::Turnur;
        recompute_skyhooks(&mut s);
        assert!(!s.sky_rows.is_empty() && s.sky_rows.len() < both);
        assert!(s.sky_rows.iter().all(|t| t.hub == Hub::Turnur));
        assert!(s.all.iter().filter(|x| x.hub() == Hub::Thera).any(|x| !skyhooks_near(&s, x).is_empty()), "Thera's column keeps its counts");
    }

    #[test]
    fn clicking_a_count_opens_its_card_and_clicking_again_closes_it() {
        let mut s = loaded();
        let ids: Vec<String> = s.all.iter().filter(|x| !skyhooks_near(&s, x).is_empty()).map(|x| x.id.clone()).take(2).collect();
        let [a, b] = [&ids[0], &ids[1]];
        s.poi_hint = Some(a.clone());
        toggle_hint(&mut s, a);
        assert_eq!((s.sky_hint.as_deref(), s.poi_hint.as_deref()), (Some(a.as_str()), None), "one card at a time");
        toggle_hint(&mut s, b);
        assert_eq!(s.sky_hint.as_deref(), Some(b.as_str()), "another count takes over");
        toggle_hint(&mut s, b);
        assert_eq!(s.sky_hint, None);
    }

    #[test]
    fn a_window_that_passes_leaves_the_list() {
        let mut s = loaded();
        let last = s.raidable.iter().map(|r| r.end).max().unwrap();
        s.now = last;
        recompute_skyhooks(&mut s);
        assert!(s.sky_rows.is_empty());
    }

    #[test]
    fn marked_rows_are_tinted() {
        let mut s = loaded();
        let k = Kit::neutral(true);
        let t = s.sky_rows[0].clone();
        assert!(row_tint(&s, &k, t.planet_id).is_none());
        toggle_mark(&mut s, t.planet_id, Mark::Low, &t.exit);
        let low = row_tint(&s, &k, t.planet_id).unwrap();
        toggle_mark(&mut s, t.planet_id, Mark::Done, &t.exit);
        let done = row_tint(&s, &k, t.planet_id).unwrap();
        assert_ne!(low, done, "Done shows over Low amount");
    }

    #[test]
    fn the_page_and_its_settings_are_kept() {
        let mut s = loaded();
        s.view = View::Skyhooks;
        s.skyhook_filter = SkyhookSettings { magmatic: false, superionic: true, jumps: 15, soon_minutes: 30, hubs: HubFilter::Thera };
        sort_rows(&mut s, "per_hour", SortDir::Descending);
        let saved = snapshot(&s);
        assert_eq!(saved.page, SKYHOOK_PAGE);
        let back = init_with(&saved);
        assert_eq!(back.view, View::Skyhooks);
        assert_eq!(back.skyhook_filter, s.skyhook_filter);
        assert_eq!(back.sky_sort, ("per_hour".to_string(), SortDir::Descending));
    }

    #[test]
    fn the_skyhooks_tab_lists_the_selected_connections_skyhooks() {
        let mut s = loaded();
        s.detail = DetailTab::Skyhooks;
        let id = s.pages[0].rows.iter().max_by_key(|r| skyhook_counts(&s, r)).unwrap().id.clone();
        select_connection(&mut s, &id);
        let sig = selected_signature(&s).unwrap().clone();
        let rows = exit_rows(&s);
        assert_eq!(rows.len(), skyhooks_near(&s, &sig).len());
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|n| n.jumps <= s.skyhook_filter.jumps));
        let phases: Vec<Phase> = rows.iter().map(|n| n.phase(s.now)).collect();
        assert!(phases.windows(2).all(|w| w[0] <= w[1]), "open first: {phases:?}");
        s.exit_sky_sort = ("per_hour".into(), SortDir::Descending);
        let units: Vec<u32> = exit_rows(&s).iter().map(|n| n.per_hour).collect();
        assert!(units.windows(2).all(|w| w[0] >= w[1]), "{units:?}");
        // The choice is kept between runs.
        assert_eq!(init_with(&snapshot(&s)).detail, DetailTab::Skyhooks);
        // No connection selected: nothing listed.
        s.pages[0].selected = None;
        assert!(exit_rows(&s).is_empty());
    }

    #[test]
    fn marks_last_as_long_as_their_wormhole() {
        let mut s = loaded();
        let t = s.sky_rows[0].clone();
        toggle_mark(&mut s, t.planet_id, Mark::Low, &t.exit);
        toggle_mark(&mut s, t.planet_id, Mark::Done, &t.exit);
        assert!(is_low(&s, t.planet_id) && is_done(&s, t.planet_id));
        // Kept between runs.
        let back = init_with(&snapshot(&s));
        assert_eq!(back.sky_marks.get(&t.planet_id), s.sky_marks.get(&t.planet_id));
        // A second click takes one off; the other stays.
        toggle_mark(&mut s, t.planet_id, Mark::Low, &t.exit);
        assert!(!is_low(&s, t.planet_id) && is_done(&s, t.planet_id));
        // Past the skyhook's window, the mark stays while the wormhole is up.
        let expires = s.all.iter().find(|x| x.id == t.exit).unwrap().expires_at;
        assert!(expires > t.end);
        s.now = t.end + TimeDelta::minutes(1);
        assert!(is_done(&s, t.planet_id));
        // The wormhole collapses (EVE-Scout drops it): the marks go.
        let list: Vec<_> = s.all.iter().filter(|x| x.id != t.exit).cloned().collect();
        let now = s.now;
        merge(&mut s, list, now);
        assert!(!is_done(&s, t.planet_id));
        assert!(saved_marks(&s).is_empty());
    }

    #[test]
    fn marks_go_when_their_wormhole_expires_and_reset_all_clears_them() {
        let mut s = loaded();
        let t = s.sky_rows[0].clone();
        toggle_mark(&mut s, t.planet_id, Mark::Done, &t.exit);
        toggle_mark(&mut s, t.planet_id, Mark::Done, &t.exit);
        assert!(s.sky_marks.is_empty(), "nothing left: no entry");
        toggle_mark(&mut s, t.planet_id, Mark::Low, &t.exit);
        let expires = s.all.iter().find(|x| x.id == t.exit).unwrap().expires_at;
        let now = s.now;
        s.now = expires;
        assert!(!is_low(&s, t.planet_id), "expired");
        s.now = now;
        assert!(!everything_is_default(&s));
        Reset::All.run(&mut s);
        assert!(s.sky_marks.is_empty());
    }

    #[test]
    fn numbers_get_thousands_separators() {
        assert_eq!(thousands(41), "41");
        assert_eq!(thousands(1110), "1,110");
        assert_eq!(thousands(970900), "970,900");
    }
}
