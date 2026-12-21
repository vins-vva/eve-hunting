# Eve Hunting

A native desktop companion for EVE Online hunters, written in Rust with the
[Rune](https://github.com/anomalyco/rune) UI framework.

It tracks the **Thera** and **Turnur** wormhole connections published by
[EVE-Scout](https://www.eve-scout.com/) in real time, and for every k-space exit lists the
systems within **10 jumps** that had the most NPC kills in the last hour, so you can see
where the ratters are before you jump.

![Thera connections and the hunting spots around the selected exit](shots/thera-dark.png)

## Features

- **One page per hub** (Thera, Turnur) in a left nav, each keeping its own selection and sort.
- **Live connections**: refreshed every minute from EVE-Scout. New ones are marked `NEW` for
  30 minutes (10 minutes to 2 hours, or Off, for each hub, in the settings' Notifications tab), counted in the nav, in the window title and, on Windows, in a red bubble on the taskbar button.
- **Hunting spots**: for the selected exit, every system within 10 stargate jumps with NPC
  kills in the last hour, with its distance, jumps, ship and pod kills. Choose Null, Null + Low
  or All. The connections table shows each exit's best spot and the NPC kills in range, both
  sortable.
- **Route to a system**: type three letters of any k-space system and pick it from the list
  (arrows and Enter work too). Both pages gain a *Jumps to …* column, the gate jumps from each
  exit to that system, and sort by it, closest first. Clear the field to drop it.
- **Points of interest**: a third page lists the systems you watch (an enemy staging, a trade
  hub, anything else), each with an optional type and comment, and a number of jumps. Jita is there to start
  with. Each shows how many Thera and Turnur exits are within its jumps and the closest one;
  hover one to list those connections, click it to keep them listed. The green **+ Add point of interest**
  button at the page's top right opens a dialog (the same three-letter search, type, comment, jumps); each row
  has **Edit** and **Remove**, and − and + change its jumps directly.
  On the Thera and Turnur pages, a **POI** column shows a pin on every exit within range of a
  point of interest (red for an enemy staging, green for trading, blue for other, with how many
  when several); click it for each one's type, jumps and comment. A click elsewhere, Esc or the
  card's ✕ closes it.
- **Raidable skyhooks**: a fourth page lists the Orbital Skyhooks whose surplus bay ESI says can
  be stolen from now or within two hours, within 10 jumps of a Thera or Turnur exit (5 to 20 in
  the settings' Skyhooks tab). Each shows its window (*closes in 52m*, *opens in 1h 18m*), its
  planet, its reagent (Magmatic Gas above lava planets, Superionic Ice above ice planets, either
  or both in the settings), the units it harvests per hour and what its surplus bay holds at most,
  and the closest exit (its system, region and hub-side sig) with the gate jumps from it; Thera,
  Turnur or Both picks the exits it measures from (with Both, a Hub column says which). On the Thera and Turnur pages, a **Skyhooks**
  column counts the raidable skyhooks within range of each exit: those open now, then in
  parentheses those opening soon (within 30 min to 8 h, 2 h by default, or Off, in the settings;
  ESI lists skyhooks about two hours ahead). Click it for a
  card listing each one with its reagent, units per hour, window and jumps.
  Under the connections, the **Hunting spots / Skyhooks** switch lists either the selected
  exit's hunting spots or its raidable skyhooks (window, planet, reagent, units per hour, jumps).
- **Your own connections**: **+ Add connection** (top right of the Thera and Turnur pages) adds
  a wormhole you just scanned, before EVE-Scout lists it: hub, exit system, the sigs (optional),
  max size and life (fresh, about 16 h, or end of life, under 4 h). It shows marked **MINE**
  with its hunting spots and skyhooks, is saved, and goes when it would have expired
  (right-click › **Edit my connection…** to change it, keeping its expiry unless you pick
  another life, or **Remove my connection** to drop it sooner). EVE-Scout's refreshes never
  overwrite it; once EVE-Scout lists the same connection (same hub and exit system, and the hub
  sig if you typed it), its row replaces yours, without a NEW mark, and takes over its place in
  the watchlist and the selection.
- **Watchlist**: a tall, thin window of its own (the nav's **Watchlist** row opens it). Right-click
  an exit, a skyhook or a hunting system › **Add to watchlist**: each is listed under its exit
  (system, region and sig), the skyhooks with their jumps and window, the hunting systems with
  their jumps and NPC kills, and the points of interest within the exit's range with their
  jumps and comment. An exit shows while it was added itself or holds something. Click a row to
  copy its system; right-click › **Remove from watchlist**. Exits go when their wormhole does.
- **Routes**: click any number of jumps (the route column, the spots' distance, the points of
  interest's jumps and their card) for the gate route behind it: each system with its
  security, and the region where it changes. A click elsewhere or Esc closes it.
- **Filters**: high/low/null/W-space, minimum ship size, new connections only.
- **Quick links** for any connection or spot: copy the name (double-click a row), open the
  Dotlan region map on the system with the NPC layer, or zKillboard (Anoik.is for wormholes).
- **Desktop niceties**: integrated titlebar, resizable splitters between the tables (on every page), light,
  dark or system theme, and the window, page, filters, route target, points of interest, sorts
  and layout restored on the next launch.

![Routing to Amarr: the connections sorted by the jumps from their exit](shots/route-dark.png)

![Points of interest: Jita, an enemy staging and another system, with the connections in range of the selected one](shots/poi-dark.png)

![A POI pin's card: the points of interest within reach of Aurohunen](shots/poi-hint-dark.png)

![Raidable skyhooks within 10 jumps of an exit, the open ones first](shots/skyhooks-dark.png)

![The skyhooks within range of the selected exit](shots/exit-skyhooks-dark.png)

![The light theme](shots/thera-light.png)

![The settings dialog](shots/settings-dark.png)

## Data sources

| Data | Source | Refresh |
|---|---|---|
| Thera and Turnur connections | EVE-Scout public API, `api.eve-scout.com/v2/public/signatures` | every 60 s, or **Refresh** |
| Raidable skyhooks and their windows | CCP's ESI, `skyhooks/raidable` (public, no token) | every 5 min, ESI's cache |
| NPC, ship and pod kills, jumps (last hour) | CCP's ESI, `universe/system_kills` and `universe/system_jumps` (the numbers Dotlan shows) | every 10 min; ESI regenerates them hourly |
| Stargate map (k-space systems and gates) | CCP's static data via [Fuzzwork](https://www.fuzzwork.co.uk/dump/), built into the binary as `data/universe.tsv` | when you regenerate it |
| Skyhook planets: reagent, units per hour, surplus bay capacity | CCP's [JSONL static data](https://developers.eveonline.com/static-data) (`planetResources`, `mapPlanets`), in the same file | when you regenerate it |

No account or API key is needed; everything used is public.

## Build and run

Rune is pre-release and pinned to a revision of its `dev` branch in `Cargo.toml`. The Rust
toolchain is pinned in `rust-toolchain.toml` (1.99.1) and installed by `rustup` on first build.

```sh
cargo run --release
```

The first build compiles Rune and its GPU stack, so allow some minutes and a few GB of disk in
`target/`.

The app is developed on Windows. Rune also runs on macOS and Linux, where the titlebar follows
each platform's conventions.

### Settings

Settings and points of interest are saved as JSON to `%APPDATA%\eve-scouting\settings.json` on
Windows (`$XDG_CONFIG_HOME/eve-scouting/` or `~/.config/eve-scouting/` elsewhere), as soon as
they change. The settings dialog resets one part at a time:

- **Reset filters**: the route target, security, ship size, New only and the spots' security.
- **Reset points of interest**: back to Jita alone (asks to confirm).
- **Reset all**: everything as on a first launch except the window's place (asks to confirm).

## Development

```sh
cargo test
```

Every page can be rendered headless from the frozen data in `fixtures/`, without network and
with default settings:

```sh
cargo run -- --snap shots/thera-dark.png --scene demo --theme dark --size 1360x880 --scale 1
```

Scenes: `demo`, `demo-turnur`, `demo-tall` (splitter dragged), `demo-null` (null-sec spots),
`demo-settings` (dialog open), `demo-light` (light theme forced), `demo-route` (routing to
Amarr), `demo-search` (system suggestions open), `demo-poi` (points of interest), `demo-poi-hint` (a POI pin's card), `demo-poi-tall` (its splitter dragged), `demo-settings-confirm` (a reset to confirm),
`demo-poi-add` and `demo-poi-edit` (its dialog), `demo-skyhooks` (raidable skyhooks),
`demo-skyhook-hint` (an exit's skyhooks card), `demo-exit-skyhooks` (an exit's skyhooks listed) and
`demo-settings-skyhooks` (their settings), `demo-add-connection` (adding a connection) and
`demo-mine` (one added), `demo-edit-connection` (editing it). The watchlist window: `--window watchlist --scene watch-demo`.

To regenerate the stargate map and the skyhook planets after CCP changes them (it downloads
CCP's static data, about 100 MB):

```sh
python scripts/update_universe.py
```

The app icon is drawn in `assets/icon.svg`. After editing it, regenerate the `.ico` that
`build.rs` embeds in the exe (building on Windows needs the Windows SDK's `rc.exe`):

```sh
cargo run --example make_icon
```

### Layout

| Path | What |
|---|---|
| `src/main.rs` | Window setup, settings loading, titlebar |
| `src/hubs.rs` | The hub pages: state, refresh thread, filters, route search, hunting spots, view |
| `src/hubs/poi.rs` | The points of interest page |
| `src/hubs/skyhook_page.rs` | The raidable skyhooks page |
| `src/hubs/watchlist.rs` | The watchlist window, and the tables' right-click menus |
| `src/hubs/manual.rs` | Your own connections, and handing them over to EVE-Scout's |
| `src/skyhooks.rs` | ESI's raidable skyhooks, and the closest exit to each |
| `src/api.rs` | EVE-Scout client |
| `src/universe.rs` | Stargate map (system search, routes), ESI hourly stats, hunting spot search |
| `src/settings.rs` | Settings saved between runs |
| `data/universe.tsv` | K-space systems, gates and skyhook planets, generated by `scripts/update_universe.py` |
| `fixtures/` | Saved API responses for tests and headless scenes |
| `assets/` | The app icon (`icon.svg`, the `icon.ico` made from it) and its Windows resource file |
| `build.rs` | Embeds the icon in the Windows executable |

## Credits

Wormhole connections by [EVE-Scout](https://www.eve-scout.com/). Activity data from CCP's
[ESI](https://developers.eveonline.com/). Map data from CCP's static data export, mirrored by
Fuzzwork.

EVE Online and all related names are trademarks of CCP hf. This project is not affiliated
with or endorsed by CCP.
