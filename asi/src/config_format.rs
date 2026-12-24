// New in VI OpenWorld Radio, written by an AI (Claude).

//! The format of ow_radio_stations.txt, shared by the plugin and the setup app (gui/).

/// The game's stations by the name hash it gives them (read from a 1.0.2.1 wheel, 2026-12-24).
pub const STATIONS: [(&str, u32); 22] = [
    ("AfroBank FM", 0xf3992334), ("Back Country Radio", 0xf2082835), ("The Chamber", 0x5869fb39),
    ("CircoLoco", 0xe3d4f136), ("Cocoteo FM", 0xa9a65866), ("Dirty South Classics", 0xcbc02b72),
    ("Emotion", 0x6c585bec), ("Flash FM", 0x89290e4e), ("Gloriana Blues", 0xbd3ee99f), ("Honey FM", 0xbd4f1e73),
    ("Kaleidoscope FM", 0xef31c3e4), ("Leonida Jazz", 0x0d1d1def), ("Radio La Ola", 0x1e46dd6f),
    ("Radio On-U", 0x2d31ab60), ("Stockyard FM", 0xcbecb4f9), ("Symphony FM", 0x52d5c2c4), ("The Wipe", 0xcbca9aa8),
    ("VCRR", 0xa7e557a1), ("Vice City FM", 0xf7aa5da0), ("V-Rock", 0xc93a6878), ("WKTT", 0x8aa15692),
    ("Worldwide FM", 0xacbc6409),
];

pub struct Config { pub client_id: String, pub playlists: Vec<(String, String)>, pub stations: Vec<(u32, usize)>, pub artist_max_chars: usize,
    /// (station hash, own name or empty, own logo's path or empty)
    pub custom: Vec<(u32, String, String)> }

/// Longest artist line on the wheel, when the file does not say.
pub const ARTIST_MAX_CHARS: usize = 40;

/// "A, B & C" if that fits in `max` characters; else as many whole names as fit, and how many more: "A, B +2".
#[allow(dead_code)] // the plugin's; tested from the setup app, whose tests run on any system
pub fn fit_artists(artists: &[String], max: usize) -> String {
    let full = match artists {
        [] => return String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} & {last}", rest.join(", ")),
    };
    if full.chars().count() <= max { return full; }
    let n = artists.len();
    for k in (1..n).rev() {
        let s = format!("{} +{}", artists[..k].join(", "), n - k);
        if s.chars().count() <= max { return s; }
    }
    // not even the first name fits: cut it
    let tail = if n > 1 { format!("... +{}", n - 1) } else { "...".to_string() };
    let head: String = artists[0].chars().take(max.saturating_sub(tail.len())).collect();
    format!("{}{tail}", head.trim_end())
}

fn hash_of(station: &str) -> Option<u32> {
    STATIONS.iter().find(|s| s.0.eq_ignore_ascii_case(station)).map(|s| s.1)
        .or_else(|| station.strip_prefix("0x").and_then(|h| u32::from_str_radix(h, 16).ok()))
}

pub fn parse(text: &str) -> (Config, Vec<String>) {
    let (mut client_id, mut playlists, mut wanted, mut bad) = (String::new(), Vec::new(), Vec::new(), Vec::new());
    let mut artist_max_chars = ARTIST_MAX_CHARS;
    let mut custom: Vec<(u32, String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let Some((k, v)) = line.split_once('=') else { bad.push(format!("no '=' in: {line}")); continue; };
        let (k, v) = (k.trim(), v.trim().trim_matches('"'));
        if k.eq_ignore_ascii_case("client_id") { client_id = v.to_string(); }
        else if k.eq_ignore_ascii_case("artist_max_chars") {
            match v.parse::<usize>() { Ok(n) => artist_max_chars = n.clamp(10, 200), Err(_) => bad.push(format!("not a number: {line}")) }
        }
        else if let Some(name) = k.strip_prefix("playlist.") {
            let id = v.split("playlist/").last().unwrap_or(v).split("playlist:").last().unwrap_or(v);
            let id: String = id.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if id.len() == 22 { playlists.push((name.trim().to_string(), id)); } else { bad.push(format!("not a playlist link: {line}")); }
        } else if let Some((station, is_name)) = k.strip_prefix("name.").map(|s| (s, true)).or_else(|| k.strip_prefix("logo.").map(|s| (s, false))) {
            let Some(hash) = hash_of(station.trim()) else { bad.push(format!("unknown station: {}", station.trim())); continue; };
            if v.is_empty() { continue; }
            let i = custom.iter().position(|c| c.0 == hash).unwrap_or_else(|| { custom.push((hash, String::new(), String::new())); custom.len() - 1 });
            if is_name { custom[i].1 = v.to_string(); } else { custom[i].2 = v.to_string(); }
        } else if let Some(name) = k.strip_prefix("station.") { wanted.push((name.trim().to_string(), v.to_string())); }
        else { bad.push(format!("unknown line: {line}")); }
    }
    let mut stations = Vec::new();
    for (name, list) in wanted {
        if list.eq_ignore_ascii_case("default") { continue; }
        let hash = hash_of(&name);
        match (hash, playlists.iter().position(|p: &(String, String)| p.0.eq_ignore_ascii_case(&list))) {
            (Some(h), Some(i)) => stations.push((h, i)),
            (None, _) => bad.push(format!("unknown station: {name}")),
            (_, None) => bad.push(format!("{name}: no playlist called {list}")),
        }
    }
    (Config { client_id, playlists, stations, artist_max_chars, custom }, bad)
}


/// Where a song left at `pos` ms is after `away` ms more, as on a live station; None once it is over (or all but).
#[allow(dead_code)] // the plugin's; tested from the setup app
pub fn live_position(pos: u64, away: u64, length: u64) -> Option<u64> {
    let now = pos.saturating_add(away);
    (now.saturating_add(3000) < length).then_some(now)
}

/// Beta 1 and 2 used file names shared with GTA-VI-Spotify-Radio. Copies this mod's files to their new names, once.
/// Only when our old settings file is there (the other mod never writes one). Old files are left for that mod.
pub fn adopt_old_files(dir: &std::path::Path) {
    const OLD: &str = "vi_radio_stations.txt";
    const NEW: &str = "ow_radio_stations.txt";
    if dir.join(NEW).exists() || !dir.join(OLD).exists() { return; }
    // the settings last: if a copy fails, the next start tries again
    for suffix in ["_spotify_token.txt", "_spotify_volume.txt", "_spotify_devices.txt", "_loudness.txt"] {
        let (old, new) = (dir.join(format!("vi_radio{suffix}")), dir.join(format!("ow_radio{suffix}")));
        if old.exists() && !new.exists() && std::fs::copy(old, new).is_err() { return; }
    }
    let _ = std::fs::copy(dir.join(OLD), dir.join(NEW));
}
