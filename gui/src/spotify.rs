// New in VI OpenWorld Radio, written by an AI (Claude).

//! The app's Spotify side, on its own thread: sign-in (the same PKCE flow and token file as the plugin) and a look at
//! each linked playlist. Tokens are never shown or logged.
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

pub enum Ask { SignIn { dir: PathBuf, client_id: String }, Check { dir: PathBuf, client_id: String, ids: Vec<String> } }
pub enum Answer { SignedIn(Result<(), String>), Playlist(String, Result<(String, u64), String>) }

pub fn start(wake: impl Fn() + Send + 'static) -> (Sender<Ask>, Receiver<Answer>) {
    let (ask, asked) = std::sync::mpsc::channel();
    let (tell, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut session = Session::default();
        for a in asked { session.handle(a, &tell, &wake); }
    });
    (ask, answers)
}

#[cfg(not(windows))]
#[derive(Default)]
struct Session;
#[cfg(not(windows))]
impl Session {
    fn handle(&mut self, _: Ask, tell: &Sender<Answer>, wake: &dyn Fn()) {
        let _ = tell.send(Answer::SignedIn(Err("sign-in works on Windows only".into())));
        wake();
    }
}

#[cfg(windows)]
pub use windows_side::Session;

#[cfg(windows)]
mod windows_side {
    use super::*;
    use crate::http::Http;
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    const TOKEN: &str = "ow_radio_spotify_token.txt";
    const SCOPES: &str = "user-modify-playback-state%20user-read-playback-state%20playlist-read-private";
    const REDIRECT_FORM: &str = "http%3A%2F%2F127.0.0.1%3A8888%2Fcallback";

    #[derive(Default)]
    pub struct Session { access: String, client_id: String, until: Option<Instant> }

    fn random(b: &mut [u8]) -> Result<(), String> {
        use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        let r = unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        if r == 0 { Ok(()) } else { Err("no random numbers from Windows".into()) }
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
    fn query<'a>(request: &'a str, name: &str) -> Option<&'a str> {
        let path = request.lines().next()?.split_whitespace().nth(1)?;
        path.strip_prefix("/callback?")?.split('&').find_map(|p| p.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v))
    }
    fn open_browser(url: &str) {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        unsafe { ShellExecuteW(std::ptr::null_mut(), w("open").as_ptr(), w(url).as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
    }

    impl Session {
        pub(super) fn handle(&mut self, a: Ask, tell: &Sender<Answer>, wake: &dyn Fn()) {
            match a {
                Ask::SignIn { dir, client_id } => {
                    let r = self.sign_in(&dir, &client_id);
                    let _ = tell.send(Answer::SignedIn(r));
                    wake();
                }
                Ask::Check { dir, client_id, ids } => {
                    if let Err(e) = self.ensure(&dir, &client_id) {
                        let _ = tell.send(Answer::SignedIn(Err(e)));
                        wake();
                        return;
                    }
                    let _ = tell.send(Answer::SignedIn(Ok(())));
                    for id in ids {
                        let r = self.playlist(&id);
                        let _ = tell.send(Answer::Playlist(id, r));
                        wake();
                    }
                }
            }
        }

        fn ensure(&mut self, dir: &PathBuf, client_id: &str) -> Result<(), String> {
            if self.client_id == client_id && self.until.is_some_and(|t| Instant::now() < t) { return Ok(()); }
            let saved = std::fs::read_to_string(dir.join(TOKEN)).unwrap_or_default();
            if saved.trim().is_empty() { return Err("not signed in yet".into()); }
            self.token(dir, client_id, &format!("grant_type=refresh_token&refresh_token={}&client_id={client_id}", saved.trim()))
        }

        fn token(&mut self, dir: &PathBuf, client_id: &str, form: &str) -> Result<(), String> {
            let (status, body) = Http::new()?.send("accounts.spotify.com", "POST", "/api/token",
                "Content-Type: application/x-www-form-urlencoded\r\n", form.as_bytes())?;
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            if status != 200 {
                return Err(format!("Spotify refused the sign-in (HTTP {status} {})", v["error"].as_str().unwrap_or("")));
            }
            if let Some(r) = v["refresh_token"].as_str() {
                std::fs::write(dir.join(TOKEN), r).map_err(|e| format!("cannot save the sign-in: {e}"))?;
            }
            self.access = v["access_token"].as_str().ok_or("no access token in the answer")?.to_string();
            self.client_id = client_id.to_string();
            self.until = Some(Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60)));
            Ok(())
        }

        fn sign_in(&mut self, dir: &PathBuf, client_id: &str) -> Result<(), String> {
            let (mut v, mut s) = ([0u8; 48], [0u8; 16]);
            random(&mut v)?; random(&mut s)?;
            let (verifier, state) = (base64url(&v), base64url(&s));
            let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
            let server = std::net::TcpListener::bind("127.0.0.1:8888")
                .map_err(|_| "port 8888 is in use (close the game, then try again)".to_string())?;
            server.set_nonblocking(true).map_err(|e| e.to_string())?;
            open_browser(&format!("https://accounts.spotify.com/authorize?client_id={client_id}&response_type=code&redirect_uri={REDIRECT_FORM}&scope={SCOPES}&code_challenge_method=S256&code_challenge={challenge}&state={state}"));
            let until = Instant::now() + Duration::from_secs(180);
            let code = loop {
                if Instant::now() > until { return Err("no answer from the browser; try again".into()); }
                let Ok((mut c, _)) = server.accept() else { std::thread::sleep(Duration::from_millis(100)); continue; };
                let _ = c.set_nonblocking(false);
                let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let ours = query(&req, "state") == Some(state.as_str());
                let code = query(&req, "code").filter(|_| ours).map(str::to_string);
                let text = if code.is_some() { "Signed in. You can close this tab and go back to VI OpenWorld Radio Setup." } else { "Sign-in not completed." };
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
                if let Some(code) = code { break code; }
                if ours && query(&req, "error").is_some() { return Err("access was declined".into()); }
            };
            self.token(dir, client_id, &format!("grant_type=authorization_code&code={code}&redirect_uri={REDIRECT_FORM}&client_id={client_id}&code_verifier={verifier}"))
        }

        fn playlist(&mut self, id: &str) -> Result<(String, u64), String> {
            let get = |path: String| -> Result<serde_json::Value, String> {
                let headers = format!("Authorization: Bearer {}\r\n", self.access);
                let (status, body) = Http::new()?.send("api.spotify.com", "GET", &path, &headers, &[])?;
                if status != 200 { return Err(format!("Spotify will not let the app read it (HTTP {status})")); }
                serde_json::from_slice(&body).map_err(|e| e.to_string())
            };
            let total = get(format!("/v1/playlists/{id}/items?limit=1&fields=total"))?["total"].as_u64().unwrap_or(0);
            if total == 0 { return Err("the playlist is empty".into()); }
            let name = get(format!("/v1/playlists/{id}?fields=name")).ok().and_then(|v| v["name"].as_str().map(str::to_string)).unwrap_or_else(|| "playlist".into());
            Ok((name, total))
        }
    }
}
