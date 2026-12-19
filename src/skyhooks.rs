//! Raidable Orbital Skyhooks: the ones ESI lists as vulnerable now or soon
//! (`/skyhooks/raidable`, public), with what their planet harvests (`data/universe.tsv`, from
//! the SDE), and the closest Thera or Turnur exit to each.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::api::{Hub, Signature, Space};
use crate::universe::{Reagent, Universe};

const RAIDABLE_URL: &str = "https://esi.evetech.net/skyhooks/raidable";
/// The ESI schema version this client reads.
const COMPATIBILITY_DATE: &str = "2026-11-19";

/// A skyhook whose surplus bay can be stolen from between `start` and `end` (two hours).
#[derive(Clone, Debug, PartialEq)]
pub struct Raidable {
    pub planet_id: u64,
    pub system_id: u64,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Response {
    skyhooks: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    planet_id: u64,
    solar_system_id: u64,
    theft_vulnerability: Window,
}

#[derive(Deserialize)]
struct Window {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

pub fn parse(json: &str) -> Result<Vec<Raidable>, String> {
    let r: Response = serde_json::from_str(json).map_err(|e| format!("unreadable skyhooks: {e}"))?;
    Ok(r.skyhooks
        .into_iter()
        .map(|x| Raidable {
            planet_id: x.planet_id,
            system_id: x.solar_system_id,
            start: x.theft_vulnerability.start,
            end: x.theft_vulnerability.end,
        })
        .collect())
}

pub fn fetch(client: &reqwest::blocking::Client) -> Result<Vec<Raidable>, String> {
    let r = client
        .get(RAIDABLE_URL)
        .header("X-Compatibility-Date", COMPATIBILITY_DATE)
        .send()
        .map_err(|e| format!("ESI: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("ESI answered {}", r.status()));
    }
    parse(&r.text().map_err(|e| format!("ESI: {e}"))?)
}

/// Which skyhooks to list: the reagents wanted, and how far from an exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter {
    pub magmatic: bool,
    pub superionic: bool,
    pub jumps: u32,
    /// The hub whose exits the list measures from; `None` for both. Every exit still gets its
    /// own skyhooks (`Reach::per_exit`).
    pub hub: Option<Hub>,
}

impl Filter {
    pub fn allows(self, r: Reagent) -> bool {
        match r {
            Reagent::Magmatic => self.magmatic,
            Reagent::Superionic => self.superionic,
        }
    }
}

/// A raidable skyhook within reach of an exit.
#[derive(Clone, Debug)]
pub struct Target {
    pub planet_id: u64,
    pub planet: String,
    pub system_id: u64,
    pub system: String,
    pub region: String,
    pub sec: f32,
    pub space: Space,
    pub reagent: Reagent,
    pub per_hour: u32,
    pub surplus_capacity: u32,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// The closest exit (its EVE-Scout signature id), its hub and system, and the gate jumps from it.
    pub exit: String,
    pub hub: Hub,
    pub exit_system_id: u64,
    pub exit_name: String,
    /// The exit system's region, and the wormhole's signature on the hub's side.
    pub exit_region: String,
    pub exit_sig: String,
    pub jumps: u32,
}

/// Where a skyhook's window stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Open,
    Soon,
}

impl Phase {
    /// The lists hold no passed window, so a window is open once it has started.
    pub fn of(start: DateTime<Utc>, now: DateTime<Utc>) -> Phase {
        if now >= start { Phase::Open } else { Phase::Soon }
    }
}

/// The windows' order: open ones closing soonest, then those to come opening soonest.
pub fn window_key(start: DateTime<Utc>, end: DateTime<Utc>, now: DateTime<Utc>) -> (Phase, DateTime<Utc>) {
    match Phase::of(start, now) {
        Phase::Open => (Phase::Open, end),
        Phase::Soon => (Phase::Soon, start),
    }
}

impl Target {
    pub fn is_open(&self, now: DateTime<Utc>) -> bool {
        self.phase(now) == Phase::Open
    }

    pub fn phase(&self, now: DateTime<Utc>) -> Phase {
        Phase::of(self.start, now)
    }
}

/// A raidable skyhook within range of one exit.
#[derive(Clone, Debug)]
pub struct Near {
    pub planet_id: u64,
    pub planet: String,
    pub system_id: u64,
    pub sec: f32,
    pub space: Space,
    pub reagent: Reagent,
    pub per_hour: u32,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    /// Gate jumps from the exit.
    pub jumps: u32,
}

impl Near {
    pub fn is_open(&self, now: DateTime<Utc>) -> bool {
        self.phase(now) == Phase::Open
    }

    pub fn phase(&self, now: DateTime<Utc>) -> Phase {
        Phase::of(self.start, now)
    }
}

/// What the skyhooks give the pages: the list, and per exit (signature id) those in reach,
/// closest first.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub targets: Vec<Target>,
    pub per_exit: HashMap<String, Vec<Near>>,
}

/// The skyhooks raidable now or later (not those whose window has passed), of the reagents
/// wanted, within `filter.jumps` gate jumps of a k-space exit; each with its closest exit.
pub fn reach(u: &Universe, raidable: &[Raidable], exits: &[Signature], filter: Filter, now: DateTime<Utc>) -> Reach {
    let wanted: Vec<(&Raidable, &crate::universe::Planet)> = raidable
        .iter()
        .filter(|r| r.end > now)
        .filter_map(|r| Some((r, u.planet(r.planet_id)?)))
        .filter(|(_, p)| filter.allows(p.reagent))
        .collect();
    let mut by_system: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, (r, _)) in wanted.iter().enumerate() {
        by_system.entry(r.system_id).or_default().push(i);
    }
    // For each skyhook, the closest exit: (jumps, exit index).
    let mut best: Vec<Option<(u32, usize)>> = vec![None; wanted.len()];
    let mut per_exit = HashMap::new();
    for (e, sig) in exits.iter().enumerate().filter(|(_, x)| x.space() != Space::Wormhole) {
        let mut near = Vec::new();
        let listed = filter.hub.is_none_or(|h| sig.hub() == h);
        for (system, d) in u.within(sig.in_system_id, filter.jumps) {
            for &i in by_system.get(&system).map(Vec::as_slice).unwrap_or(&[]) {
                if listed && best[i].is_none_or(|(b, _)| d < b) {
                    best[i] = Some((d, e));
                }
                let (r, p) = wanted[i];
                let Some(sys) = u.system(system) else { continue };
                near.push(Near {
                    planet_id: r.planet_id,
                    planet: u.planet_name(r.planet_id).unwrap_or_default(),
                    system_id: system,
                    sec: sys.display_sec(),
                    space: sys.space(),
                    reagent: p.reagent,
                    per_hour: p.per_hour,
                    start: r.start,
                    end: r.end,
                    jumps: d,
                });
            }
        }
        // `within` goes outward, so the list is already closest first.
        per_exit.insert(sig.id.clone(), near);
    }
    let targets = wanted
        .iter()
        .zip(best)
        .filter_map(|((r, p), best)| {
            let (jumps, e) = best?;
            let sys = u.system(r.system_id)?;
            let exit = &exits[e];
            Some(Target {
                planet_id: r.planet_id,
                planet: u.planet_name(r.planet_id)?,
                system_id: r.system_id,
                system: sys.name.clone(),
                region: sys.region.clone(),
                sec: sys.display_sec(),
                space: sys.space(),
                reagent: p.reagent,
                per_hour: p.per_hour,
                surplus_capacity: p.surplus_capacity,
                start: r.start,
                end: r.end,
                exit: exit.id.clone(),
                hub: exit.hub(),
                exit_system_id: exit.in_system_id,
                exit_name: exit.in_system_name.clone(),
                exit_region: u.system(exit.in_system_id).map_or_else(|| exit.in_region_name.clone(), |x| x.region.clone()),
                exit_sig: exit.out_signature.clone(),
                jumps,
            })
        })
        .collect();
    Reach { targets, per_exit }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::universe;

    fn fixture() -> Vec<Raidable> {
        parse(include_str!("../fixtures/skyhooks_raidable.json")).unwrap()
    }

    #[test]
    fn parses_the_raidable_list() {
        let list = fixture();
        assert!(list.len() > 100);
        assert!(list.iter().all(|r| r.end - r.start == chrono::TimeDelta::hours(2)), "two-hour windows");
        let u = universe();
        assert!(list.iter().all(|r| u.planet(r.planet_id).is_some_and(|p| p.system == r.system_id)), "every planet is known");
    }

    #[test]
    fn each_skyhook_takes_its_closest_exit_within_range() {
        let u = universe();
        let list = fixture();
        let exits = crate::api::parse(include_str!("../fixtures/signatures.json")).unwrap();
        let now = list.iter().map(|r| r.start).min().unwrap();
        let all = Filter { magmatic: true, superionic: true, jumps: 10, hub: None };
        let r = reach(u, &list, &exits, all, now);
        assert!(!r.targets.is_empty(), "some skyhooks are near the fixtures' exits");
        for t in &r.targets {
            assert!(t.jumps <= 10);
            let closest = exits
                .iter()
                .filter(|x| x.space() != Space::Wormhole)
                .filter_map(|x| u.distances(x.in_system_id).get(&t.system_id).copied())
                .min();
            assert_eq!(Some(t.jumps), closest, "{}", t.planet);
            assert_eq!(u.distances(t.exit_system_id)[&t.system_id], t.jumps);
        }
        assert!(r.per_exit.values().map(Vec::len).sum::<usize>() >= r.targets.len());
        for (id, near) in &r.per_exit {
            let exit = exits.iter().find(|x| &x.id == id).unwrap();
            assert!(near.windows(2).all(|w| w[0].jumps <= w[1].jumps), "closest first");
            for n in near {
                assert_eq!(u.distances(exit.in_system_id)[&n.system_id], n.jumps);
                assert!(r.targets.iter().any(|t| t.planet_id == n.planet_id && t.jumps <= n.jumps));
            }
        }
        // A filter on one reagent keeps that one only, and a shorter range fewer.
        let ice = reach(u, &list, &exits, Filter { magmatic: false, ..all }, now);
        assert!(ice.targets.iter().all(|t| t.reagent == Reagent::Superionic));
        assert!(ice.targets.len() < r.targets.len());
        let near = reach(u, &list, &exits, Filter { jumps: 4, ..all }, now);
        assert!(near.targets.iter().all(|t| t.jumps <= 4) && near.targets.len() <= r.targets.len());
        let none = reach(u, &list, &exits, Filter { magmatic: false, superionic: false, ..all }, now);
        assert!(none.targets.is_empty() && none.per_exit.values().all(Vec::is_empty));
    }

    #[test]
    fn one_hubs_list_measures_from_its_exits_only() {
        let u = universe();
        let list = fixture();
        let exits = crate::api::parse(include_str!("../fixtures/signatures.json")).unwrap();
        let now = list.iter().map(|r| r.start).min().unwrap();
        let both = Filter { magmatic: true, superionic: true, jumps: 10, hub: None };
        let all = reach(u, &list, &exits, both, now);
        let thera = reach(u, &list, &exits, Filter { hub: Some(Hub::Thera), ..both }, now);
        let turnur = reach(u, &list, &exits, Filter { hub: Some(Hub::Turnur), ..both }, now);
        assert!(thera.targets.iter().all(|t| t.hub == Hub::Thera) && !thera.targets.is_empty());
        assert!(turnur.targets.iter().all(|t| t.hub == Hub::Turnur) && !turnur.targets.is_empty());
        assert!(thera.targets.len() < all.targets.len() && turnur.targets.len() < all.targets.len());
        assert_eq!(thera.per_exit.len(), all.per_exit.len(), "every exit keeps its own skyhooks");
    }

    #[test]
    fn passed_windows_are_dropped() {
        let u = universe();
        let list = fixture();
        let exits = crate::api::parse(include_str!("../fixtures/signatures.json")).unwrap();
        let all = Filter { magmatic: true, superionic: true, jumps: 40, hub: None };
        let later = list.iter().map(|r| r.end).max().unwrap();
        assert!(reach(u, &list, &exits, all, later).targets.is_empty());
    }
}
