//! Connections the user adds: a wormhole just scanned from Thera or Turnur, before EVE-Scout
//! lists it. They show on the hub pages among EVE-Scout's, marked MINE, and are saved until
//! their wormhole would have expired.
//!
//! They are kept apart from EVE-Scout's list, which never overwrites them. Once EVE-Scout lists
//! the same connection (same hub and exit system, and the hub's sig when one was typed), its
//! row takes the place of the user's: the watchlist and the selection follow it, and it isn't
//! marked NEW, since the user knew of it first.

use super::*;

/// The ids of the user's connections start with this; EVE-Scout's are numbers.
pub const ID_PREFIX: &str = "mine-";

/// The sizes offered: EVE-Scout's names, and the labels shown.
const SIZES: [(&str, &str); 5] = [("small", "Small"), ("medium", "Medium"), ("large", "Large"), ("xlarge", "XL"), ("capital", "Capital")];
const SIZE_LABELS: [&str; 5] = ["Small", "Medium", "Large", "XL", "Capital"];

/// What the wormhole's info says of its life, and the minutes that leaves it.
const LIVES: [(&str, i64); 2] = [("Fresh", 16 * 60), ("End of life", 4 * 60)];
const LIFE_LABELS: [&str; 2] = ["Fresh (about 16 h)", "End of life (under 4 h)"];

/// The add dialog's fields.
#[derive(Default)]
pub struct ConnForm {
    pub open: bool,
    pub search: SystemSearch,
    pub pick: Option<u64>,
    /// Index into `HUBS`.
    pub hub: usize,
    pub hub_sig: TextEdit,
    pub exit_sig: TextEdit,
    /// Index into `SIZES`.
    pub size: usize,
    /// Index into `LIVES`.
    pub life: usize,
    /// The user's connection being edited (its id), or `None` for a new one.
    pub editing: Option<String>,
    /// The life it was opened with: its expiry only changes when another is chosen.
    pub life_at_open: usize,
}

pub fn is_mine(sig: &Signature) -> bool {
    sig.id.starts_with(ID_PREFIX)
}

/// "Add connection": the dialog, on the page's hub.
pub fn open_add(s: &mut State) {
    let mut search = SystemSearch::default();
    search.edit.focused = true;
    s.conn = ConnForm { open: true, search, hub: s.current, size: 2, ..ConnForm::default() };
}

/// Right-click › "Edit my connection…": the dialog, filled with it.
pub fn open_edit(s: &mut State, id: &str) {
    let Some(m) = s.manual.iter().find(|m| m.id == id) else { return };
    let life = if m.expires_at - s.now <= TimeDelta::minutes(LIVES[1].1) { 1 } else { 0 };
    s.conn = ConnForm {
        open: true,
        search: SystemSearch::new(m.in_system_name.clone()),
        pick: Some(m.in_system_id),
        hub: HUBS.iter().position(|&h| h == m.hub()).unwrap_or(0),
        hub_sig: TextEdit::new(m.out_signature.clone()),
        exit_sig: TextEdit::new(m.in_signature.clone()),
        size: SIZES.iter().position(|(x, _)| *x == m.max_ship_size).unwrap_or(2),
        life,
        editing: Some(id.to_string()),
        life_at_open: life,
    };
    s.conn.hub_sig.focused = true;
}

pub fn close(s: &mut State) {
    s.conn.open = false;
    s.conn.search.open = false;
}

/// "ABC-123", from "abc123" or " abc-123 ".
fn sig_text(t: &str) -> String {
    let t: String = t.trim().to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if t.len() > 3 { format!("{}-{}", &t[..3], &t[3..]) } else { t }
}

/// Whether EVE-Scout's `theirs` is the connection `mine` describes: same hub, same exit system,
/// and, when the user typed the hub's sig (or its first letters), the same sig.
pub fn same(mine: &Signature, theirs: &Signature) -> bool {
    let plain = |x: &str| x.replace('-', "").to_uppercase();
    mine.hub() == theirs.hub()
        && mine.in_system_id == theirs.in_system_id
        && plain(&theirs.out_signature).starts_with(&plain(&mine.out_signature))
}

/// The dialog's "Add" or "Save": the connection joins the page, or is changed in place
/// (replacing one of the user's to the same system through the same hub), unless EVE-Scout
/// lists it already.
pub fn submit(s: &mut State) {
    let Some(id) = s.conn.pick else { return };
    let Some(sys) = universe::universe().system(id) else { return };
    let hub = HUBS[s.conn.hub];
    let now = s.now;
    let old = s.conn.editing.as_ref().and_then(|e| s.manual.iter().find(|m| &m.id == e)).cloned();
    // Editing keeps the connection's id (so the watchlist keeps it), its age, and its expiry
    // unless another life is chosen.
    let expires = match &old {
        Some(m) if s.conn.life == s.conn.life_at_open => m.expires_at,
        _ => now + TimeDelta::minutes(LIVES[s.conn.life].1),
    };
    let sig = Signature {
        id: old.as_ref().map_or_else(|| format!("{ID_PREFIX}{}", now.timestamp_millis()), |m| m.id.clone()),
        created_at: old.as_ref().map_or(now, |m| m.created_at),
        expires_at: expires,
        wh_type: String::new(),
        max_ship_size: SIZES[s.conn.size].0.to_string(),
        out_system_name: hub_name(hub).to_string(),
        out_signature: sig_text(&s.conn.hub_sig.text),
        in_system_id: id,
        in_system_name: sys.name.clone(),
        in_system_class: match sys.space() {
            Space::High => "hs",
            Space::Low => "ls",
            Space::Null => "ns",
            Space::Wormhole => "c",
        }
        .to_string(),
        in_region_name: sys.region.clone(),
        in_signature: sig_text(&s.conn.exit_sig.text),
    };
    let editing = s.conn.editing.is_some();
    close(s);
    if let Some(theirs) = s.all.iter().find(|x| !is_mine(x) && same(&sig, x)).map(|x| (x.id.clone(), x.in_system_name.clone())) {
        // EVE-Scout has it: an edited one gives way to it, as on a refresh.
        if editing {
            s.manual.retain(|m| m.id != sig.id);
            hand_over(s, &sig.id, &theirs.0);
            rebuild(s);
            watchlist::sync(s);
        }
        s.flash = Some(format!("EVE-Scout lists {} › {} already", hub_name(hub), theirs.1));
        return;
    }
    let new_id = sig.id.clone();
    // In place when edited; another of the user's to the same system through the same hub goes.
    let at = s.manual.iter().position(|m| m.id == new_id);
    s.manual.retain(|m| m.id == new_id || !(m.hub() == hub && m.in_system_id == id));
    match at.and_then(|_| s.manual.iter().position(|m| m.id == new_id)) {
        Some(i) => s.manual[i] = sig,
        None => s.manual.push(sig),
    }
    rebuild(s);
    watchlist::sync(s);
    // Shown and selected on its hub's page.
    if let Some(i) = s.pages.iter().position(|p| p.hub == hub) {
        s.current = i;
        s.view = View::Hub;
        if s.pages[i].rows.iter().any(|r| r.id == new_id) {
            s.pages[i].table.select(new_id.clone());
            select_connection(s, &new_id);
        }
    }
    s.flash = Some(if editing {
        format!("{} › {} saved", hub_name(hub), sys.name)
    } else {
        format!("{} › {} added: it gives way to EVE-Scout's once listed", hub_name(hub), sys.name)
    });
}

/// Right-click › "Remove my connection".
pub fn remove(s: &mut State, id: &str) {
    s.manual.retain(|m| m.id != id);
    rebuild(s);
    watchlist::sync(s);
}

/// The connections: EVE-Scout's, then the user's; everything computed from them, again.
pub fn rebuild(s: &mut State) {
    s.all.retain(|x| !is_mine(x));
    s.all.extend(s.manual.iter().cloned());
    recompute_hunts(s);
    recompute_skyhooks(s);
}

/// Drops the user's connections that have expired; whether any did.
pub fn expire(s: &mut State) -> bool {
    let now = s.now;
    let before = s.manual.len();
    s.manual.retain(|m| m.expires_at > now);
    before != s.manual.len()
}

/// EVE-Scout's new list: the user's connections it now lists give way to its own (returned as
/// pairs of ids: the user's, EVE-Scout's), and expired ones go. The others stay.
pub fn reconcile(s: &mut State, list: &[Signature], now: DateTime<Utc>) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    s.manual.retain(|m| {
        if m.expires_at <= now {
            return false;
        }
        match list.iter().find(|x| same(m, x)) {
            Some(x) => {
                pairs.push((m.id.clone(), x.id.clone()));
                false
            }
            None => true,
        }
    });
    pairs
}

/// What followed the user's connection now follows EVE-Scout's: the watchlist, and the
/// selection.
pub fn hand_over(s: &mut State, mine: &str, theirs: &str) {
    if let Some(i) = s.watch.iter().position(|w| w.sig == mine) {
        let entry = s.watch.remove(i);
        match s.watch.iter_mut().find(|w| w.sig == theirs) {
            Some(w) => {
                w.pinned |= entry.pinned;
                w.skyhooks.extend(entry.skyhooks.into_iter().filter(|k| !w.skyhooks.iter().any(|x| x.planet == k.planet)).collect::<Vec<_>>());
                w.spots.extend(entry.spots.into_iter().filter(|k| !w.spots.iter().any(|x| x.system == k.system)).collect::<Vec<_>>());
                w.hidden_pois.extend(entry.hidden_pois);
            }
            None => s.watch.insert(i, settings::WatchExit { sig: theirs.to_string(), ..entry }),
        }
    }
    for p in &mut s.pages {
        if p.selected.as_deref() == Some(mine) {
            p.selected = Some(theirs.to_string());
            p.table.select(theirs.to_string());
        }
    }
}

/// The add dialog: hub, exit system, sigs, size and life.
pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.conn.open {
        return;
    }
    let line = |title: &str, hint: &str, control: El| {
        col()
            .w_full()
            .gap(6.0)
            .py(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(text(title.to_string()).font(k.ty.ui_medium).color(k.c.text_base))
                    .child(text(hint.to_string()).font(k.ty.small).color(k.c.text_muted).truncate().shrink().min_w(0.0)),
            )
            .child(control)
    };
    let hub_labels = HUBS.map(hub_name);
    let hub = SegmentedControl::new(&hub_labels, Some(s.conn.hub))
        .label("Hub")
        .fit()
        .on_pick(|s: &mut State, i, _| s.conn.hub = i)
        .build(k)
        .key("conn-hub");
    let sig_input = |edit: &TextEdit, placeholder: &str, label: &str, key: &str, field: fn(&mut State) -> &mut TextEdit| {
        TextInput::new(edit)
            .placeholder(placeholder)
            .label(label)
            .width(Some(140.0))
            .on_edit(field)
            .on_submit(|s: &mut State, _| submit(s))
            .build(k)
            .key(key.to_string())
    };
    let hub_name_now = hub_name(HUBS[s.conn.hub]);
    let sigs = row()
        .gap(16.0)
        .center_y()
        .child(
            col().gap(4.0).child(text(format!("{hub_name_now} sig")).font(k.ty.small).color(k.c.text_muted)).child(sig_input(
                &s.conn.hub_sig,
                "ABC-123",
                "Hub sig",
                "conn-hub-sig",
                |s| &mut s.conn.hub_sig,
            )),
        )
        .child(
            col().gap(4.0).child(text("Exit sig").font(k.ty.small).color(k.c.text_muted)).child(sig_input(
                &s.conn.exit_sig,
                "XYZ-789",
                "Exit sig",
                "conn-exit-sig",
                |s| &mut s.conn.exit_sig,
            )),
        );
    let size = SegmentedControl::new(&SIZE_LABELS, Some(s.conn.size))
        .label("Max size")
        .fit()
        .on_pick(|s: &mut State, i, _| s.conn.size = i)
        .build(k)
        .key("conn-size");
    let life = SegmentedControl::new(&LIFE_LABELS, Some(s.conn.life))
        .label("Life")
        .fit()
        .on_pick(|s: &mut State, i, _| s.conn.life = i)
        .build(k)
        .key("conn-life");
    let editing = s.conn.editing.is_some();
    let buttons = row()
        .w_full()
        .gap(8.0)
        .pt(10.0)
        .center_y()
        .child(if editing && s.conn.life != s.conn.life_at_open {
            text("Its expiry restarts from now").font(k.ty.small).color(k.c.text_muted)
        } else {
            el()
        })
        .child(el().grow(1.0))
        .child(Button::new("Cancel").variant(ButtonVariant::Neutral).on_press(close).build(k).key("conn-cancel"))
        .child(
            Button::new(if editing { "Save" } else { "Add" })
                .variant(ButtonVariant::Submit)
                .disabled(s.conn.pick.is_none())
                .on_press(submit)
                .build(k)
                .key("conn-submit"),
        );
    let body = col()
        .key("conn-dialog-body")
        .w_full()
        .px(16.0)
        .pb(16.0)
        .child(line("Hub", "", hub))
        .child(line("Exit system", "where the wormhole leads: type three letters", system_field(s, k, Field::Conn, "Search a system…").w_full()))
        .child(line("Signatures", "optional: the hub's sig lets EVE-Scout's listing be matched exactly", sigs))
        .child(line("Max size", "", size))
        .child(line("Life", "as the wormhole's info says", life))
        .child(buttons);
    Dialog::new("conn-dialog", if editing { "Edit my connection" } else { "Add a connection" })
        .open(true)
        .width(520.0)
        .fit()
        .on_close(close)
        .child(body)
        .build(k, layer);
}

#[cfg(test)]
mod tests {
    use super::super::tests::loaded;
    use super::*;

    /// Adds, through the dialog, a connection to `system` from the first page's hub.
    fn add(s: &mut State, system: &str, hub_sig: &str) -> String {
        open_add(s);
        s.current = 0;
        s.conn.hub = 0;
        s.conn.pick = universe::universe().find(system);
        s.conn.hub_sig = TextEdit::new(hub_sig);
        submit(s);
        s.manual.last().map(|m| m.id.clone()).unwrap_or_default()
    }

    /// A k-space system no Thera connection leads to in the demo.
    fn unlisted(s: &State) -> &'static str {
        ["Amarr", "Dodixie", "Rens", "Hek", "Tama"]
            .into_iter()
            .find(|n| {
                let id = universe::universe().find(n).unwrap();
                !s.all.iter().any(|x| x.in_system_id == id)
            })
            .unwrap()
    }

    #[test]
    fn an_added_connection_shows_on_its_page_and_is_kept() {
        let mut s = loaded();
        let name = unlisted(&s);
        let id = add(&mut s, name, "abc123");
        assert!(id.starts_with(ID_PREFIX));
        let row = s.pages[0].rows.iter().find(|r| r.id == id).expect("listed on the Thera page");
        assert_eq!(row.out_signature, "ABC-123");
        assert_eq!(row.in_system_name, name);
        assert_eq!(s.pages[0].selected.as_deref(), Some(id.as_str()));
        let back = init_with(&snapshot(&s));
        assert_eq!(back.manual.len(), 1);
        assert!(back.all.iter().any(|x| x.id == id), "listed before EVE-Scout's list comes");
    }

    #[test]
    fn eve_scouts_refresh_keeps_mine_until_it_lists_the_same_connection() {
        let mut s = loaded();
        let name = unlisted(&s);
        let mine = add(&mut s, name, "ABC");
        watchlist::add_exit(&mut s, &mine);
        // A refresh without it: mine stays, once.
        let list: Vec<Signature> = s.all.iter().filter(|x| !is_mine(x)).cloned().collect();
        let now = s.now;
        merge(&mut s, list.clone(), now);
        assert_eq!(s.all.iter().filter(|x| x.id == mine).count(), 1);
        // EVE-Scout lists another sig to that system: a different wormhole, mine stays.
        let mut other = list[0].clone();
        other.id = "999001".into();
        other.out_system_name = "Thera".into();
        other.out_signature = "XYZ-111".into();
        other.in_system_id = universe::universe().find(name).unwrap();
        other.in_system_name = name.to_string();
        let mut with_other = list.clone();
        with_other.push(other.clone());
        merge(&mut s, with_other.clone(), now);
        assert!(s.all.iter().any(|x| x.id == mine));
        // EVE-Scout lists it: its row replaces mine, not NEW, the watchlist follows.
        let mut theirs = other.clone();
        theirs.id = "999002".into();
        theirs.out_signature = "ABC-456".into();
        let mut with_it = with_other;
        with_it.push(theirs.clone());
        merge(&mut s, with_it, now);
        assert!(!s.all.iter().any(|x| x.id == mine));
        assert!(s.manual.is_empty());
        assert!(!is_new(&s, s.all.iter().find(|x| x.id == theirs.id).unwrap()), "known first: not NEW");
        assert!(s.watch.iter().any(|w| w.sig == theirs.id && w.pinned));
        assert!(!s.watch.iter().any(|w| w.sig == mine));
    }

    #[test]
    fn a_connection_eve_scout_lists_already_isnt_added_and_mine_expire() {
        let mut s = loaded();
        let listed = s.pages[0].rows[0].clone();
        add(&mut s, &listed.in_system_name, &listed.out_signature);
        assert!(s.manual.is_empty(), "EVE-Scout has it");
        let name = unlisted(&s);
        add(&mut s, name, "");
        assert_eq!(s.manual.len(), 1);
        s.now += TimeDelta::hours(17);
        assert!(expire(&mut s));
        assert!(s.manual.is_empty());
    }

    #[test]
    fn editing_changes_it_in_place_and_keeps_its_expiry_unless_its_life_changes() {
        let mut s = loaded();
        let name = unlisted(&s);
        let id = add(&mut s, name, "");
        watchlist::add_exit(&mut s, &id);
        let expires = s.manual[0].expires_at;
        s.now += TimeDelta::minutes(30);
        open_edit(&mut s, &id);
        assert_eq!(s.conn.editing.as_deref(), Some(id.as_str()));
        s.conn.hub_sig = TextEdit::new("kxt114");
        s.conn.size = 4;
        submit(&mut s);
        assert_eq!(s.manual.len(), 1);
        let m = &s.manual[0];
        assert_eq!((m.id.as_str(), m.out_signature.as_str(), m.max_ship_size.as_str()), (id.as_str(), "KXT-114", "capital"));
        assert_eq!(m.expires_at, expires, "same life: same expiry");
        assert!(s.watch.iter().any(|w| w.sig == id), "the watchlist keeps it");
        open_edit(&mut s, &id);
        s.conn.life = 1;
        submit(&mut s);
        assert_eq!(s.manual[0].expires_at, s.now + TimeDelta::hours(4), "end of life: 4 h from now");
    }

    #[test]
    fn sigs_are_written_as_the_game_shows_them() {
        assert_eq!(sig_text(" abc123 "), "ABC-123");
        assert_eq!(sig_text("abc-1"), "ABC-1");
        assert_eq!(sig_text("ab"), "AB");
    }
}
