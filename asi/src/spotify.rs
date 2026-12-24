// New in VI OpenWorld Radio, written by an AI (Claude).

//! Genre stations: each mapped station plays a random song of its playlist, from a random point, through Spotify's Web
//! API. One background thread does all the network work, so the link thread (volume, muting) is never held up.
//! Sign-in is Authorization Code with PKCE (no client secret); only the refresh token is kept, next to the DLL.
//! Nothing secret is ever logged.
use crate::config_format::{parse, Config};
use crate::http::Http;
use crate::log;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CONFIG: &str = "ow_radio_stations.txt";
const TOKEN: &str = "ow_radio_spotify_token.txt";
const REDIRECT: &str = "http://127.0.0.1:8888/callback";
const SCOPES: &str = "user-modify-playback-state%20user-read-playback-state%20playlist-read-private";
const DEFAULT_CONFIG: &str = include_str!("../ow_radio_stations.txt");

fn config() -> &'static Config {
    static C: OnceLock<Config> = OnceLock::new();
    C.get_or_init(|| {
        let path = crate::our_dir().join(CONFIG);
        if !path.exists() { let _ = std::fs::write(&path, DEFAULT_CONFIG); }
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT_CONFIG.to_string());
        let (c, bad) = parse(&text);
        for b in bad { log(&format!("stations: {b}")); }
        log(&format!("stations: {} playlists, {} stations mapped; the others keep the game's audio", c.playlists.len(), c.stations.len()));
        c
    })
}

/// The player's own station names and logos.
pub fn custom() -> &'static [(u32, String, String)] { &config().custom }

/// The playlist of a station, None = the station keeps the game's own audio.
pub fn playlist_for(station_hash: u32) -> Option<usize> {
    config().stations.iter().find(|s| s.0 == station_hash).map(|s| s.1)
}

/// The last song asked for or looked up.
static KNOWN: Mutex<Option<Song>> = Mutex::new(None);
/// A title whose artists link.rs wants.
static LOOKUP: Mutex<Option<String>> = Mutex::new(None);

/// The song called `title`, if known. `shown` is the artist Windows reports (the first one), so that another song of
/// the same name is not taken for it.
pub fn song_of(title: &str, shown: &str) -> Option<Song> {
    let shown = shown.to_lowercase();
    KNOWN.lock().ok()?.as_ref()
        .filter(|k| k.name == title && k.artists.iter().any(|a| shown.contains(&a.to_lowercase())))
        .cloned()
}
/// Ask Spotify who is on the song playing now, which should be `title` (a song that followed by itself, or a skip).
pub fn lookup(title: &str) { if let Ok(mut l) = LOOKUP.lock() { *l = Some(title.to_string()); } }
fn know(song: Song) { if let Ok(mut k) = KNOWN.lock() { *k = Some(song); } }
fn artist_names(track: &serde_json::Value) -> Vec<String> {
    track["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

static SIGNED_IN: AtomicBool = AtomicBool::new(false);
static REQUEST: Mutex<Option<(u64, usize, Option<Pick>)>> = Mutex::new(None);
/// (ticket, Ok(song title) or Err)
static OUTCOME: Mutex<Option<(u64, Result<String, ()>)>> = Mutex::new(None);

pub fn ready() -> bool { SIGNED_IN.load(Ordering::SeqCst) }
/// Ask for a song from `playlist`: `resume`, or else a new one. A newer request replaces one not started yet.
pub fn request(ticket: u64, playlist: usize, resume: Option<Pick>) {
    if let Ok(mut r) = REQUEST.lock() { *r = Some((ticket, playlist, resume)); }
}
pub fn outcome(ticket: u64) -> Option<Result<String, ()>> {
    OUTCOME.lock().ok()?.as_ref().filter(|o| o.0 == ticket).map(|o| o.1.clone())
}

fn quit() -> bool { crate::QUIT.load(Ordering::SeqCst) }

pub fn start() {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::SeqCst) { return; }
    let _ = std::thread::Builder::new().name("spotify-api".into()).spawn(run);
}

#[derive(Clone)]
pub struct Song { pub uri: String, pub name: String, pub artists: Vec<String>, pub ms: u64 }
/// A song and where to start it.
#[derive(Clone)]
pub struct Pick { pub song: Song, pub position_ms: u64 }

struct Api { http: Http, client_id: String, refresh: String, access: String, expires: Instant, device: Option<String> }

fn run() {
    let cfg = config();
    crate::link::set_artist_max(cfg.artist_max_chars);
    if cfg.client_id.is_empty() || cfg.stations.is_empty() { log("spotify: no client_id or no mapped station"); return; }
    let http = match Http::new() { Ok(h) => h, Err(e) => { log(&format!("spotify: {e}")); return; } };
    let saved = std::fs::read_to_string(crate::our_dir().join(TOKEN)).unwrap_or_default().trim().to_string();
    let mut api = Api { http, client_id: cfg.client_id.clone(), refresh: saved, access: String::new(), expires: Instant::now(), device: None };
    // sign in: the saved token, else the browser. A network error is retried; a refused token asks again.
    while !quit() {
        if api.refresh.is_empty() {
            match api.authorize() { Ok(()) => break, Err(e) => { log(&format!("spotify: sign-in failed: {e}. Restart the game to try again")); return; } }
        }
        match api.renew() {
            Ok(()) => break,
            Err(e) => { log(&format!("spotify: {e}")); if !api.refresh.is_empty() { std::thread::sleep(Duration::from_secs(10)); } }
        }
    }
    SIGNED_IN.store(true, Ordering::SeqCst);
    log("spotify: signed in; genre stations are on");
    let n = cfg.playlists.len();
    let mut next: Vec<Option<Pick>> = vec![None; n];
    let mut recent: Vec<VecDeque<String>> = vec![VecDeque::new(); n];
    let mut retry_at = vec![Instant::now(); n];
    // (title, when to ask next, tries left)
    let mut wanted: Option<(String, Instant, u32)> = None;
    while !quit() {
        let req = REQUEST.lock().ok().and_then(|mut r| r.take());
        if let Some((ticket, i, resume)) = req {
            let t0 = Instant::now();
            // the song the station was on; if Spotify will not take it any more, a new one
            let resumed = resume.and_then(|p| match api.play(&cfg.playlists[i].1, &p) {
                Ok(()) => Some(p),
                Err(e) => { log(&format!("spotify: could not go back to {}: {e}", p.song.name)); None }
            });
            let again = resumed.is_some();
            let res = match resumed {
                Some(p) => Ok(p),
                None => next[i].take().map(Ok).unwrap_or_else(|| api.pick(&cfg.playlists[i].1, &recent[i]))
                    .and_then(|p| api.play(&cfg.playlists[i].1, &p).map(|()| p)),
            };
            let res = match res {
                Ok(p) => {
                    log(&format!("spotify: {} -> {}{} at {} s ({} ms)", cfg.playlists[i].0, if again { "back to " } else { "" },
                        p.song.name, p.position_ms / 1000, t0.elapsed().as_millis()));
                    if !again {
                        recent[i].push_back(p.song.uri.clone());
                        if recent[i].len() > 30 { recent[i].pop_front(); }
                    }
                    let name = p.song.name.clone();
                    know(p.song);
                    Ok(name)
                }
                Err(e) => { log(&format!("spotify: could not play from {}: {e}", cfg.playlists[i].0)); Err(()) }
            };
            if let Ok(mut o) = OUTCOME.lock() { *o = Some((ticket, res)); }
            continue;
        }
        if let Some(t) = LOOKUP.lock().ok().and_then(|mut l| l.take()) { wanted = Some((t, Instant::now(), 4)); }
        if let Some((title, at, tries)) = wanted.take() {
            if Instant::now() < at {
                wanted = Some((title, at, tries));
            } else {
                // right after a change Spotify can still answer with the song before: asked a few times
                let v = api.get("/v1/me/player/currently-playing").unwrap_or_default();
                let t = &v["item"];
                if t["name"].as_str() == Some(title.as_str()) {
                    if let (Some(uri), Some(ms)) = (t["uri"].as_str(), t["duration_ms"].as_u64()) {
                        know(Song { uri: uri.to_string(), name: title.clone(), artists: artist_names(t), ms });
                    }
                }
                else if tries > 1 { wanted = Some((title, Instant::now() + Duration::from_millis(700), tries - 1)); }
            }
        }
        // have one song per playlist picked ahead, so a station change is a single request
        if let Some(i) = (0..n).find(|&i| next[i].is_none() && Instant::now() >= retry_at[i] && cfg.stations.iter().any(|s| s.1 == i)) {
            match api.pick(&cfg.playlists[i].1, &recent[i]) {
                Ok(p) => next[i] = Some(p),
                Err(e) => { log(&format!("spotify: reading {}: {e}", cfg.playlists[i].0)); retry_at[i] = Instant::now() + Duration::from_secs(60); }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn random_below(n: u64) -> u64 {
    let mut b = [0u8; 8];
    fill_random(&mut b);
    u64::from_le_bytes(b) % n.max(1)
}
fn fill_random(b: &mut [u8]) {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG); }
}
fn base64url(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in data.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() { out.push(A[(v >> (18 - 6 * i) & 63) as usize] as char); }
    }
    out
}
/// `name` of the query string in an HTTP request line such as "GET /callback?code=..&state=.. HTTP/1.1".
fn query<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    let path = request.lines().next()?.split_whitespace().nth(1)?;
    path.strip_prefix("/callback?")?.split('&').find_map(|p| p.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v))
}

impl Api {
    fn authorize(&mut self) -> Result<(), String> {
        let (mut v, mut s) = ([0u8; 48], [0u8; 16]);
        fill_random(&mut v); fill_random(&mut s);
        let (verifier, state) = (base64url(&v), base64url(&s));
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        let server = std::net::TcpListener::bind("127.0.0.1:8888").map_err(|e| format!("port 8888 is not free: {e}"))?;
        server.set_nonblocking(true).map_err(|e| e.to_string())?;
        let url = format!("https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri=http%3A%2F%2F127.0.0.1%3A8888%2Fcallback&scope={SCOPES}&code_challenge_method=S256&code_challenge={challenge}&state={state}", self.client_id);
        log(&format!("spotify: approve the app in your browser (alt-tab). If no page opened, open: {url}"));
        open_browser(&url);
        let until = Instant::now() + Duration::from_secs(600);
        let code = loop {
            if quit() { return Err("stopping".into()); }
            if Instant::now() > until { return Err("no answer from the browser in 10 minutes".into()); }
            let Ok((mut c, _)) = server.accept() else { std::thread::sleep(Duration::from_millis(100)); continue; };
            let _ = c.set_nonblocking(false);
            let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let code = query(&req, "code").filter(|_| query(&req, "state") == Some(state.as_str())).map(str::to_string);
            let text = if code.is_some() { "Signed in. You can close this tab and go back to the game." } else { "Sign-in not completed." };
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            if let Some(code) = code { break code; }
            if query(&req, "error").is_some() && query(&req, "state") == Some(state.as_str()) { return Err("access was declined".into()); }
        };
        let form = format!("grant_type=authorization_code&code={code}&redirect_uri={}&client_id={}&code_verifier={verifier}",
            REDIRECT.replace(':', "%3A").replace('/', "%2F"), self.client_id);
        self.token(&form)
    }

    fn renew(&mut self) -> Result<(), String> {
        let form = format!("grant_type=refresh_token&refresh_token={}&client_id={}", self.refresh, self.client_id);
        self.token(&form)
    }

    fn token(&mut self, form: &str) -> Result<(), String> {
        let (status, body) = self.http.send("accounts.spotify.com", "POST", "/api/token",
            "Content-Type: application/x-www-form-urlencoded\r\n", form.as_bytes())?;
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        if status != 200 {
            let why = v["error"].as_str().unwrap_or("").to_string();
            if why == "invalid_grant" { self.refresh.clear(); }
            return Err(format!("sign-in refused (HTTP {status} {why})"));
        }
        self.access = v["access_token"].as_str().ok_or("no access token in the answer")?.to_string();
        self.expires = Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60));
        if let Some(r) = v["refresh_token"].as_str() {
            self.refresh = r.to_string();
            if std::fs::write(crate::our_dir().join(TOKEN), r).is_err() { log("spotify: could not save the sign-in; you will be asked again"); }
        }
        Ok(())
    }

    fn call(&mut self, method: &str, path: &str, body: &[u8]) -> Result<(u32, Vec<u8>), String> {
        for attempt in 0..2 {
            if Instant::now() >= self.expires { self.renew()?; }
            let headers = format!("Authorization: Bearer {}\r\nContent-Type: application/json\r\n", self.access);
            let r = self.http.send("api.spotify.com", method, path, &headers, body)?;
            if r.0 != 401 || attempt == 1 { return Ok(r); }
            self.expires = Instant::now();
        }
        Err("not signed in".into())
    }

    fn get(&mut self, path: &str) -> Result<serde_json::Value, String> {
        let (status, body) = self.call("GET", path, &[])?;
        if status != 200 { return Err(format!("HTTP {status}")); }
        serde_json::from_slice(&body).map_err(|e| e.to_string())
    }

    fn pick(&mut self, playlist: &str, recent: &VecDeque<String>) -> Result<Pick, String> {
        let base = format!("/v1/playlists/{playlist}/items");
        let total = self.get(&format!("{base}?limit=1&fields=total"))?["total"].as_u64().unwrap_or(0);
        if total == 0 { return Err("the playlist is empty or not readable".into()); }
        for _ in 0..8 {
            let v = self.get(&format!("{base}?offset={}&limit=1&fields=items(is_local,item(uri,name,duration_ms,type,artists(name)),track(uri,name,duration_ms,type,artists(name)))", random_below(total)))?;
            let e = &v["items"][0];
            let t = if e["item"].is_object() { &e["item"] } else { &e["track"] };
            let (Some(uri), Some(name), Some(ms)) = (t["uri"].as_str(), t["name"].as_str(), t["duration_ms"].as_u64()) else { continue; };
            // local files cannot be started through the Web API
            if !uri.starts_with("spotify:track:") || recent.iter().any(|r| r == uri) && total > 30 { continue; }
            return Ok(Pick { position_ms: random_below(ms.saturating_sub(5000) + 1),
                song: Song { uri: uri.to_string(), name: name.to_string(), artists: artist_names(t), ms } });
        }
        Err("no playable song found".into())
    }

    /// This PC's Spotify, so a phone that was last active does not get the music.
    fn find_device(&mut self) {
        let Ok(v) = self.get("/v1/me/player/devices") else { return };
        let me = std::env::var("COMPUTERNAME").unwrap_or_default();
        let list = v["devices"].as_array().cloned().unwrap_or_default();
        let pcs: Vec<_> = list.iter().filter(|d| d["type"].as_str() == Some("Computer")).collect();
        self.device = pcs.iter().find(|d| d["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&me))).or(pcs.first())
            .and_then(|d| d["id"].as_str()).map(str::to_string);
    }

    fn play(&mut self, playlist: &str, p: &Pick) -> Result<(), String> {
        let body = serde_json::json!({ "context_uri": format!("spotify:playlist:{playlist}"),
            "offset": { "uri": p.song.uri }, "position_ms": p.position_ms }).to_string();
        if self.device.is_none() { self.find_device(); }
        let mut status = 0;
        for attempt in 0..2 {
            let path = match &self.device { Some(d) => format!("/v1/me/player/play?device_id={d}"), None => "/v1/me/player/play".into() };
            status = self.call("PUT", &path, body.as_bytes())?.0;
            if (200..300).contains(&status) { return Ok(()); }
            if status != 404 || attempt == 1 { break; }
            self.device = None;
            self.find_device();
        }
        Err(format!("HTTP {status}"))
    }
}

fn open_browser(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    unsafe { ShellExecuteW(std::ptr::null_mut(), w("open").as_ptr(), w(url).as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
}
