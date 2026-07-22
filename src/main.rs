// GBFRER Transmarvel Wrightstone Picker - native GUI (egui/eframe)
// Fully offline. Rewrites this mod's own item_pendulum.tbl / gacha_lot.tbl /
// gacha_rate_group.tbl in place (the same edits build.ps1 makes via SQL, done as
// direct byte patches) so Transmarvel forges only the wrightstone(s) you pick,
// split evenly. Can launch the game through Reloaded-II.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};

mod data;
use data::{MAINS, TRAITS, SLOTS, POOLS, RATE_GROUP, STONE_NAMES, PER_TYPE};

// ---------- embedded pristine (vanilla) base tables ----------
const BASE_ITEM_PENDULUM:   &[u8] = include_bytes!("../base/item_pendulum.tbl");
const BASE_GACHA_LOT:       &[u8] = include_bytes!("../base/gacha_lot.tbl");
const BASE_GACHA_RATE_GROUP:&[u8] = include_bytes!("../base/gacha_rate_group.tbl");
const BASE_GACHA:           &[u8] = include_bytes!("../base/gacha.tbl");
const MODCONFIG_JSON:       &str  = include_str!("../dist/ModConfig.json");
const WINDOW_ICON:          &[u8] = include_bytes!("../icon_256.rgba");

// gacha.tbl Key of the Transmarvel (tier-4) forge — the one with the 75/25 gem/wrightstone split.
const TRANSMARVEL_GACHA: u32 = 0xFA21E311;

// Fixed max-stone level shape (the legit _0131 "perfect" grade): main 20 / sub 15 / sub 10.
const LV_MAIN: i32 = 20;
const LV_SUB1: i32 = 15;
const LV_SUB2: i32 = 10;

// Each of the 4 wrightstone types has PER_TYPE (3) droppable slots -> 12 total.
const MAX_STONES: usize = 12;

// ---------- .tbl helpers ----------
// Every table here is: 8-byte row count (u64 LE) then fixed-size rows; each column
// is a 4-byte field in header order. Values in hash_string columns are string hashes.
#[inline] fn u32le(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline] fn put_u32(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
#[inline] fn put_i32(b: &mut [u8], o: usize, v: i32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
#[inline] fn row_count(b: &[u8]) -> usize { u32le(b, 0) as usize } // low 32 bits of the u64 count

// item_pendulum row = 56 bytes.
//  +0 SubSkill1  +4 SubSkill2  +8 LvSub1  +12 LvSub2  +16 WSub1  +20 WSub2
//  +24 S1Lot  +28 S2Lot  +32 Key  +36 MainSkill  +40 LvPrimary  +44 PLot
//  +48 QuestExBaseDataId  +52 SortOrder
fn pin_pendulum(ip: &mut [u8], key: u32, main: u32, sub1: u32, sub2: u32) {
    let n = row_count(ip);
    for r in 0..n {
        let o = 8 + r * 56;
        if u32le(ip, o + 32) == key {
            put_u32(ip, o + 0, sub1); put_i32(ip, o + 8, LV_SUB1); put_i32(ip, o + 16, 0); put_i32(ip, o + 24, 0);
            put_u32(ip, o + 4, sub2); put_i32(ip, o + 12, LV_SUB2); put_i32(ip, o + 20, 0); put_i32(ip, o + 28, 0);
            put_u32(ip, o + 36, main); put_i32(ip, o + 40, LV_MAIN); put_i32(ip, o + 44, 0);
            return;
        }
    }
}

// gacha_lot row = 28 bytes.  +0 QMin +4 QMax +8 Key(pool) +12 ItemId +16 Weight +20 TraitLevel +24 NeedsER
// gacha_rate_group row = 16 bytes.  +0 Key(group) +4 GachaLotId(pool) +8 Weight +12 Unk4(ER gate)
fn set_rate_weight(grg: &mut [u8], group: u32, pool: u32, weight: i32) {
    let n = row_count(grg);
    for r in 0..n {
        let o = 8 + r * 16;
        if u32le(grg, o + 0) == group && u32le(grg, o + 4) == pool {
            put_i32(grg, o + 8, weight);
            put_i32(grg, o + 12, 0); // drop any Endless-Ragnarok gate on the pool
            return;
        }
    }
}

// Build the three patched tables for the chosen stones (max SLOTS.len()).
// Even split: rate-group weight per pool = (active slots in pool) * K; each active
// gacha_lot entry = equal weight; unused entries in these pools = 0. => 1/N each.
fn build_tables(stones: &[Stone]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut ip = BASE_ITEM_PENDULUM.to_vec();
    let mut gl = BASE_GACHA_LOT.to_vec();
    let mut grg = BASE_GACHA_RATE_GROUP.to_vec();

    // Assign each stone to the next free slot of ITS OWN family (matching main) so the
    // stone's item name always matches its main trait. A stone whose family is already
    // full (PER_TYPE used) finds no slot and is skipped.
    let mut slot_used = vec![false; SLOTS.len()];
    let mut used: Vec<(u32, u32)> = Vec::new(); // active (pool, pendulum-key)
    for s in stones.iter().take(MAX_STONES) {
        if let Some((si, &(pend, pool, _fam))) =
            SLOTS.iter().enumerate().find(|(i, sl)| sl.2 == s.main && !slot_used[*i])
        {
            slot_used[si] = true;
            pin_pendulum(&mut ip, pend, MAINS[s.main].1, TRAITS[s.sub1].1, TRAITS[s.sub2].1);
            used.push((pool, pend));
        }
    }

    // normalize EVERY entry that lives in one of the 3 Transmarvel pools:
    //    active -> weight 50, everything else in those pools -> 0 (and clear ER)
    let gn = row_count(&gl);
    let mut pool_active = [0i32; 3];
    for r in 0..gn {
        let o = 8 + r * 28;
        let key = u32le(&gl, o + 8);
        if let Some(pidx) = POOLS.iter().position(|&p| p == key) {
            let itemid = u32le(&gl, o + 12);
            let is_used = used.iter().any(|&(pool, pend)| pool == key && pend == itemid);
            put_i32(&mut gl, o + 16, if is_used { 50 } else { 0 });
            put_i32(&mut gl, o + 24, 0);
            if is_used { pool_active[pidx] += 1; }
        }
    }

    // 3) route the Transmarvel wrightstone rate-group entirely into the active pools
    for (pidx, &pool) in POOLS.iter().enumerate() {
        set_rate_weight(&mut grg, RATE_GROUP, pool, pool_active[pidx] * 5000);
    }

    (ip, gl, grg)
}

// gacha.tbl: 48-byte rows.  +0 GemChancePercent  +4 WrightstoneChancePercent  +8 Key
// When enabled, force the Transmarvel tier to 0% gem / 100% wrightstone so every forge
// gives one of your picked stones instead of a random sigil. Other tiers are untouched.
fn patched_gacha(wrightstone_only: bool) -> Vec<u8> {
    let mut g = BASE_GACHA.to_vec();
    if wrightstone_only {
        let n = row_count(&g);
        for r in 0..n {
            let o = 8 + r * 48;
            if u32le(&g, o + 8) == TRANSMARVEL_GACHA {
                put_u32(&mut g, o + 0, 0);   // gem/sigil chance -> 0%
                put_u32(&mut g, o + 4, 100); // wrightstone chance -> 100%
                break;
            }
        }
    }
    g
}

// ---------- model ----------
#[derive(Clone)]
struct Stone { main: usize, sub1: usize, sub2: usize, editing: bool }

fn first_sub(exclude: &[u32]) -> usize {
    TRAITS.iter().position(|t| !exclude.contains(&t.1)).unwrap_or(0)
}
fn new_stone(main: usize) -> Stone {
    let main = main.min(MAINS.len() - 1);
    let mh = MAINS[main].1;
    let sub1 = first_sub(&[mh]);
    let sub2 = first_sub(&[mh, TRAITS[sub1].1]);
    Stone { main, sub1, sub2, editing: true }
}

// per-wrightstone-type count of how many stones the user has of each main
fn type_counts(stones: &[Stone]) -> Vec<usize> {
    let mut c = vec![0usize; MAINS.len()];
    for s in stones { if s.main < c.len() { c[s.main] += 1; } }
    c
}
// which stones actually get a slot (first PER_TYPE of each family, capped at MAX_STONES)
fn active_flags(stones: &[Stone]) -> Vec<bool> {
    let mut seen = vec![0usize; MAINS.len()];
    stones.iter().enumerate().map(|(i, s)| {
        if i >= MAX_STONES { return false; }
        let r = seen[s.main]; seen[s.main] += 1;
        r < PER_TYPE
    }).collect()
}
// keep a stone's subs valid: a sub can never be the stone's OWN main (the roll pool
// excludes it), but the two sub slots roll independently, so the SAME trait at two
// levels is a legit stone (e.g. Dread Wrightstone: Stun Power 20 + Supp DMG 15 + Supp DMG 10).
fn normalize(s: &mut Stone) {
    let mh = MAINS[s.main].1;
    if TRAITS[s.sub1].1 == mh { s.sub1 = first_sub(&[mh]); }
    if TRAITS[s.sub2].1 == mh { s.sub2 = first_sub(&[mh]); }
}
fn summary(s: &Stone) -> String {
    format!("{} Lv{}   +   {} Lv{}   +   {} Lv{}",
        MAINS[s.main].0, LV_MAIN, TRAITS[s.sub1].0, LV_SUB1, TRAITS[s.sub2].0, LV_SUB2)
}

// ---------- app ----------
struct DepReport { located: bool, ok: bool, items: Vec<(String, bool)> }

struct App {
    stones: Vec<Stone>,
    wrightstone_only: bool,
    reloaded_path: String,
    game_path: String,
    status: String,
    exe_dir: PathBuf,
    dep: DepReport,
    logo: Option<egui::TextureHandle>,
}

impl App {
    fn new() -> Self {
        let exe_dir = std::env::current_exe().ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let (mut reloaded_path, mut game_path) = autodetect();
        let mut stones: Vec<Stone> = Vec::new();
        let mut wrightstone_only = true; // default: skip sigils, always forge a wrightstone

        let cfg = exe_dir.join("picker_settings.json");
        if let Ok(txt) = fs::read_to_string(&cfg) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')) {
                if let Some(p) = v.get("reloaded_path").and_then(|x| x.as_str()) { if !p.is_empty() { reloaded_path = p.to_string(); } }
                if let Some(p) = v.get("game_path").and_then(|x| x.as_str()) { if !p.is_empty() { game_path = p.to_string(); } }
                if let Some(b) = v.get("wrightstone_only").and_then(|x| x.as_bool()) { wrightstone_only = b; }
                if let Some(arr) = v.get("stones").and_then(|x| x.as_array()) {
                    for e in arr {
                        let main = e.get("main").and_then(|x| x.as_str())
                            .and_then(|nm| MAINS.iter().position(|m| m.0 == nm)).unwrap_or(0);
                        let mh = MAINS[main].1;
                        let sub1 = e.get("sub1").and_then(|x| x.as_str())
                            .and_then(|nm| TRAITS.iter().position(|t| t.0 == nm)).unwrap_or_else(|| first_sub(&[mh]));
                        let sub2 = e.get("sub2").and_then(|x| x.as_str())
                            .and_then(|nm| TRAITS.iter().position(|t| t.0 == nm)).unwrap_or_else(|| first_sub(&[mh, TRAITS[sub1].1]));
                        let mut s = Stone { main, sub1, sub2, editing: false };
                        normalize(&mut s);
                        stones.push(s);
                    }
                }
            }
        }
        stones.truncate(MAX_STONES);
        if stones.is_empty() { stones.push(new_stone(1)); } // default: Dread (Stun Power)
        ensure_installed(&exe_dir, &stones, wrightstone_only);
        Self { stones, wrightstone_only, reloaded_path, game_path,
            status: "Add the wrightstone(s) you want Transmarvel to forge, then Apply.".into(),
            exe_dir, dep: check_deps(), logo: None }
    }

    fn save_config(&self) {
        let stones: Vec<serde_json::Value> = self.stones.iter().map(|s| serde_json::json!({
            "main": MAINS[s.main].0, "sub1": TRAITS[s.sub1].0, "sub2": TRAITS[s.sub2].0
        })).collect();
        let v = serde_json::json!({ "reloaded_path": self.reloaded_path, "game_path": self.game_path, "wrightstone_only": self.wrightstone_only, "stones": stones });
        let _ = fs::write(self.exe_dir.join("picker_settings.json"), serde_json::to_string_pretty(&v).unwrap_or_default());
    }

    fn apply(&mut self) -> std::io::Result<()> {
        let dir = self.exe_dir.join("GBFR").join("data").join("system").join("table");
        fs::create_dir_all(&dir)?;
        let (ip, gl, grg) = build_tables(&self.stones);
        fs::write(dir.join("item_pendulum.tbl"), ip)?;
        fs::write(dir.join("gacha_lot.tbl"), gl)?;
        fs::write(dir.join("gacha_rate_group.tbl"), grg)?;
        fs::write(dir.join("gacha.tbl"), patched_gacha(self.wrightstone_only))?;
        self.save_config();
        Ok(())
    }

    fn do_apply(&mut self) {
        match self.apply() {
            Ok(()) => self.status = "Applied. Enable ONLY this mod in Reloaded-II, then (re)launch the game.".into(),
            Err(e) => self.status = format!("Could not write tables: {e}. Is the game running / folder read-only?"),
        }
    }

    fn run_game(&mut self) {
        if let Err(e) = self.apply() { self.status = format!("Could not write tables: {e}"); return; }
        let reloaded_ok = !self.reloaded_path.is_empty() && Path::new(&self.reloaded_path).exists();
        if !reloaded_ok {
            self.status = "Picks applied & saved. Reloaded-II.exe not found - set its path below (Browse), or launch the game through Reloaded-II yourself.".into();
            return;
        }
        let mut cmd = std::process::Command::new(&self.reloaded_path);
        if !self.game_path.is_empty() && Path::new(&self.game_path).exists() {
            cmd.arg("--launch").arg(&self.game_path);
        }
        match cmd.spawn() {
            Ok(_) => self.status = if self.game_path.is_empty() {
                "Applied. Opened Reloaded-II - press Launch there.".into()
            } else {
                "Applied & launching the game through Reloaded-II...".into()
            },
            Err(e) => self.status = format!("Applied, but couldn't start Reloaded-II: {e}. Launch it yourself."),
        }
    }
}

// ---------- Reloaded integration (same as the summon picker) ----------
fn mods_dir() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    let cfg = Path::new(&appdata).join("Reloaded-Mod-Loader-II").join("ReloadedII.json");
    let txt = fs::read_to_string(&cfg).ok()?;
    let v: serde_json::Value = serde_json::from_str(txt.trim_start_matches('\u{feff}')).ok()?;
    v.get("ModConfigDirectory").and_then(|x| x.as_str()).map(PathBuf::from)
}

fn check_deps() -> DepReport {
    let mods = mods_dir();
    let has = |id: &str| -> bool { mods.as_ref().map(|m| m.join(id).join("ModConfig.json").exists()).unwrap_or(false) };
    let core = "gbfrelink.utility.manager";
    let mut items = vec![(core.to_string(), has(core))];
    if let Some(m) = &mods {
        if let Ok(txt) = fs::read_to_string(m.join(core).join("ModConfig.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')) {
                if let Some(arr) = v.get("ModDependencies").and_then(|x| x.as_array()) {
                    for d in arr.iter().filter_map(|x| x.as_str()) { items.push((d.to_string(), has(d))); }
                }
            }
        }
    }
    DepReport { ok: items.iter().all(|(_, f)| *f), located: mods.is_some(), items }
}

fn ensure_installed(exe_dir: &Path, stones: &[Stone], wrightstone_only: bool) {
    let mc = exe_dir.join("ModConfig.json");
    if !mc.exists() { let _ = fs::write(&mc, MODCONFIG_JSON); }
    let dir = exe_dir.join("GBFR").join("data").join("system").join("table");
    if !dir.join("item_pendulum.tbl").exists() && fs::create_dir_all(&dir).is_ok() {
        let (ip, gl, grg) = build_tables(stones);
        let _ = fs::write(dir.join("item_pendulum.tbl"), ip);
        let _ = fs::write(dir.join("gacha_lot.tbl"), gl);
        let _ = fs::write(dir.join("gacha_rate_group.tbl"), grg);
        let _ = fs::write(dir.join("gacha.tbl"), patched_gacha(wrightstone_only));
    }
}

fn autodetect() -> (String, String) {
    let mut reloaded = String::new();
    let mut game = String::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let cfg = Path::new(&appdata).join("Reloaded-Mod-Loader-II").join("ReloadedII.json");
        if let Ok(txt) = fs::read_to_string(&cfg) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')) {
                if let Some(lp) = v.get("LauncherPath").and_then(|x| x.as_str()) { reloaded = lp.to_string(); }
                if let Some(acd) = v.get("ApplicationConfigDirectory").and_then(|x| x.as_str()) {
                    if let Ok(rd) = fs::read_dir(acd) {
                        for e in rd.flatten() {
                            let ac = e.path().join("AppConfig.json");
                            if let Ok(t) = fs::read_to_string(&ac) {
                                if let Ok(j) = serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')) {
                                    let loc = j.get("AppLocation").and_then(|x| x.as_str()).unwrap_or("");
                                    let id = j.get("AppId").and_then(|x| x.as_str()).unwrap_or("");
                                    if id.to_lowercase().contains("granblue") || loc.to_lowercase().contains("granblue") {
                                        game = loc.to_string(); break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if reloaded.is_empty() {
        for c in ["F:\\Reloaded-II\\Reloaded-II.exe", "C:\\Reloaded-II\\Reloaded-II.exe", "D:\\Reloaded-II\\Reloaded-II.exe"] {
            if Path::new(c).exists() { reloaded = c.to_string(); break; }
        }
    }
    (reloaded, game)
}

// ---------- style (crystal palette, same as summon picker) ----------
const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x8b, 0x7c, 0xf0);
const MUTED:  egui::Color32 = egui::Color32::from_rgb(0x8b, 0x92, 0xa0);
const CARD:   egui::Color32 = egui::Color32::from_rgb(0x1e, 0x20, 0x2a);
const LINE:   egui::Color32 = egui::Color32::from_rgb(0x2d, 0x32, 0x41);

fn setup_style(ctx: &egui::Context) {
    use egui::{Color32, CornerRadius, Stroke};
    let cr = CornerRadius::same(7);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::new(21.0, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::new(14.5, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::new(14.5, egui::FontFamily::Proportional));

        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::from_rgb(0x14, 0x15, 0x1c);
        v.window_fill = v.panel_fill;
        v.override_text_color = Some(Color32::from_rgb(0xdf, 0xe3, 0xea));
        v.faint_bg_color = CARD;
        v.extreme_bg_color = Color32::from_rgb(0x0e, 0x0f, 0x15);
        v.window_corner_radius = CornerRadius::same(10);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x8b, 0x7c, 0xf0, 96);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        let widget = Color32::from_rgb(0x28, 0x2c, 0x38);
        let hover  = Color32::from_rgb(0x32, 0x37, 0x46);
        let active = Color32::from_rgb(0x3b, 0x41, 0x53);
        let text   = Color32::from_rgb(0xdf, 0xe3, 0xea);
        for (w, fill) in [
            (&mut v.widgets.noninteractive, CARD),
            (&mut v.widgets.inactive, widget),
            (&mut v.widgets.hovered, hover),
            (&mut v.widgets.active, active),
            (&mut v.widgets.open, hover),
        ] {
            w.bg_fill = fill; w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, LINE);
            w.corner_radius = cr;
            w.fg_stroke = Stroke::new(1.0, text);
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x6b, 0x5f, 0xc0));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        style.visuals = v;
    });
}

// A combo-box-looking trigger button: left-aligned label + right chevron.
fn combo_trigger(ui: &mut egui::Ui, width: f32, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 28.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let vis = ui.style().interact(&resp);
        ui.painter().rect(rect, vis.corner_radius, vis.bg_fill, vis.bg_stroke, egui::StrokeKind::Inside);
        let c = vis.text_color();
        ui.painter().text(egui::pos2(rect.left() + 10.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(14.5), c);
        // down-chevron (painted, so it renders regardless of font glyph coverage)
        let cx = rect.right() - 13.0;
        let cy = rect.center().y;
        ui.painter().add(egui::Shape::convex_polygon(
            vec![egui::pos2(cx - 4.5, cy - 2.5), egui::pos2(cx + 4.5, cy - 2.5), egui::pos2(cx, cy + 3.0)],
            c, egui::Stroke::NONE,
        ));
    }
    resp
}

// A dropdown you can type into. `items` = (value index, label), already filtered.
// For long lists (>8) a search field is pinned at the top; the list scrolls under it.
fn searchable_combo(ui: &mut egui::Ui, id_salt: (&'static str, usize), width: f32, items: &[(usize, &'static str)], selected: &mut usize, cur_label: &str) {
    let popup_id = ui.make_persistent_id(id_salt);
    let q_id = popup_id.with("q");
    let focus_id = popup_id.with("focus");

    let resp = combo_trigger(ui, width, cur_label);
    if resp.clicked() {
        // opening (or toggling): start with a fresh filter and grab keyboard focus
        ui.ctx().data_mut(|d| { d.insert_temp(q_id, String::new()); d.insert_temp(focus_id, true); });
    }

    egui::Popup::menu(&resp)
        .id(popup_id)
        .width(width)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut q: String = ui.ctx().data(|d| d.get_temp(q_id).unwrap_or_default());
            if items.len() > 8 {
                let te = ui.add(egui::TextEdit::singleline(&mut q).hint_text("type to filter\u{2026}").desired_width(width));
                let want = ui.ctx().data_mut(|d| { let f = d.get_temp::<bool>(focus_id).unwrap_or(false); if f { d.insert_temp(focus_id, false); } f });
                if want { te.request_focus(); }
                ui.separator();
            }
            let needle = q.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                let mut shown = 0;
                for &(idx, label) in items {
                    if needle.is_empty() || label.to_lowercase().contains(&needle) {
                        shown += 1;
                        if ui.selectable_label(*selected == idx, label).clicked() {
                            *selected = idx;
                            egui::Popup::close_id(ui.ctx(), popup_id);
                        }
                    }
                }
                if shown == 0 { ui.weak("(no match)"); }
            });
            ui.ctx().data_mut(|d| d.insert_temp(q_id, q));
        });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        use egui::{Color32, CornerRadius, Margin, Stroke, RichText};
        enum Act { None, Apply, Run, Save, Recheck, Add, Remove(usize), Edit(usize), SaveStone(usize) }
        let mut act = Act::None;

        if self.logo.is_none() {
            let img = egui::ColorImage::from_rgba_unmultiplied([256, 256], WINDOW_ICON);
            self.logo = Some(ui.ctx().load_texture("logo", img, egui::TextureOptions::LINEAR));
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
        // Breathing room so nothing touches the window frame (modern gutter).
        egui::Frame::NONE.inner_margin(egui::Margin { left: 24, right: 18, top: 6, bottom: 10 }).show(ui, |ui| {
            ui.add_space(12.0);

            // header
            ui.horizontal(|ui| {
                if let Some(t) = &self.logo {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), egui::vec2(48.0, 48.0))));
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.heading("GBFRER Transmarvel Wrightstone Picker");
                    ui.label(RichText::new("Choose exactly which wrightstone(s) Transmarvel forges - all legit rolls.").color(MUTED));
                });
            });
            ui.add_space(10.0);

            // dependency banner
            let (fill, msg) = if !self.dep.located {
                (Color32::from_rgb(0x40, 0x36, 0x1c), "Couldn't find Reloaded-II's Mods folder to check requirements.".to_string())
            } else if self.dep.ok {
                (Color32::from_rgb(0x17, 0x32, 0x26), "Loader ready - gbfrelink.utility.manager and its dependencies are installed.".to_string())
            } else {
                let miss: Vec<_> = self.dep.items.iter().filter(|(_, f)| !*f).map(|(n, _)| n.clone()).collect();
                (Color32::from_rgb(0x44, 0x22, 0x24), format!("Missing: {}  -  install it or the mod won't load.", miss.join(", ")))
            };
            egui::Frame::group(ui.style()).fill(fill).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| { ui.label(RichText::new(msg).strong()); });
                ui.collapsing("Requirement details", |ui| {
                    for (n, f) in &self.dep.items {
                        ui.horizontal(|ui| {
                            let (c, m) = if *f { (Color32::from_rgb(0x7b, 0xd6, 0x9a), "installed") } else { (Color32::from_rgb(0xe8, 0x92, 0x92), "MISSING ") };
                            ui.label(RichText::new(m).color(c).strong());
                            ui.label(RichText::new(n).monospace().color(MUTED));
                        });
                    }
                    if ui.button("Re-check").clicked() { act = Act::Recheck; }
                });
            });
            ui.add_space(12.0);

            // add button
            ui.horizontal(|ui| {
                let can_add = self.stones.len() < MAX_STONES;
                let add = egui::Button::new(RichText::new("  +  Add wrightstone  ").color(Color32::WHITE).strong()).fill(ACCENT).min_size(egui::vec2(200.0, 32.0));
                if ui.add_enabled(can_add, add).clicked() { act = Act::Add; }
                if !can_add {
                    ui.label(RichText::new("all slots full (3 per type)").color(MUTED));
                }
            });
            ui.add_space(8.0);

            // stone cards
            let flags = active_flags(&self.stones);
            for (i, s) in self.stones.iter_mut().enumerate() {
                normalize(s);
                egui::Frame::group(ui.style()).fill(CARD).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(9)).inner_margin(Margin::same(11)).show(ui, |ui| {
                    if s.editing {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(STONE_NAMES[s.main]).size(15.5).strong().color(ACCENT));
                            ui.label(RichText::new("— editing").color(MUTED));
                        });
                        ui.add_space(6.0);
                        egui::Grid::new(("edit", i)).num_columns(2).spacing([12.0, 10.0]).min_col_width(70.0).show(ui, |ui| {
                            // main
                            ui.label(RichText::new("Main  Lv20").color(MUTED));
                            let main_items: Vec<(usize, &str)> = MAINS.iter().enumerate().map(|(k, m)| (k, m.0)).collect();
                            let main_label = MAINS[s.main].0;
                            searchable_combo(ui, ("wmain", i), 300.0, &main_items, &mut s.main, main_label);
                            ui.end_row();
                            normalize(s);
                            let mh = MAINS[s.main].1;
                            // sub1
                            ui.label(RichText::new("2nd   Lv15").color(MUTED));
                            let sub1_items: Vec<(usize, &str)> = TRAITS.iter().enumerate().filter(|(_, t)| t.1 != mh).map(|(k, t)| (k, t.0)).collect();
                            let sub1_label = TRAITS[s.sub1].0;
                            searchable_combo(ui, ("wsub1", i), 300.0, &sub1_items, &mut s.sub1, sub1_label);
                            ui.end_row();
                            // sub2 — any eligible trait; may duplicate sub1 (legit, e.g. Supp DMG 15 + Supp DMG 10)
                            ui.label(RichText::new("3rd   Lv10").color(MUTED));
                            let sub2_items: Vec<(usize, &str)> = TRAITS.iter().enumerate().filter(|(_, t)| t.1 != mh).map(|(k, t)| (k, t.0)).collect();
                            let sub2_label = TRAITS[s.sub2].0;
                            searchable_combo(ui, ("wsub2", i), 300.0, &sub2_items, &mut s.sub2, sub2_label);
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let save = egui::Button::new(RichText::new("Save").strong()).min_size(egui::vec2(90.0, 30.0));
                            if ui.add(save).clicked() { act = Act::SaveStone(i); }
                            if ui.button("Remove").clicked() { act = Act::Remove(i); }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(STONE_NAMES[s.main]).color(ACCENT).strong().size(15.5));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Remove").clicked() { act = Act::Remove(i); }
                                if ui.button("Edit").clicked() { act = Act::Edit(i); }
                            });
                        });
                        ui.add_space(3.0);
                        ui.label(RichText::new(summary(s)).size(15.0).strong());
                        if !flags[i] {
                            ui.add_space(2.0);
                            ui.label(RichText::new(format!("\u{26a0} This type already has {PER_TYPE} variants \u{2014} this one won't drop. Change its main or remove it."))
                                .color(Color32::from_rgb(0xe8, 0x92, 0x92)));
                        }
                    }
                });
                ui.add_space(8.0);
            }

            // distribution message (only stones that actually get a slot count)
            let total_active = flags.iter().filter(|&&a| a).count();
            ui.add_space(2.0);
            egui::Frame::group(ui.style()).fill(Color32::from_rgb(0x17, 0x22, 0x32)).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
                let txt = if total_active == 0 {
                    "Add at least one wrightstone above.".to_string()
                } else if total_active == 1 {
                    "You will get 100% of this wrightstone from Transmarvel (it's the only one).".to_string()
                } else {
                    format!("You will get {:.1}% of each wrightstone from Transmarvel (split evenly across {} stones).", 100.0 / total_active as f32, total_active)
                };
                ui.label(RichText::new(txt).strong());
                ui.label(RichText::new(format!("Up to {PER_TYPE} variants per type (Dread / Vitality / Fortification / Sequestration).")).color(MUTED).size(12.5));
            });
            ui.add_space(10.0);

            // wrightstone-only toggle
            egui::Frame::group(ui.style()).fill(CARD).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(10)).show(ui, |ui| {
                if ui.checkbox(&mut self.wrightstone_only, RichText::new("Only forge wrightstones (skip sigils)").strong()).changed() { act = Act::Save; }
                ui.label(RichText::new("Transmarvel normally gives a sigil 75% of the time. With this on, every Transmarvel forge yields one of your picked wrightstones instead.").color(MUTED).size(12.5));
            });
            ui.add_space(12.0);

            // settings
            ui.collapsing("Reloaded-II / game paths (auto-detected)", |ui| {
                egui::Grid::new("paths").num_columns(3).spacing([8.0, 8.0]).show(ui, |ui| {
                    ui.label("Reloaded-II.exe");
                    ui.add(egui::TextEdit::singleline(&mut self.reloaded_path).desired_width(320.0));
                    if ui.button("Browse").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("exe", &["exe"]).pick_file() { self.reloaded_path = p.display().to_string(); act = Act::Save; }
                    }
                    ui.end_row();
                    ui.label("Game .exe");
                    ui.add(egui::TextEdit::singleline(&mut self.game_path).desired_width(320.0));
                    if ui.button("Browse").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("exe", &["exe"]).pick_file() { self.game_path = p.display().to_string(); act = Act::Save; }
                    }
                    ui.end_row();
                });
                ui.label(RichText::new("Leave the game path empty to just open Reloaded-II and press Launch there.").color(MUTED));
            });
            ui.add_space(14.0);

            // actions
            let have = !self.stones.is_empty();
            ui.horizontal(|ui| {
                if ui.add_enabled(have, egui::Button::new("Apply Picks").min_size(egui::vec2(150.0, 34.0))).clicked() { act = Act::Apply; }
                let run = egui::Button::new(RichText::new("Apply & Run Game").color(Color32::WHITE).strong()).fill(ACCENT).min_size(egui::vec2(220.0, 34.0));
                if ui.add_enabled(have, run).clicked() { act = Act::Run; }
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Status:").color(MUTED));
                ui.label(RichText::new(&self.status).strong());
            });
            ui.add_space(8.0);
        });
        }); // inner margin wrapper

        match act {
            Act::Apply => self.do_apply(),
            Act::Run => self.run_game(),
            Act::Save => self.save_config(),
            Act::Recheck => { self.dep = check_deps(); self.status = "Re-checked requirements.".into(); }
            Act::Add => {
                if self.stones.len() < MAX_STONES {
                    // default the new stone to the first type that still has a free slot
                    let cnt = type_counts(&self.stones);
                    let main = (0..MAINS.len()).find(|&m| cnt[m] < PER_TYPE).unwrap_or(0);
                    self.stones.push(new_stone(main));
                }
            }
            Act::Edit(i) => { if let Some(s) = self.stones.get_mut(i) { s.editing = true; } }
            Act::SaveStone(i) => { if let Some(s) = self.stones.get_mut(i) { s.editing = false; } self.save_config(); }
            Act::Remove(i) => { if i < self.stones.len() { self.stones.remove(i); } self.save_config(); }
            Act::None => {}
        }
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--apply") {
        let mut app = App::new();
        std::process::exit(match app.apply() { Ok(()) => 0, Err(_) => 1 });
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([660.0, 760.0])
            .with_min_inner_size([540.0, 440.0])
            .with_icon(std::sync::Arc::new(egui::IconData { rgba: WINDOW_ICON.to_vec(), width: 256, height: 256 }))
            .with_title("GBFRER Transmarvel Wrightstone Picker"),
        ..Default::default()
    };
    eframe::run_native("GBFRER Transmarvel Wrightstone Picker", options, Box::new(|cc| {
        setup_style(&cc.egui_ctx);
        Ok(Box::new(App::new()))
    }))
}

// ---------- tests ----------
#[cfg(test)]
mod tests {
    use super::*;

    fn ip_row(ip: &[u8], key: u32) -> Option<usize> {
        let n = row_count(ip);
        (0..n).map(|r| 8 + r * 56).find(|&o| u32le(ip, o + 32) == key)
    }
    fn lot_weight(gl: &[u8], pool: u32, itemid: u32) -> Option<i32> {
        let n = row_count(gl);
        for r in 0..n { let o = 8 + r * 28;
            if u32le(gl, o + 8) == pool && u32le(gl, o + 12) == itemid { return Some(i32::from_le_bytes([gl[o+16],gl[o+17],gl[o+18],gl[o+19]])); } }
        None
    }
    fn rate_weight(grg: &[u8], pool: u32) -> Option<i32> {
        let n = row_count(grg);
        for r in 0..n { let o = 8 + r * 16;
            if u32le(grg, o + 0) == RATE_GROUP && u32le(grg, o + 4) == pool { return Some(i32::from_le_bytes([grg[o+8],grg[o+9],grg[o+10],grg[o+11]])); } }
        None
    }

    #[test]
    fn base_tables_well_formed() {
        assert_eq!(8 + row_count(BASE_ITEM_PENDULUM) * 56, BASE_ITEM_PENDULUM.len());
        assert_eq!(8 + row_count(BASE_GACHA_LOT) * 28, BASE_GACHA_LOT.len());
        assert_eq!(8 + row_count(BASE_GACHA_RATE_GROUP) * 16, BASE_GACHA_RATE_GROUP.len());
    }

    #[test]
    fn single_stone_is_100_percent() {
        // Stun Power + Potion Hoarder(15) + Guts(10)
        let sp = TRAITS.iter().position(|t| t.0 == "Potion Hoarder").unwrap();
        let gu = TRAITS.iter().position(|t| t.0 == "Guts").unwrap();
        let stones = vec![Stone { main: 1, sub1: sp, sub2: gu, editing: false }];
        let (ip, gl, grg) = build_tables(&stones);
        // slot 0 = ITEM_25_0131 in D2CCD4EC
        let (pend, pool, _) = SLOTS[0];
        let o = ip_row(&ip, pend).unwrap();
        assert_eq!(u32le(&ip, o + 36), MAINS[1].1);     // main = Stun
        assert_eq!(u32le(&ip, o + 0), TRAITS[sp].1);    // sub1 = Potion Hoarder
        assert_eq!(i32::from_le_bytes([ip[o+8],ip[o+9],ip[o+10],ip[o+11]]), 15);
        assert_eq!(u32le(&ip, o + 4), TRAITS[gu].1);    // sub2 = Guts
        assert_eq!(i32::from_le_bytes([ip[o+40],ip[o+41],ip[o+42],ip[o+43]]), 20); // main lv 20
        // only slot 0 active in its pool, other pools zeroed
        assert_eq!(lot_weight(&gl, pool, pend), Some(50));
        assert_eq!(lot_weight(&gl, SLOTS[1].1, SLOTS[1].0), Some(0));
        assert_eq!(rate_weight(&grg, 0xD2CCD4EC), Some(5000));
        assert_eq!(rate_weight(&grg, 0xFB27D2E3), Some(0));
        assert_eq!(rate_weight(&grg, 0xBD1CBF1C), Some(0));
    }

    #[test]
    fn three_stones_even_split() {
        let mk = |m: usize| Stone { main: m, sub1: first_sub(&[MAINS[m].1]), sub2: first_sub(&[MAINS[m].1, TRAITS[first_sub(&[MAINS[m].1])].1]), editing: false };
        let stones = vec![mk(1), mk(0), mk(2)];
        let (_ip, gl, grg) = build_tables(&stones);
        // all 3 land in D2CCD4EC (slots 0,1,2) -> that pool weight 3*5000, others 0
        assert_eq!(rate_weight(&grg, 0xD2CCD4EC), Some(15000));
        assert_eq!(rate_weight(&grg, 0xFB27D2E3), Some(0));
        for i in 0..3 { assert_eq!(lot_weight(&gl, SLOTS[i].1, SLOTS[i].0), Some(50)); }
        assert_eq!(lot_weight(&gl, SLOTS[3].1, SLOTS[3].0), Some(0)); // 4th entry off
    }

    #[test]
    fn five_stones_cross_pool_even() {
        let mk = |m: usize| Stone { main: m, sub1: first_sub(&[MAINS[m].1]), sub2: first_sub(&[MAINS[m].1, TRAITS[first_sub(&[MAINS[m].1])].1]), editing: false };
        let stones = vec![mk(0), mk(1), mk(2), mk(3), mk(0)];
        let (_ip, _gl, grg) = build_tables(&stones);
        // 4 in D2CCD4EC, 1 in FB27D2E3  -> weights 20000 : 5000  (ratio 4:1 => 1/5 each)
        assert_eq!(rate_weight(&grg, 0xD2CCD4EC), Some(20000));
        assert_eq!(rate_weight(&grg, 0xFB27D2E3), Some(5000));
        assert_eq!(rate_weight(&grg, 0xBD1CBF1C), Some(0));
    }

    #[test]
    fn caps_at_max_stones() {
        // passing more than MAX_STONES only activates MAX_STONES of them
        let mk = |m: usize| { let mm = m % MAINS.len();
            Stone { main: mm, sub1: first_sub(&[MAINS[mm].1]), sub2: first_sub(&[MAINS[mm].1, TRAITS[first_sub(&[MAINS[mm].1])].1]), editing: false } };
        let stones: Vec<Stone> = (0..SLOTS.len() + 3).map(mk).collect();
        let (_ip, gl, grg) = build_tables(&stones);
        let n = row_count(&gl);
        let mut active = 0;
        for r in 0..n {
            let o = 8 + r * 28;
            if POOLS.contains(&u32le(&gl, o + 8)) && i32::from_le_bytes([gl[o+16],gl[o+17],gl[o+18],gl[o+19]]) > 0 { active += 1; }
        }
        assert_eq!(active, MAX_STONES, "only MAX_STONES entries should be active");
        let total: i32 = POOLS.iter().map(|&p| rate_weight(&grg, p).unwrap_or(0)).sum();
        assert_eq!(total, MAX_STONES as i32 * 5000);
    }

    #[test]
    fn allows_duplicate_subs() {
        // the real "Dread Wrightstone": Stun Power 20 + Supp DMG 15 + Supp DMG 10
        let sd = TRAITS.iter().position(|t| t.0 == "Supplementary DMG").unwrap();
        let stones = vec![Stone { main: 1, sub1: sd, sub2: sd, editing: false }];
        let (ip, _gl, _grg) = build_tables(&stones);
        let o = ip_row(&ip, SLOTS[0].0).unwrap();
        assert_eq!(u32le(&ip, o + 0), TRAITS[sd].1); // sub1 = Supp DMG
        assert_eq!(u32le(&ip, o + 4), TRAITS[sd].1); // sub2 = Supp DMG (same trait, allowed)
        assert_eq!(i32::from_le_bytes([ip[o+8],ip[o+9],ip[o+10],ip[o+11]]), 15);
        assert_eq!(i32::from_le_bytes([ip[o+12],ip[o+13],ip[o+14],ip[o+15]]), 10);
    }

    #[test]
    fn main_matches_slot_family() {
        // the reported bug: a stone must land in a slot of ITS OWN family (so name = main),
        // never a foreign family's slot.
        let mk = |m: usize| Stone { main: m, sub1: first_sub(&[MAINS[m].1]), sub2: first_sub(&[MAINS[m].1]), editing: false };
        let stones = vec![mk(0), mk(2)]; // Fortification(Health), Vitality(Crit)
        let (ip, _gl, _grg) = build_tables(&stones);
        // Health stone -> first Health-family slot, pinned main = Health
        let hs = SLOTS.iter().find(|s| s.2 == 0).unwrap();
        assert_eq!(u32le(&ip, ip_row(&ip, hs.0).unwrap() + 36), MAINS[0].1);
        // Crit stone -> first Crit-family slot, pinned main = Crit
        let cs = SLOTS.iter().find(|s| s.2 == 2).unwrap();
        assert_eq!(u32le(&ip, ip_row(&ip, cs.0).unwrap() + 36), MAINS[2].1);
        // SLOTS[0] is a Stun(Dread) slot and was NOT touched -> still its vanilla Stun main
        // (under the old fill-order bug it would have been repinned to Health here)
        assert_eq!(u32le(&ip, ip_row(&ip, SLOTS[0].0).unwrap() + 36), MAINS[1].1);
    }

    #[test]
    fn gacha_forces_wrightstone() {
        let g = patched_gacha(true);
        let n = row_count(&g);
        let o = (0..n).map(|r| 8 + r * 48).find(|&o| u32le(&g, o + 8) == TRANSMARVEL_GACHA).unwrap();
        assert_eq!(u32le(&g, o + 0), 0);   // gem/sigil 0%
        assert_eq!(u32le(&g, o + 4), 100); // wrightstone 100%
        assert_eq!(patched_gacha(false), BASE_GACHA); // disabled -> untouched vanilla table
    }
}
