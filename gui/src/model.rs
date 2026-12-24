// New in VI OpenWorld Radio, written by an AI (Claude).

//! What the window edits, and how it is read from and written to ow_radio_stations.txt.
use crate::config_format::{parse, STATIONS};

pub const N: usize = STATIONS.len();

const HEADER: &str = "\
# VI OpenWorld Radio settings
#
# Lines starting with # are comments and are ignored by the mod.
# Close the game before editing. Changes take effect the next time it starts.
# VI OpenWorld Radio Setup rewrites this file when you press Apply: your settings are kept,
# but comments you added yourself are not.

# ---- Spotify app ----
# The Client ID of your app from https://developer.spotify.com/dashboard
# The app's Redirect URI must be http://127.0.0.1:8888/callback
# The Client Secret is not needed.
";
const DISPLAY: &str = "\
# ---- Song display ----
# Longest artist line on the radio wheel, in characters (10 to 200).
# Artists that do not fit are counted instead, for example: Artist A, Artist B +2
";
const PLAYLISTS: &str = "\
# ---- Playlists ----
# One line per playlist:   playlist.NAME = link
# NAME is any short word you choose. The stations below refer to it.
# To get a link in Spotify: right-click a playlist > Share > Copy link to playlist.
";
const STATIONS_HELP: &str = "
# ---- Stations ----
# station.STATION = NAME      that station plays the playlist called NAME
# station.STATION = default   that station keeps the game's own audio
# Keep the station names spelled as they are here.
";
const CUSTOM_HELP: &str = "
# ---- Station names and logos ----
# name.STATION = New name              the name shown on the radio wheel
# logo.STATION = folder\\picture.png    the station's icon: a square picture, path from this folder
# Works for any station, with or without a playlist. Delete a line to get the game's own back.
";
const OFF_HELP: &str = "
# ---- Remembered links (only used by VI OpenWorld Radio Setup) ----
# The mod ignores this section. When you switch a station off in the app, its link
# is kept here so the app can fill it in again. To switch one on by hand, give its
# link a line under Playlists and put that NAME on the station's line. You can
# delete anything in this section.
";

#[derive(Clone, Default)]
pub struct Row {
    pub on: bool,
    pub link: String,
    pub name: String, // own name on the wheel; empty: the game's
    pub logo: String, // own picture, path from the mod folder; empty: the game's
}

/// Longest station name the app lets through.
pub const NAME_MAX_CHARS: usize = 32;
pub const LOGO_DIR: &str = "ow_radio_logos";

/// Where the app keeps a station's picture (path from the mod folder).
pub fn logo_path(i: usize) -> String {
    let file: String = STATIONS[i].0.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("{LOGO_DIR}/{file}.png")
}

pub struct Model {
    pub client_id: String,
    artist_max_chars: usize,
    pub rows: Vec<Row>,
    names: Vec<(String, String)>, // playlist name -> id, as the file had them
    extra: Vec<String>,           // station.0xHASH lines of stations this app does not know
}

/// The 22-character id in a playlist link or URI.
pub fn playlist_id(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link.split_once("playlist/").or_else(|| link.split_once("playlist:")).map(|p| p.1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    (id.len() == 22).then_some(id)
}
pub fn link_of(id: &str) -> String { format!("https://open.spotify.com/playlist/{id}") }

impl Model {
    pub fn load(text: &str) -> Model {
        let (c, _) = parse(text);
        let mut rows = vec![Row::default(); N];
        // links of stations switched off, remembered in comments
        for line in text.lines() {
            if let Some((name, link)) = line.trim().strip_prefix("# off.").and_then(|l| l.split_once('=')) {
                if let Some(i) = STATIONS.iter().position(|s| s.0.eq_ignore_ascii_case(name.trim())) { rows[i].link = link.trim().to_string(); }
            }
        }
        for (hash, p) in &c.stations {
            if let Some(i) = STATIONS.iter().position(|s| s.1 == *hash) { rows[i].on = true; rows[i].link = link_of(&c.playlists[*p].1); }
        }
        for (hash, name, logo) in &c.custom {
            if let Some(i) = STATIONS.iter().position(|s| s.1 == *hash) { rows[i].name = name.clone(); rows[i].logo = logo.clone(); }
        }
        let extra = c.stations.iter().filter(|s| !STATIONS.iter().any(|k| k.1 == s.0))
            .map(|s| format!("station.0x{:08x} = {}", s.0, c.playlists[s.1].0)).collect();
        Model { client_id: c.client_id, artist_max_chars: c.artist_max_chars, rows, names: c.playlists, extra }
    }

    /// Stations switched on without a usable playlist link.
    pub fn problems(&self) -> Vec<usize> { (0..N).filter(|&i| self.rows[i].on && playlist_id(&self.rows[i].link).is_none()).collect() }

    pub fn to_text(&self) -> String {
        let mut used: Vec<(String, String)> = Vec::new(); // name, id
        let mut name_for = |id: &str| -> String {
            if let Some(u) = used.iter().find(|u| u.1 == id) { return u.0.clone(); }
            let mut name = self.names.iter().find(|n| n.1 == id).map(|n| n.0.clone()).unwrap_or_default();
            let mut k = 1;
            while name.is_empty() || used.iter().any(|u| u.0.eq_ignore_ascii_case(&name)) { name = format!("list{k}"); k += 1; }
            used.push((name.clone(), id.to_string()));
            name
        };
        let mut stations = String::new();
        let mut off = String::new();
        for (i, r) in self.rows.iter().enumerate() {
            let station = STATIONS[i].0;
            match (r.on, playlist_id(&r.link)) {
                (true, Some(id)) => stations += &format!("station.{station} = {}\n", name_for(&id)),
                (_, id) => {
                    stations += &format!("station.{station} = default\n");
                    if let Some(id) = id { off += &format!("# off.{station} = {}\n", link_of(&id)); }
                }
            }
        }
        for line in &self.extra {
            // keep its playlist too
            let list = line.split('=').nth(1).unwrap_or("").trim();
            if let Some((n, id)) = self.names.iter().find(|n| n.0 == list) {
                if !used.iter().any(|u| u.0 == *n) { used.push((n.clone(), id.clone())); }
            }
            stations += line; stations.push('\n');
        }
        let playlists: String = used.iter().map(|(n, id)| format!("playlist.{n} = {}\n", link_of(id))).collect();
        let mut custom = String::new();
        for (i, r) in self.rows.iter().enumerate() {
            let station = STATIONS[i].0;
            let name = r.name.trim();
            if !name.is_empty() { custom += &format!("name.{station} = {name}\n"); }
            if !r.logo.is_empty() { custom += &format!("logo.{station} = {}\n", r.logo); }
        }
        format!("{HEADER}{}\n{DISPLAY}{}\n{PLAYLISTS}{playlists}{STATIONS_HELP}{stations}{CUSTOM_HELP}{custom}{OFF_HELP}{off}",
            format_args!("client_id = {}\n", self.client_id.trim()), format_args!("artist_max_chars = {}\n", self.artist_max_chars))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = include_str!("test_sample.txt");
    const DEFAULT: &str = include_str!("../../asi/ow_radio_stations.txt");

    #[test]
    fn what_is_written_is_what_the_plugin_reads() {
        let a = parse(SAMPLE).0;
        let text = Model::load(SAMPLE).to_text();
        let (b, bad) = parse(&text);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(a.client_id, b.client_id);
        let pairs = |c: &crate::config_format::Config| {
            let mut v: Vec<(u32, String)> = c.stations.iter().map(|s| (s.0, c.playlists[s.1].1.clone())).collect();
            v.sort(); v
        };
        assert_eq!(pairs(&a), pairs(&b));
        assert_eq!(pairs(&b).len(), 10);
        assert!(text.contains("playlist.rap = "));
    }

    #[test]
    fn switching_off_keeps_the_link_and_new_links_get_names() {
        let mut m = Model::load(SAMPLE);
        let i = STATIONS.iter().position(|s| s.0 == "VCRR").unwrap();
        m.rows[i].on = false;
        let j = STATIONS.iter().position(|s| s.0 == "Honey FM").unwrap();
        m.rows[j] = Row { on: true, link: "spotify:playlist:1234567890123456789012".into(), ..Default::default() };
        let text = m.to_text();
        let m2 = Model::load(&text);
        assert!(!m2.rows[i].on && playlist_id(&m2.rows[i].link).is_some());
        assert!(m2.rows[j].on);
        assert_eq!(parse(&text).0.stations.len(), 10);
        assert!(parse(&text).1.is_empty());
    }

    /// The file the plugin creates on a first run is exactly what the app writes.
    #[test]
    fn the_default_file_has_the_apps_layout() {
        for text in [SAMPLE, DEFAULT] { assert_eq!(Model::load(text).to_text(), text.replace("\r\n", "\n")); }
        // the file that ships carries nobody's account or playlists
        let c = parse(DEFAULT).0;
        assert!(c.client_id.is_empty() && c.stations.is_empty() && !DEFAULT.contains("/playlist/"));
    }

    #[test]
    fn artists_fit_the_line() {
        use crate::config_format::fit_artists;
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(fit_artists(&v(&["DJ Khaled", "Rihanna", "Bryson Tiller"]), 40), "DJ Khaled, Rihanna & Bryson Tiller");
        let many = v(&["DJ Khaled", "Justin Bieber", "Quavo", "Chance the Rapper", "Lil Wayne"]);
        assert_eq!(fit_artists(&many, 40), "DJ Khaled, Justin Bieber, Quavo +2");
        assert!(fit_artists(&many, 10).chars().count() <= 10);
        assert_eq!(fit_artists(&v(&["One"]), 40), "One");
        assert_eq!(fit_artists(&[], 40), "");
    }

    #[test]
    fn a_left_song_plays_on_until_it_ends() {
        use crate::config_format::live_position;
        assert_eq!(live_position(30_000, 20_000, 60_000), Some(50_000));
        assert_eq!(live_position(30_000, 30_000, 60_000), None);
        assert_eq!(live_position(30_000, 28_000, 60_000), None); // all but over
        assert_eq!(live_position(30_000, u64::MAX, 60_000), None);
    }

    #[test]
    fn names_and_logos_reach_the_plugin() {
        let mut m = Model::load(SAMPLE);
        m.rows[3].name = "  Night = Drive  ".into();
        m.rows[3].logo = logo_path(3);
        m.rows[9].name = "Smooth".into(); // a station with no playlist
        let text = m.to_text();
        let (c, bad) = parse(&text);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(c.custom, vec![(STATIONS[3].1, "Night = Drive".to_string(), "ow_radio_logos/CircoLoco.png".to_string()),
                                  (STATIONS[9].1, "Smooth".to_string(), String::new())]);
        assert_eq!(c.stations.len(), 10);
        let again = Model::load(&text);
        assert_eq!(again.to_text(), text);
    }

    #[test]
    fn old_file_names_are_copied_once_and_only_ours() {
        use crate::config_format::adopt_old_files;
        let dir = std::env::temp_dir().join(format!("vi_radio_adopt_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let has = |n: &str| dir.join(n).exists();
        // only the other mod's files: nothing is touched
        std::fs::write(dir.join("vi_radio_loudness.txt"), "theirs").unwrap();
        adopt_old_files(&dir);
        assert!(!has("ow_radio_loudness.txt"));
        std::fs::write(dir.join("vi_radio_stations.txt"), "old").unwrap();
        std::fs::write(dir.join("vi_radio_spotify_token.txt"), "sign-in").unwrap();
        adopt_old_files(&dir);
        assert!(has("ow_radio_spotify_token.txt") && has("vi_radio_stations.txt"));
        // a second start keeps what was changed since
        std::fs::write(dir.join("ow_radio_stations.txt"), "new").unwrap();
        adopt_old_files(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("ow_radio_stations.txt")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bad_link_is_reported_and_never_written() {
        let mut m = Model::load("");
        m.rows[0] = Row { on: true, link: "https://open.spotify.com/album/x".into(), ..Default::default() };
        assert_eq!(m.problems(), vec![0]);
        assert!(parse(&m.to_text()).0.stations.is_empty());
    }
}
