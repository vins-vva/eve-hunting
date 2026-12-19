//! User settings kept between runs: the window's place, the page shown, the filters, the
//! route target, the sorts, the splitter and the nav. Stored as JSON in
//! `%APPDATA%\eve-scouting\settings.json` (`$XDG_CONFIG_HOME` or `~/.config` elsewhere). A missing or unreadable file gives defaults.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::api::Hub;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub window: Option<WindowPlace>,
    /// Index of the page shown (0 Thera, 1 Turnur, 2 Points of interest, 3 Skyhooks).
    pub page: usize,
    /// The system a route is measured to (its name), or empty.
    pub target: String,
    pub high: bool,
    pub low: bool,
    pub null: bool,
    pub wormhole: bool,
    pub min_size: usize,
    pub only_new: bool,
    /// The hunting spots' security: 0 Null, 1 Null + Low, 2 All (`SpotSecurity::index`).
    pub spot_security: usize,
    /// Height of the hunting section under the splitter.
    pub bottom_h: f32,
    /// Height of the points of interest list above its splitter; `None` fits its rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poi_list_h: Option<f32>,
    pub nav_width: f32,
    pub nav_open: bool,
    /// Per page, the connections' and the spots' sort: (column, descending).
    pub sorts: Vec<PageSorts>,
    pub theme: ThemeChoice,
    /// What the hub pages show for the selected connection: its hunting spots or its skyhooks.
    pub detail: DetailTab,
    /// How long a connection that just appeared stays new, per hub.
    pub new_minutes: NewMinutes,
    /// The points of interest, in the order they were added.
    pub pois: Vec<Poi>,
    /// Which raidable skyhooks are listed.
    pub skyhooks: SkyhookSettings,
    /// The skyhooks page's sort: (column, descending).
    pub skyhook_sort: (String, bool),
    /// The watchlist: exits, and under each the skyhooks and hunting systems added, while the
    /// wormhole is up.
    pub watchlist: Vec<WatchExit>,
    /// The connections the user added before EVE-Scout listed them, until they expire.
    pub manual_connections: Vec<crate::api::Signature>,
}

/// An exit on the watchlist (its EVE-Scout signature id), and what was added under it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchExit {
    pub sig: String,
    /// Added itself (right-click on the exit), not only as the parent of what is under it.
    pub pinned: bool,
    pub skyhooks: Vec<WatchSkyhook>,
    pub spots: Vec<WatchSpot>,
    /// The points of interest in range that were removed from under it (system ids).
    pub hidden_pois: Vec<u64>,
}

/// A skyhook under a watched exit: its planet, system and the gate jumps from the exit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchSkyhook {
    pub planet: u64,
    pub name: String,
    pub system: u64,
    pub jumps: u32,
}

/// A hunting system under a watched exit, and the gate jumps from the exit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WatchSpot {
    pub system: u64,
    pub name: String,
    pub jumps: u32,
}

/// Which raidable skyhooks are listed: the reagents, and how many gate jumps from an exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkyhookSettings {
    pub magmatic: bool,
    pub superionic: bool,
    pub jumps: u32,
    /// The connections' Skyhooks column also counts, in parentheses, those opening within this
    /// many minutes (one of `SKYHOOK_SOON`; 0 for none).
    pub soon_minutes: u32,
    /// The exits the skyhooks page measures from.
    pub hubs: HubFilter,
}

/// What the hub pages list for the selected connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DetailTab {
    #[default]
    Spots,
    Skyhooks,
}

impl DetailTab {
    /// In the order the UI lists them.
    pub const ALL: [DetailTab; 2] = [DetailTab::Spots, DetailTab::Skyhooks];

    pub fn label(self) -> &'static str {
        match self {
            DetailTab::Spots => "Hunting spots",
            DetailTab::Skyhooks => "Skyhooks",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The choices for "opening soon", in minutes, as the settings list them. 0 is Off.
pub const SKYHOOK_SOON: [u32; 6] = [0, 30, 60, 120, 240, 480];

/// Which hub's exits count: Thera's, Turnur's or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HubFilter {
    #[default]
    Both,
    Thera,
    Turnur,
}

impl HubFilter {
    /// In the order the UI lists them.
    pub const ALL: [HubFilter; 3] = [HubFilter::Thera, HubFilter::Turnur, HubFilter::Both];

    pub fn label(self) -> &'static str {
        match self {
            HubFilter::Both => "Both",
            HubFilter::Thera => "Thera",
            HubFilter::Turnur => "Turnur",
        }
    }

    pub fn allows(self, hub: Hub) -> bool {
        match self {
            HubFilter::Both => true,
            HubFilter::Thera => hub == Hub::Thera,
            HubFilter::Turnur => hub == Hub::Turnur,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&x| x == self).unwrap_or(0)
    }
}

/// The choices for the skyhooks' range, in gate jumps from an exit.
pub const SKYHOOK_JUMPS: [u32; 4] = [5, 10, 15, 20];

impl Default for SkyhookSettings {
    fn default() -> Self {
        SkyhookSettings { magmatic: true, superionic: true, jumps: 10, soon_minutes: 120, hubs: HubFilter::Both }
    }
}

impl SkyhookSettings {
    /// A range that isn't one of the choices back to its default.
    pub fn checked(self) -> Self {
        let d = SkyhookSettings::default();
        let jumps = if SKYHOOK_JUMPS.contains(&self.jumps) { self.jumps } else { d.jumps };
        let soon_minutes = if SKYHOOK_SOON.contains(&self.soon_minutes) { self.soon_minutes } else { d.soon_minutes };
        SkyhookSettings { jumps, soon_minutes, ..self }
    }
}

/// A system worth watching: the connections within `jumps` gate jumps of it are listed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Poi {
    /// The system's name.
    pub system: String,
    #[serde(default)]
    pub kind: Option<PoiKind>,
    /// A note of the user's ("Goons' staging", "cheap ammo"); empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    pub jumps: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PoiKind {
    EnemyStaging,
    Trading,
    Other,
}

impl PoiKind {
    /// In the order the UI lists them.
    pub const ALL: [PoiKind; 3] = [PoiKind::EnemyStaging, PoiKind::Trading, PoiKind::Other];

    pub fn label(self) -> &'static str {
        match self {
            PoiKind::EnemyStaging => "Enemy staging",
            PoiKind::Trading => "Trading system",
            PoiKind::Other => "Other",
        }
    }
}

/// The points of interest a first launch starts with: Jita.
pub fn default_pois() -> Vec<Poi> {
    vec![Poi { system: "Jita".into(), kind: Some(PoiKind::Trading), comment: String::new(), jumps: 10 }]
}

/// The choices for how long a new connection stays new, in minutes, as the settings list them.
/// 0 is Off: the hub's connections are never marked new.
pub const NEW_MINUTES: [u32; 6] = [0, 10, 15, 30, 60, 120];

/// How long a connection that just appeared stays new, in minutes, for each hub (each one of
/// `NEW_MINUTES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewMinutes {
    pub thera: u32,
    pub turnur: u32,
}

impl Default for NewMinutes {
    fn default() -> Self {
        NewMinutes { thera: 30, turnur: 30 }
    }
}

impl NewMinutes {
    pub fn get(&self, hub: Hub) -> u32 {
        match hub {
            Hub::Thera => self.thera,
            Hub::Turnur => self.turnur,
        }
    }

    pub fn set(&mut self, hub: Hub, minutes: u32) {
        match hub {
            Hub::Thera => self.thera = minutes,
            Hub::Turnur => self.turnur = minutes,
        }
    }

    /// Any value that isn't one of the choices back to its default.
    pub fn checked(self) -> Self {
        let d = NewMinutes::default();
        let ok = |m: u32, d: u32| if NEW_MINUTES.contains(&m) { m } else { d };
        NewMinutes { thera: ok(self.thera, d.thera), turnur: ok(self.turnur, d.turnur) }
    }
}

/// "Off", "10 min", "1 h".
pub fn new_minutes_label(minutes: u32) -> String {
    if minutes == 0 {
        "Off".into()
    } else if minutes.is_multiple_of(60) {
        format!("{} h", minutes / 60)
    } else {
        format!("{minutes} min")
    }
}

/// The app's appearance: the system's, or always light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    /// In the order the settings list them.
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "System",
            ThemeChoice::Light => "Light",
            ThemeChoice::Dark => "Dark",
        }
    }

    /// Whether to draw dark, given what the system uses.
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            ThemeChoice::System => system_dark,
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&x| x == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> ThemeChoice {
        Self::ALL.get(i).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSorts {
    pub connections: (String, bool),
    pub spots: (String, bool),
}

/// The window's place in physical desktop pixels, as `WindowPlacement` reports it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl WindowPlace {
    /// A place worth reopening at: a real size, and not Windows' minimized sentinel position
    /// (-32000, -32000).
    pub fn is_usable(&self) -> bool {
        self.width >= 200 && self.height >= 200 && self.x > -20000 && self.y > -20000
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            window: None,
            page: 0,
            target: String::new(),
            high: true,
            low: true,
            null: true,
            wormhole: true,
            min_size: 0,
            only_new: false,
            spot_security: 1,
            bottom_h: 360.0,
            poi_list_h: None,
            nav_width: 180.0,
            nav_open: true,
            sorts: Vec::new(),
            theme: ThemeChoice::System,
            detail: DetailTab::Spots,
            new_minutes: NewMinutes::default(),
            pois: default_pois(),
            skyhooks: SkyhookSettings::default(),
            skyhook_sort: ("window".into(), false),
            watchlist: Vec::new(),
            manual_connections: Vec::new(),
        }
    }
}

fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("eve-scouting")
}

pub fn path() -> PathBuf {
    dir().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Writes the settings, through a temporary file so a crash mid-write never leaves a broken one.
pub fn save(s: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let tmp = dir().join("settings.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).map_err(std::io::Error::other)?)?;
    std::fs::rename(tmp, path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_json() {
        let s = Settings {
            window: Some(WindowPlace { x: 100, y: 50, width: 1360, height: 880, maximized: false }),
            page: 1,
            target: "Amarr".into(),
            null: false,
            min_size: 3,
            sorts: vec![PageSorts { connections: ("best".into(), true), spots: ("jumps".into(), false) }],
            ..Settings::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s: Settings = serde_json::from_str(r#"{"page": 1}"#).unwrap();
        assert_eq!(s.page, 1);
        assert!(s.high && s.nav_open);
        assert_eq!(s.bottom_h, Settings::default().bottom_h);
    }

    #[test]
    fn jita_is_the_first_point_of_interest_and_an_empty_list_stays_empty() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.pois, default_pois());
        assert_eq!(s.pois[0].system, "Jita");
        let s: Settings = serde_json::from_str(r#"{"pois": []}"#).unwrap();
        assert!(s.pois.is_empty(), "removing Jita sticks");
        let s: Settings = serde_json::from_str(r#"{"pois": [{"system": "Amarr", "jumps": 5}]}"#).unwrap();
        assert_eq!(s.pois[0].kind, None, "the type is optional");
        assert_eq!(s.pois[0].comment, "", "so is the comment");
        let poi = Poi { system: "1DQ1-A".into(), kind: Some(PoiKind::EnemyStaging), comment: "Goons".into(), jumps: 3 };
        let json = serde_json::to_string(&poi).unwrap();
        assert!(json.contains(r#""kind":"enemy-staging""#) && json.contains(r#""comment":"Goons""#), "{json}");
        assert_eq!(serde_json::from_str::<Poi>(&json).unwrap(), poi);
    }

    #[test]
    fn skyhook_settings_default_to_both_reagents_within_ten_jumps() {
        let s: Settings = serde_json::from_str(r#"{"skyhooks": {"superionic": false}}"#).unwrap();
        assert_eq!(s.skyhooks, SkyhookSettings { superionic: false, ..SkyhookSettings::default() });
        assert_eq!((s.skyhooks.soon_minutes, s.skyhooks.hubs), (120, HubFilter::Both));
        let s: Settings = serde_json::from_str(r#"{"skyhooks": {"soon_minutes": 45, "hubs": "turnur"}}"#).unwrap();
        assert_eq!(s.skyhooks.checked().soon_minutes, 120, "not a choice: back to 2 h");
        assert_eq!(s.skyhooks.hubs, HubFilter::Turnur);
        assert!(HubFilter::Turnur.allows(Hub::Turnur) && !HubFilter::Turnur.allows(Hub::Thera) && HubFilter::Both.allows(Hub::Thera));
        assert_eq!(SkyhookSettings { jumps: 7, ..SkyhookSettings::default() }.checked().jumps, 10);
        assert_eq!(SkyhookSettings { jumps: 20, ..SkyhookSettings::default() }.checked().jumps, 20);
    }

    #[test]
    fn the_theme_is_stored_by_name() {
        let s = Settings { theme: ThemeChoice::Dark, ..Settings::default() };
        assert!(serde_json::to_string(&s).unwrap().contains(r#""theme":"dark""#));
        assert!(ThemeChoice::System.is_dark(true) && !ThemeChoice::System.is_dark(false));
        assert!(ThemeChoice::Dark.is_dark(false) && !ThemeChoice::Light.is_dark(true));
    }

    #[test]
    fn minimized_or_tiny_places_are_ignored() {
        let place = |x, y, width, height| WindowPlace { x, y, width, height, maximized: false };
        assert!(place(10, 10, 1360, 880).is_usable());
        assert!(!place(-32000, -32000, 1360, 880).is_usable());
        assert!(!place(10, 10, 0, 0).is_usable());
    }
}
