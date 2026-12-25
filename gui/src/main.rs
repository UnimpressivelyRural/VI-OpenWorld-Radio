// New in VI OpenWorld Radio, written by an AI (Claude).

//! VI OpenWorld Radio Setup: choose which stations play which Spotify playlist. Writes ow_radio_stations.txt next to the plugin.
#![windows_subsystem = "windows"]
#[path = "../../asi/src/config_format.rs"]
mod config_format;
mod diag;
#[cfg(windows)]
#[path = "../../asi/src/http.rs"]
mod http;
mod logo;
mod model;
mod spotify;
mod theme;
mod vise;

use config_format::STATIONS;
use eframe::egui::{self, Color32, RichText};
use model::{playlist_id, Model, N, NAME_MAX_CHARS};
use theme::{BAD, GOOD};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

const CONFIG: &str = "ow_radio_stations.txt";
const TOKEN: &str = "ow_radio_spotify_token.txt";

#[derive(PartialEq, Clone, Copy)]
enum Tab { Stations, Customize, Account }

#[derive(PartialEq)]
enum SignIn { No, Saved, Working, Yes }

struct App {
    folder: String,
    dir: PathBuf,
    model: Model,
    saved: String,
    ask: Sender<spotify::Ask>,
    answers: Receiver<spotify::Answer>,
    sign_in: SignIn,
    sign_in_error: String,
    playlists: HashMap<String, Result<(String, u64), String>>,
    mine: Option<Result<Vec<spotify::Mine>, String>>, // the player's own playlists, for the side column
    covers: HashMap<String, egui::TextureHandle>,     // by playlist id
    cover_in: Receiver<(String, image::RgbaImage)>,
    cover_out: Sender<(String, image::RgbaImage)>,
    copied: String,                                   // name of the playlist whose link was copied last
    mine_asked: bool,
    filter: String,
    status: (String, Color32),
    tab: Tab,
    vise_installed: vise::Installed,
    vise_latest: Option<Result<[u32; 4], String>>,
    vise_asked: Option<Receiver<Result<[u32; 4], String>>>,
    all_stations: bool,                              // Customize lists every station
    pictures: HashMap<usize, image::RgbaImage>,      // picked, saved at Apply
    previews: HashMap<usize, Option<egui::TextureHandle>>,
}

fn start_folder() -> PathBuf {
    if let Some(a) = std::env::args_os().nth(1) { return a.into(); }
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

fn has_plugin(dir: &std::path::Path) -> bool {
    std::fs::read_dir(dir).map(|d| d.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        n.starts_with("ow_radio") && n.ends_with(".asi")
    })).unwrap_or(false)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let (ask, answers) = spotify::start(move || ctx.request_repaint());
        let dir = start_folder();
        let (cover_out, cover_in) = std::sync::mpsc::channel();
        let mut app = App { folder: dir.display().to_string(), dir: PathBuf::new(), model: Model::load(""), saved: String::new(), ask, answers,
            sign_in: SignIn::No, sign_in_error: String::new(), playlists: HashMap::new(), mine: None, mine_asked: false, filter: String::new(), covers: HashMap::new(), cover_in, cover_out, copied: String::new(), status: (String::new(), GOOD),
            tab: Tab::Stations, all_stations: false, vise_installed: vise::Installed::Missing, vise_latest: None, vise_asked: None, pictures: HashMap::new(), previews: HashMap::new() };
        app.open(dir);
        app.check_vise(&cc.egui_ctx);
        if app.sign_in == SignIn::No || !has_plugin(&app.dir) { app.tab = Tab::Account; }
        app
    }

    fn open(&mut self, dir: PathBuf) {
        config_format::adopt_old_files(&dir);
        let text = std::fs::read_to_string(dir.join(CONFIG)).unwrap_or_default();
        self.model = Model::load(&text);
        self.saved = self.model.to_text();
        self.sign_in = if dir.join(TOKEN).exists() { SignIn::Saved } else { SignIn::No };
        self.sign_in_error.clear();
        self.status = (String::new(), GOOD);
        self.vise_installed = vise::installed(&dir);
        self.dir = dir;
        self.pictures.clear();
        self.previews.clear();
        (self.mine, self.mine_asked) = (None, false);
        self.covers.clear();
        self.copied.clear();
        self.check();
    }

    fn list(&mut self) {
        if self.sign_in == SignIn::No || self.model.client_id.trim().is_empty() { return; }
        self.mine_asked = true;
        self.mine = None;
        let _ = self.ask.send(spotify::Ask::List { dir: self.dir.clone(), client_id: self.model.client_id.trim().to_string() });
    }

    /// Ask Spotify about every linked playlist (only when signed in).
    fn check(&mut self) {
        if self.sign_in == SignIn::No || self.model.client_id.trim().is_empty() { return; }
        let mut ids: Vec<String> = self.model.rows.iter().filter_map(|r| playlist_id(&r.link))
            .filter(|id| !matches!(self.playlists.get(id), Some(Ok(_)))).collect();
        ids.sort(); ids.dedup();
        for id in &ids { self.playlists.remove(id); }
        let _ = self.ask.send(spotify::Ask::Check { dir: self.dir.clone(), client_id: self.model.client_id.trim().to_string(), ids });
    }

    fn apply(&mut self) {
        let bad = self.model.problems();
        if !bad.is_empty() {
            let names: Vec<&str> = bad.iter().map(|&i| STATIONS[i].0).collect();
            self.status = (format!("Not saved. Add a playlist link or untick: {}", names.join(", ")), BAD);
            return;
        }
        if let Err(e) = self.save_pictures() {
            self.status = (format!("Could not save a logo: {e}"), BAD);
            return;
        }
        let text = self.model.to_text();
        let (path, tmp) = (self.dir.join(CONFIG), self.dir.join(format!("{CONFIG}.tmp")));
        if path.exists() { let _ = std::fs::copy(&path, self.dir.join(format!("{CONFIG}.bak"))); }
        match std::fs::write(&tmp, &text).and_then(|()| std::fs::rename(&tmp, &path)) {
            Ok(()) => {
                self.saved = text;
                let n = self.model.rows.iter().filter(|r| r.on).count();
                self.status = (format!("Saved. {n} stations play your playlists. Start or restart the game to see the change."), GOOD);
                self.check();
            }
            Err(e) => self.status = (format!("Could not save: {e}"), BAD),
        }
    }

    fn save_pictures(&mut self) -> Result<(), String> {
        if self.pictures.is_empty() { return Ok(()); }
        std::fs::create_dir_all(self.dir.join(model::LOGO_DIR)).map_err(|e| e.to_string())?;
        for (&i, picture) in &self.pictures {
            picture.save(self.dir.join(model::logo_path(i))).map_err(|e| e.to_string())?;
        }
        self.pictures.clear();
        Ok(())
    }

    fn unsaved(&self) -> bool { !self.pictures.is_empty() || self.model.to_text() != self.saved }

    fn pick_picture(&mut self, i: usize, path: &std::path::Path) {
        match logo::load(path) {
            Ok(picture) => {
                self.pictures.insert(i, picture);
                self.previews.remove(&i);
                self.model.rows[i].logo = model::logo_path(i);
                self.status = (String::new(), GOOD);
            }
            Err(e) => self.status = (format!("Logo not used: {e}"), BAD),
        }
    }

    fn preview(&mut self, ctx: &egui::Context, i: usize) -> Option<egui::TextureHandle> {
        if self.model.rows[i].logo.is_empty() { return None; }
        if !self.previews.contains_key(&i) {
            let picture = self.pictures.get(&i).cloned().or_else(|| logo::load(&self.dir.join(&self.model.rows[i].logo)).ok());
            let texture = picture.map(|p| {
                let size = [p.width() as usize, p.height() as usize];
                ctx.load_texture(format!("logo{i}"), egui::ColorImage::from_rgba_unmultiplied(size, p.as_raw()), egui::TextureOptions::LINEAR)
            });
            self.previews.insert(i, texture);
        }
        self.previews.get(&i).cloned().flatten()
    }

    fn customize(&mut self, ui: &mut egui::Ui) {
        ui.label("Give stations your own name and logo. Leave a name empty, or press Reset, to keep the game's.");
        ui.label(RichText::new("Logos must be square (same width and height). They are resized, never cropped. You can also drag one onto a station's row.").weak());
        ui.checkbox(&mut self.all_stations, "Show all stations, not only the ones with your playlists");
        ui.add_space(6.0);
        let shown: Vec<usize> = (0..N).filter(|&i| {
            let r = &self.model.rows[i];
            self.all_stations || r.on || !r.name.is_empty() || !r.logo.is_empty()
        }).collect();
        if shown.is_empty() { ui.label("No station has a playlist yet. Tick one on the Stations tab, or show all stations."); }
        let dropped = ui.ctx().input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
        let mut pick: Option<(usize, PathBuf)> = None;
        let ctx = ui.ctx().clone();
        egui::Grid::new("custom").num_columns(4).spacing([14.0, 8.0]).striped(true).min_row_height(52.0).show(ui, |ui| {
            for i in shown {
                let preview = self.preview(&ctx, i);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                match &preview {
                    Some(t) => { egui::Image::new(t).paint_at(ui, rect); }
                    None => {
                        ui.painter().rect_filled(rect, 8.0, theme::DEEP);
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "game", egui::FontId::proportional(12.0), theme::DIM);
                    }
                }
                ui.label(STATIONS[i].0);
                let name = &mut self.model.rows[i].name;
                ui.add_sized([250.0, 24.0], egui::TextEdit::singleline(name).hint_text(STATIONS[i].0).char_limit(NAME_MAX_CHARS));
                let row = ui.horizontal(|ui| {
                    #[cfg(windows)]
                    if ui.button("Choose logo...").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg", "bmp", "gif", "webp"]).pick_file() {
                            pick = Some((i, p));
                        }
                    }
                    let changed = !self.model.rows[i].name.is_empty() || !self.model.rows[i].logo.is_empty();
                    if ui.add_enabled(changed, egui::Button::new("Reset")).clicked() {
                        self.model.rows[i].name.clear();
                        self.model.rows[i].logo.clear();
                        self.pictures.remove(&i);
                        self.previews.remove(&i);
                    }
                });
                if let (Some(file), Some(p)) = (&dropped, pointer) {
                    if p.y >= rect.top() - 4.0 && p.y <= rect.bottom() + 4.0 && p.x <= row.response.rect.right() { pick = Some((i, file.clone())); }
                }
                ui.end_row();
            }
        });
        if let Some((i, path)) = pick { self.pick_picture(i, &path); }
    }

    fn check_vise(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.vise_installed = vise::installed(&self.dir);
        self.vise_latest = None;
        self.vise_asked = Some(vise::latest(move || ctx.request_repaint()));
    }

    /// The newer release, when the installed VISE is behind it.
    fn vise_behind(&self) -> Option<[u32; 4]> {
        match &self.vise_latest { Some(Ok(l)) => vise::behind(&self.vise_installed, *l), _ => None }
    }

    fn vise_section(&mut self, ui: &mut egui::Ui) {
        ui.heading("VISE (mod loader)");
        match &self.vise_installed {
            vise::Installed::Version(v) => ui.label(format!("Installed: {}", vise::show(*v))),
            vise::Installed::Unnumbered => ui.label("Installed, but its version number could not be read. Compare with the latest release below."),
            vise::Installed::Missing => ui.label("vise_core.dll was not found in your plugins folder or the folder above it."),
        };
        match &self.vise_latest {
            None => { ui.label("Latest release: checking..."); }
            Some(Err(e)) => { ui.colored_label(theme::GOLD, format!("Latest release: could not check ({e}).")); }
            Some(Ok(l)) => { ui.label(format!("Latest release: {}", vise::show(*l))); }
        }
        if self.vise_behind().is_some() {
            ui.colored_label(theme::GOLD, "A newer VISE is available. Close the game before updating it.");
        } else if matches!((&self.vise_installed, &self.vise_latest), (vise::Installed::Version(_), Some(Ok(_)))) {
            ui.colored_label(GOOD, "Your VISE is up to date.");
        }
        ui.horizontal(|ui| {
            ui.hyperlink_to("Download from VISE", vise::DOWNLOAD);
            ui.hyperlink_to("VISE home page", vise::HOME);
            if ui.button("Check again").clicked() { let ctx = ui.ctx().clone(); self.check_vise(&ctx); }
        });
    }

    fn account(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Mod folder");
            ui.add(egui::TextEdit::singleline(&mut self.folder).desired_width(520.0));
            if ui.button("Open").clicked() { let d = PathBuf::from(self.folder.trim().trim_matches('"')); self.open(d); }
        });
        ui.add_space(12.0);
        ui.heading("Spotify account");
        egui::CollapsingHeader::new("How to get a Client ID (one time)").show(ui, |ui| {
            ui.label("1. Open the Spotify developer dashboard and create an app.");
            ui.hyperlink("https://developer.spotify.com/dashboard");
            ui.label("2. Add this Redirect URI to the app, exactly:");
            ui.monospace("http://127.0.0.1:8888/callback");
            ui.label("3. Choose Web API, save, then copy the Client ID here. The Client Secret is not needed.");
            ui.label("The playlists must be your own (or ones you collaborate on): Spotify does not let the app read others.");
        });
        ui.horizontal(|ui| {
            ui.label("Client ID");
            ui.add(egui::TextEdit::singleline(&mut self.model.client_id).desired_width(300.0));
            let ready = !self.model.client_id.trim().is_empty() && self.sign_in != SignIn::Working;
            let label = if matches!(self.sign_in, SignIn::Yes | SignIn::Saved) { "Sign in again" } else { "Sign in with Spotify" };
            if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                self.sign_in = SignIn::Working;
                self.sign_in_error.clear();
                let _ = self.ask.send(spotify::Ask::SignIn { dir: self.dir.clone(), client_id: self.model.client_id.trim().to_string() });
            }
        });
        match self.sign_in {
            SignIn::No => ui.label("Not signed in."),
            SignIn::Saved => ui.label("A saved sign-in was found."),
            SignIn::Working => ui.label("Waiting for you to approve in the browser..."),
            SignIn::Yes => ui.colored_label(GOOD, "Signed in."),
        };
        if !self.sign_in_error.is_empty() { ui.colored_label(BAD, &self.sign_in_error); }
        ui.add_space(18.0);
        self.vise_section(ui);
    }

    fn stations(&mut self, ui: &mut egui::Ui) {
        ui.label("To replace a station, click one of your playlists on the right to copy its link, then paste it into the station's box (Ctrl+V) and press Apply.");
        ui.label("Unticked stations keep the game's own audio.");
        ui.horizontal(|ui| {
            if ui.button("Check links").clicked() { self.check(); }
            if ui.button("Untick all").clicked() { for r in &mut self.model.rows { r.on = false; } }
        });
        ui.add_space(6.0);
        let mut recheck = false;
        egui::Grid::new("stations").num_columns(3).spacing([10.0, 6.0]).striped(true).show(ui, |ui| {
            for i in 0..N {
                let row = &mut self.model.rows[i];
                ui.checkbox(&mut row.on, STATIONS[i].0);
                let edit = ui.add_sized([330.0, 20.0], egui::TextEdit::singleline(&mut row.link).hint_text("paste a playlist link here"));
                if edit.changed() && playlist_id(&row.link).is_some() { row.on = true; recheck = true; }
                match playlist_id(&row.link).map(|id| self.playlists.get(&id)) {
                    Some(Some(Ok((name, total)))) => { ui.colored_label(GOOD, format!("{} ({total} songs)", shortened(name, 24))); }
                    Some(Some(Err(e))) => { ui.colored_label(BAD, e); }
                    Some(None) => { ui.label(""); }
                    None if row.on => { ui.colored_label(BAD, "needs a playlist link"); }
                    None if !row.link.trim().is_empty() => { ui.colored_label(BAD, "not a playlist link"); }
                    None => { ui.label(""); }
                }
                ui.end_row();
            }
        });
        if recheck { self.check(); }
    }
}

/// `name`, cut to `max` characters.
fn shortened(name: &str, max: usize) -> String {
    if name.chars().count() <= max { return name.to_string(); }
    name.chars().take(max - 1).chain(Some('\u{2026}')).collect()
}

const COVER: f32 = 44.0;
const ROW: f32 = 52.0;

impl App {
    /// The player's playlists, beside the stations: a click copies the playlist's link.
    fn playlists_column(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Your playlists").size(18.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(self.sign_in == SignIn::Yes, egui::Button::new("Refresh")).clicked() { self.list(); }
            });
        });
        if self.sign_in == SignIn::No { ui.label("Sign in on the Account tab to see your playlists here."); return; }
        let list = match &self.mine {
            None => { ui.label("Loading your playlists..."); return; }
            Some(Err(e)) => { ui.colored_label(BAD, format!("Could not load your playlists: {e}")); return; }
            Some(Ok(list)) if list.is_empty() => { ui.label("You have no playlists of your own yet."); return; }
            Some(Ok(list)) => list,
        };
        if self.copied.is_empty() { ui.label("Click one to copy its link."); }
        else { ui.add(egui::Label::new(RichText::new(format!("Copied the link to {}. Paste it into a station's box.", shortened(&self.copied, 40))).color(GOOD)).wrap()); }
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Search your playlists").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let wanted = self.filter.trim().to_lowercase();
        let shown: Vec<&spotify::Mine> = list.iter().filter(|p| p.name.to_lowercase().contains(&wanted)).collect();
        let mut clicked = None;
        // only the rows in view are drawn, however many playlists there are
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, rows| {
            for p in &shown[rows] {
                let sense = if p.songs > 0 { egui::Sense::click() } else { egui::Sense::hover() };
                let (rect, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), sense);
                let row = row.on_hover_text(&p.name);
                if row.hovered() && p.songs > 0 {
                    ui.painter().rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                let cover = egui::Rect::from_min_size(rect.min + egui::vec2(4.0, (ROW - COVER) / 2.0), egui::vec2(COVER, COVER));
                match self.covers.get(&p.id) {
                    Some(t) => egui::Image::new(egui::load::SizedTexture::from_handle(t)).corner_radius(4).paint_at(ui, cover),
                    None => { ui.painter().rect_filled(cover, 4.0, ui.visuals().widgets.inactive.weak_bg_fill); }
                }
                let text = egui::Rect::from_min_max(egui::pos2(cover.right() + 10.0, rect.top() + 7.0), rect.max);
                let painter = ui.painter().with_clip_rect(text.intersect(ui.clip_rect()));
                let strong = ui.visuals().strong_text_color();
                painter.text(text.left_top(), egui::Align2::LEFT_TOP, shortened(&p.name, 30), egui::FontId::proportional(14.0), strong);
                painter.text(text.left_top() + egui::vec2(0.0, 21.0), egui::Align2::LEFT_TOP, format!("{} songs", p.songs),
                    egui::FontId::proportional(12.0), ui.visuals().weak_text_color());
                if row.clicked() { clicked = Some((*p).clone()); }
            }
        });
        if let Some(p) = clicked {
            ui.ctx().copy_text(model::link_of(&p.id));
            self.playlists.insert(p.id, Ok((p.name.clone(), p.songs))); // its name shows as soon as the link is pasted
            self.copied = p.name;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::hover());
        theme::gradient(ui.painter(), bar);
        let font = egui::FontId::proportional(28.0);
        let at = bar.left_center() + egui::vec2(18.0, 0.0);
        for shift in [egui::vec2(1.5, 1.5), egui::vec2(0.0, 0.0)] {
            let color = if shift.x > 0.0 { Color32::from_black_alpha(140) } else { Color32::WHITE };
            ui.painter().text(at + shift, egui::Align2::LEFT_CENTER, "VI OPENWORLD RADIO", font.clone(), color);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            for (tab, label) in [(Tab::Stations, "Stations"), (Tab::Customize, "Customize"), (Tab::Account, "Account")] {
                let on = self.tab == tab;
                let text = RichText::new(label).size(17.0).color(if on { theme::TEXT } else { theme::DIM });
                let r = ui.add(egui::Button::new(text).frame(false).min_size(egui::vec2(100.0, 28.0)));
                if r.clicked() { self.tab = tab; }
                if on {
                    let line = egui::Rect::from_min_max(r.rect.left_bottom(), r.rect.right_bottom() + egui::vec2(0.0, 3.0));
                    theme::gradient(ui.painter(), line);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                let (text, color) = match self.sign_in {
                    SignIn::Yes => ("Spotify connected", GOOD),
                    SignIn::Saved => ("Checking sign-in", theme::DIM),
                    SignIn::Working => ("Waiting for Spotify", theme::GOLD),
                    SignIn::No => ("Not signed in", BAD),
                };
                ui.label(RichText::new(text).color(color));
                if self.vise_behind().is_some() {
                    ui.add_space(14.0);
                    let note = egui::Button::new(RichText::new("VISE update available").color(theme::GOLD)).frame(false);
                    if ui.add(note).clicked() { self.tab = Tab::Account; }
                }
            });
        });
        ui.add_space(6.0);
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let (rect, r) = ui.allocate_exact_size(egui::vec2(150.0, 38.0), egui::Sense::click());
            theme::gradient(ui.painter(), rect);
            if r.hovered() { ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside); }
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Apply", egui::FontId::proportional(20.0), Color32::BLACK);
            if r.clicked() { self.apply(); }
            if self.unsaved() { ui.label(RichText::new("Unsaved changes").color(theme::GOLD)); }
            ui.add(egui::Label::new(RichText::new(&self.status.0).color(self.status.1)).wrap());
        });
        ui.add_space(8.0);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        while let Ok(a) = self.answers.try_recv() {
            match a {
                spotify::Answer::SignedIn(Ok(())) => {
                    let fresh = self.sign_in == SignIn::Working;
                    self.sign_in = SignIn::Yes;
                    self.sign_in_error.clear();
                    if fresh { self.check(); }
                    if fresh || !self.mine_asked { self.list(); }
                }
                spotify::Answer::SignedIn(Err(e)) => { self.sign_in = SignIn::No; self.sign_in_error = e; }
                spotify::Answer::Playlist(id, r) => { self.playlists.insert(id, r); }
                spotify::Answer::Mine(r) => {
                    if let Ok(list) = &r {
                        let wanted = list.iter().filter(|p| !p.cover.is_empty() && !self.covers.contains_key(&p.id))
                            .map(|p| (p.id.clone(), p.cover.clone())).collect();
                        let ctx = ui.ctx().clone();
                        spotify::covers(wanted, self.cover_out.clone(), move || ctx.request_repaint());
                    }
                    match &r {
                        Ok(list) => diag::note(&format!("playlists: {}", list.len())),
                        Err(e) => diag::note(&format!("playlists: {e}")),
                    }
                    self.mine = Some(r);
                }
            }
        }
        while let Ok((id, picture)) = self.cover_in.try_recv() {
            let size = [picture.width() as usize, picture.height() as usize];
            let picture = egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
            let texture = ui.ctx().load_texture(format!("cover {id}"), picture, egui::TextureOptions::LINEAR);
            self.covers.insert(id, texture);
            diag::note(&format!("cover shown ({} so far)", self.covers.len()));
        }
        if let Some(Ok(r)) = self.vise_asked.as_ref().map(|a| a.try_recv()) {
            self.vise_latest = Some(r);
            self.vise_asked = None;
        }
        let bare = egui::Frame::new().fill(theme::PANEL);
        egui::Panel::top("head").frame(bare).show(ui, |ui| self.header(ui));
        egui::Panel::bottom("apply").frame(bare).show(ui, |ui| self.footer(ui));
        if self.tab == Tab::Stations {
            let side = egui::Frame::new().fill(theme::PANEL).inner_margin(12.0);
            egui::Panel::right("mine").frame(side).resizable(false).exact_size(300.0).show(ui, |ui| self.playlists_column(ui));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG).inner_margin(14.0)).show(ui, |ui| {
            if !has_plugin(&self.dir) {
                ui.colored_label(BAD, "No VI OpenWorld Radio .asi in the mod folder. Set your plugins folder on the Account tab.");
            }
            if self.dir.join("vi_radio_allstations.asi").is_file() {
                ui.colored_label(BAD, "Delete vi_radio_allstations.asi (from beta 1 or 2) from your plugins folder, or it may load instead.");
            }
            egui::ScrollArea::vertical().id_salt(self.tab as u8).auto_shrink(false).show(ui, |ui| match self.tab {
                Tab::Stations => self.stations(ui),
                Tab::Customize => self.customize(ui),
                Tab::Account => self.account(ui),
            });
        });
    }
}

fn main() -> eframe::Result {
    diag::start();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 780.0]).with_min_inner_size([1080.0, 460.0]).with_title("VI OpenWorld Radio Setup"),
        ..Default::default()
    };
    eframe::run_native("VI OpenWorld Radio Setup", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
