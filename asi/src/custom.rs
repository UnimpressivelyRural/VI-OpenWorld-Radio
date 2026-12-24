// New in VI OpenWorld Radio, written by an AI (Claude).
// Adapts station row and icon code by c4k3ss (setup.rs, icon.rs). MIT, https://github.com/c4k3ss/GTA-VI-Spotify-Radio

//! The player's own names and logos for the game's stations (`name.STATION` / `logo.STATION` in ow_radio_stations.txt).
//!
//! The wheel reads each station's row {hash, name's text key, icon key, ..} through one scan of the game's UI table
//! (setup.rs explains it). That scan is replaced by the same scan which, for a station with a name or logo of the
//! player's, hands out a copy of the row with our keys in it. Nothing in the game's table is written. Our name keys are
//! answered by the text lookup hook (songs.rs), our icon keys by the two icon hooks below, each with a texture and a
//! mip slot of its own (icon.rs has the details). Nothing here runs unless a name or logo is set.
use crate::game::*;
use crate::{hook, icon, log, probe, setup};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::System::Memory::{VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE};

struct Station {
    hash: u32,
    name_key: u32,       // 0: the game's name
    name_obj: usize,     // our text object {vtable, char*}
    model: AtomicU32,    // the station's own name key: its text block is borrowed (songs.rs)
    icon_key: u64,       // 0: the game's icon
    pixels: usize,       // our 256x256 RGBA buffer
    entry: AtomicUsize,  // registry entry, once the texture is in its slot
    slot: AtomicUsize,
    texture: AtomicUsize,
}

static TABLE: OnceLock<Vec<Station>> = OnceLock::new();
static IMAGE: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOOKUP: AtomicUsize = AtomicUsize::new(0);
static ORIG_LOADED: AtomicUsize = AtomicUsize::new(0);
static PATCHES: Mutex<Vec<(usize, Vec<u8>, Vec<u8>)>> = Mutex::new(Vec::new());
static ICONS_IN: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);

fn stations() -> &'static [Station] { TABLE.get().map(|t| t.as_slice()).unwrap_or(&[]) }

/// songs.rs's text lookup: (our text object, the station's own name key) for one of our name keys.
pub fn text_for(key: u32) -> Option<(usize, u32)> {
    stations().iter().find(|s| s.name_key == key && key != 0).map(|s| (s.name_obj, s.model.load(Ordering::Relaxed)))
}

/// setup.rs's scan of the UI table, with our keys put into the copy for the player's stations.
unsafe extern "system" fn row_scan(rows: usize, count: u16, hash: u32, out: usize) {
    let mut e = rows;
    for _ in 0..count {
        if rd(e) == hash {
            setup::copy_row(e, out);
            if let Some(s) = stations().iter().find(|s| s.hash == hash) {
                if s.name_key != 0 {
                    s.model.store(rd(e + 4), Ordering::Relaxed);
                    core::ptr::write_unaligned((out + 4) as *mut u32, s.name_key);
                }
                if s.entry.load(Ordering::Acquire) != 0 { core::ptr::write_unaligned((out + 8) as *mut u64, s.icon_key); }
            }
            return;
        }
        e += 0x18;
    }
    core::ptr::write_unaligned((out + 4) as *mut u32, setup::NO_TEXT);
}

fn entry_of(key: u64) -> usize {
    stations().iter().find(|s| s.icon_key == key && key != 0).map_or(0, |s| s.entry.load(Ordering::Acquire))
}
fn from_site(ret: usize, sites: &[usize]) -> bool { sites.contains(&ret.wrapping_sub(IMAGE.load(Ordering::Relaxed))) }

unsafe extern "system" fn lookup_hook(key: u64, a2: u64, ret: usize) -> u64 {
    let e = entry_of(key);
    if e != 0 && from_site(ret, &icon::LOOKUP_SITES) { return e as u64; }
    let f: unsafe extern "system" fn(u64, u64) -> u64 = std::mem::transmute(ORIG_LOOKUP.load(Ordering::Relaxed));
    f(key, a2)
}
unsafe extern "system" fn loaded_hook(obj: u64, a2: u64, ret: usize) -> u64 {
    if from_site(ret, &icon::LOADED_SITES) && entry_of(rq(obj as usize + 8) as u64) != 0 { return 1; }
    let f: unsafe extern "system" fn(u64, u64) -> u64 = std::mem::transmute(ORIG_LOADED.load(Ordering::Relaxed));
    f(obj, a2)
}

unsafe fn page() -> usize { VirtualAlloc(std::ptr::null(), 0x40000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as usize }

/// Read the settings, decode the logos, put the hooks in. Called once, from the start-up thread.
unsafe fn install(image: usize) {
    let wanted = crate::spotify::custom();
    if wanted.is_empty() { return; }
    IMAGE.store(image, Ordering::SeqCst);
    icon::tls_ready(image);
    let vt = songs_vtable(image);
    let logos_ok = icon::linear_layout_ok(image);
    let mut table = Vec::new();
    for (i, (hash, name, logo)) in wanted.iter().enumerate() {
        let mut s = Station { hash: *hash, name_key: 0, name_obj: 0, model: AtomicU32::new(0), icon_key: 0, pixels: 0,
            entry: AtomicUsize::new(0), slot: AtomicUsize::new(0), texture: AtomicUsize::new(0) };
        if !name.is_empty() {
            match vt {
                Some(vt) => {
                    // the object at the start of a page of its own, the text after it
                    let data = page();
                    if data != 0 {
                        core::ptr::write_unaligned(data as *mut usize, vt);
                        core::ptr::write_unaligned((data + 8) as *mut usize, data + 0x100);
                        crate::songs::write_buf(data + 0x100, name);
                        s.name_obj = data;
                        s.name_key = crate::songs::joaat(&format!("vi_radio_name_{hash:08x}"));
                    }
                }
                None => log("custom: station names are not available in this game session"),
            }
        }
        if !logo.is_empty() && logos_ok {
            let path = crate::our_dir().join(logo);
            let key = icon::OWN_KEY.wrapping_add(1 + i as u64);
            let pixels = std::fs::read(&path).map_err(|e| e.to_string())
                .and_then(|data| crate::art::decode_icon(&data).map_err(|e| e.to_string())?.ok_or_else(|| "not a usable picture".into()));
            match pixels {
                Ok(px) if icon::lookup(image, key) == 0 => {
                    let buf = page();
                    if buf != 0 {
                        std::ptr::copy_nonoverlapping(px.as_ptr(), buf as *mut u8, icon::PIXELS);
                        s.pixels = buf;
                        s.icon_key = key;
                    }
                }
                Ok(_) => log("custom: the game already uses that icon key; logo skipped"),
                Err(e) => log(&format!("custom: {}: {e}", crate::log_path(&path))),
            }
        }
        if s.name_key != 0 || s.icon_key != 0 { table.push(s); }
    }
    if table.is_empty() { return; }
    let (names, logos) = (table.iter().filter(|s| s.name_key != 0).count(), table.iter().filter(|s| s.icon_key != 0).count());
    let _ = TABLE.set(table);
    let Some(mut at) = hook::near_page(image) else { log("custom: no free page near the image"); return };
    if let Err(e) = hook::replace(&mut at, image + setup::FN_ROW_SCAN, setup::ROW_SCAN_LEN, &setup::ROW_SCAN_SHA256, row_scan as *const () as usize, &PATCHES) {
        log(&format!("custom: {e}; the game's names and logos stay"));
        return;
    }
    if logos > 0 {
        let hooked = hook::detour(&mut at, image + probe::FN_LOOKUP, &icon::PRO_LOOKUP, lookup_hook as *const () as usize, true, &ORIG_LOOKUP, &PATCHES)
            .and_then(|_| hook::detour(&mut at, image + icon::FN_LOADED, &icon::PRO_LOADED, loaded_hook as *const () as usize, true, &ORIG_LOADED, &PATCHES));
        match hooked {
            Ok(_) => ICONS_IN.store(true, Ordering::SeqCst),
            Err(e) => log(&format!("custom: {e}; no custom logos")),
        }
    }
    let r = radio_object(image);
    if r != 0 { set_changed(r); }
    log(&format!("custom: {names} station names and {logos} logos set up"));
}

unsafe fn songs_vtable(image: usize) -> Option<usize> {
    if !crate::songs::name_in() { return None; }
    Some(image + crate::songs::VT_TEXT) // songs.rs checked it before hooking
}

/// The start-up thread calls this a few times a second: install once, then make each logo's texture when the game's own
/// icons are loaded (one per call), and check that our slots stay ours.
pub unsafe fn tick(image: usize) {
    if !DONE.swap(true, Ordering::SeqCst) { install(image); }
    if !ICONS_IN.load(Ordering::SeqCst) { return; }
    icon::tls_ready(image);
    for s in stations().iter().filter(|s| s.icon_key != 0) {
        let slot = s.slot.load(Ordering::SeqCst);
        if slot != 0 {
            if s.entry.load(Ordering::SeqCst) != 0 && !icon::slot_intact(slot, s.texture.load(Ordering::SeqCst)) {
                s.entry.store(0, Ordering::SeqCst);
                log("custom: a logo's texture slot changed under us; the game's icon is back");
                let r = radio_object(image);
                if r != 0 { set_changed(r); }
            }
            continue;
        }
        if !icon::game_icons_loaded(image) { return; }
        let texture = icon::create_over(image, s.pixels, s.icon_key);
        let made = if texture == 0 || icon::view_record(texture) == 0 { Err("texture creation failed".to_string()) }
                   else { icon::make_entry(image, texture) };
        match made {
            Ok((entry, slot)) => {
                s.texture.store(texture, Ordering::SeqCst);
                s.slot.store(slot, Ordering::SeqCst);
                s.entry.store(entry, Ordering::Release);
                let r = radio_object(image);
                if r != 0 { set_changed(r); }
                log(&format!("custom: logo ready for station {:#010x}", s.hash));
            }
            Err(e) => { s.slot.store(1, Ordering::SeqCst); log(&format!("custom: {e}; that station keeps the game's icon")); }
        }
        return;
    }
}

/// Live unloads only (see DllMain).
pub unsafe fn teardown() {
    for s in stations() { s.entry.store(0, Ordering::SeqCst); }
    let n = hook::undo_detours(&PATCHES);
    if n > 0 { log(&format!("custom: {n} hooks removed")); }
}
