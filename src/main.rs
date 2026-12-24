#![windows_subsystem = "windows"]

use eframe::egui;
use std::ffi::c_void;
use std::io::Read;
use std::ptr::null_mut;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Game { id: u32, name: String }
// child is None while we wait to retry (e.g. Steam is not running yet)
struct Run { id: u32, name: String, child: Option<Child>, start: Instant, retry: Instant }

impl Run {
    fn new(id: u32, name: String) -> Self { Run { id, name, child: None, start: Instant::now(), retry: Instant::now() } }
}

impl Drop for Run {
    fn drop(&mut self) { if let Some(c) = &mut self.child { let _ = c.kill(); let _ = c.wait(); } }
}

#[derive(Default)]
struct App {
    games: Vec<Game>, run: Vec<Run>, search: String, limit: u32, status: String,
    ru: bool, theme: u8, resume: bool, autostart: bool, settings: bool,
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn config_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("HourIdler").join("config.txt")
}

fn autostart_enabled() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>("HourIdler")).is_ok()
}

fn set_autostart(on: bool) -> std::io::Result<()> {
    let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if on { key.set_value("HourIdler", &format!("\"{}\"", std::env::current_exe()?.display())) }
    else { key.delete_value("HourIdler") }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--idle" {
        idle(args[2].parse().unwrap_or(0));
        return Ok(());
    }
    // only one window at a time
    let name: Vec<u16> = "HourIdler_single".encode_utf16().chain([0]).collect();
    unsafe {
        CreateMutexW(null_mut(), 0, name.as_ptr());
        if GetLastError() == 183 { return Ok(()) }
    }
    let mut app = App { games: installed(), autostart: autostart_enabled(), ..Default::default() };
    app.load();
    // keep the autostart path correct if the exe was moved
    if app.autostart { let _ = set_autostart(true); }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680.0, 440.0])
            .with_icon(egui::IconData { rgba: include_bytes!("../logo.rgba").to_vec(), width: 256, height: 256 }),
        ..Default::default()
    };
    eframe::run_native("HourIdler", options, Box::new(|_| Ok(Box::new(app))))
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn CreateMutexW(attr: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

fn steam_path() -> Option<String> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value("SteamPath")).ok()
}

// uses steamclient64.dll from the Steam folder (same approach as SteamAchievementManager)
unsafe fn connect(id: u32) -> Option<()> {
    std::env::set_var("SteamAppId", id.to_string());
    let path: Vec<u16> = format!("{}\\steamclient64.dll", steam_path()?.replace('/', "\\"))
        .encode_utf16().chain([0]).collect();
    // 8 = LOAD_WITH_ALTERED_SEARCH_PATH
    let lib = LoadLibraryExW(path.as_ptr(), null_mut(), 8);
    if lib.is_null() { return None }
    let f = GetProcAddress(lib, b"CreateInterface\0".as_ptr());
    if f.is_null() { return None }
    let create: extern "C" fn(*const u8, *mut i32) -> *mut c_void = std::mem::transmute(f);
    let client = create(b"SteamClient018\0".as_ptr(), null_mut());
    if client.is_null() { return None }
    let vtable = *(client as *const *const *const c_void);
    let create_pipe: extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(*vtable);
    let connect_user: extern "system" fn(*mut c_void, i32) -> i32 = std::mem::transmute(*vtable.add(2));
    let pipe = create_pipe(client);
    (pipe != 0 && connect_user(client, pipe) != 0).then_some(())
}

// one process per game; stdin closes when the main window process dies
fn idle(id: u32) {
    if unsafe { connect(id) }.is_none() { std::process::exit(1) }
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
}

// value of a "key"  "value" line in Steam's vdf/acf files
fn values(text: &str, key: &str) -> Vec<String> {
    let key = format!("\"{key}\"");
    text.lines()
        .filter_map(|l| l.trim().strip_prefix(key.as_str()))
        .map(|v| v.trim().trim_matches('"').replace("\\\\", "\\"))
        .collect()
}

fn installed() -> Vec<Game> {
    let Some(root) = steam_path() else { return vec![] };
    let vdf = std::fs::read_to_string(format!("{root}/steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut libs = values(&vdf, "path");
    libs.push(root);

    let mut games = Vec::new();
    for lib in libs {
        let Ok(dir) = std::fs::read_dir(format!("{lib}/steamapps")) else { continue };
        for file in dir.flatten() {
            if file.path().extension().map_or(true, |e| e != "acf") { continue }
            let Ok(text) = std::fs::read_to_string(file.path()) else { continue };
            let id = values(&text, "appid").first().and_then(|v| v.parse().ok());
            let name = values(&text, "name").into_iter().next();
            if let (Some(id), Some(name)) = (id, name) {
                if id != 228980 { games.push(Game { id, name }) }
            }
        }
    }
    games.sort_by_key(|g| g.id);
    games.dedup_by_key(|g| g.id);
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

impl App {
    fn t<'a>(&self, en: &'a str, ru: &'a str) -> &'a str { if self.ru { ru } else { en } }

    fn load(&mut self) {
        let text = std::fs::read_to_string(config_path()).unwrap_or_default();
        let mut saved = Vec::new();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key {
                "lang" => self.ru = value == "ru",
                "theme" => self.theme = value.parse().unwrap_or(0),
                "resume" => self.resume = value == "1",
                "limit" => self.limit = value.parse().unwrap_or(0),
                "game" => if let Some((id, name)) = value.split_once('|') {
                    if let Ok(id) = id.parse() { saved.push(Run::new(id, name.to_string())) }
                },
                _ => {}
            }
        }
        if self.resume { self.run = saved }
    }

    fn save(&mut self) {
        let mut text = format!("lang={}\ntheme={}\nresume={}\nlimit={}\n",
            if self.ru { "ru" } else { "en" }, self.theme, self.resume as u8, self.limit);
        for r in &self.run { text += &format!("game={}|{}\n", r.id, r.name) }
        let path = config_path();
        let result = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, text));
        if let Err(e) = result { self.status = e.to_string() }
    }

    fn start(&mut self, id: u32, name: String) {
        if self.run.iter().any(|r| r.id == id) { return }
        if self.run.len() >= 32 { self.status = self.t("Maximum is 32 games", "Максимум 32 игры").into(); return }
        self.run.push(Run::new(id, name));
        self.save();
    }

    // start missing processes, retry failed ones, apply auto-stop
    fn tick(&mut self) {
        let limit = self.limit as u64 * 3600;
        let before = self.run.len();
        self.run.retain(|r| limit == 0 || r.child.is_none() || r.start.elapsed().as_secs() < limit);
        if self.run.len() != before { self.save() }
        for r in &mut self.run {
            if let Some(c) = &mut r.child {
                if matches!(c.try_wait(), Ok(Some(_))) {
                    r.child = None;
                    r.retry = Instant::now() + Duration::from_secs(15);
                }
            } else if Instant::now() >= r.retry {
                r.retry = Instant::now() + Duration::from_secs(15);
                let child = std::env::current_exe().and_then(|exe| {
                    Command::new(exe).arg("--idle").arg(r.id.to_string())
                        .stdin(Stdio::piped()).creation_flags(0x0800_0000).spawn()
                });
                match child {
                    Ok(c) => { r.child = Some(c); r.start = Instant::now() }
                    Err(e) => self.status = e.to_string(),
                }
            }
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings;
        let mut changed = false;
        egui::Window::new(self.t("Settings", "Настройки")).id(egui::Id::new("settings"))
            .open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.t("Language:", "Язык:"));
                changed |= ui.selectable_value(&mut self.ru, false, "English").changed();
                changed |= ui.selectable_value(&mut self.ru, true, "Русский").changed();
            });
            ui.horizontal(|ui| {
                ui.label(self.t("Theme:", "Тема:"));
                let names = [self.t("System", "Системная"), self.t("Dark", "Тёмная"), self.t("Light", "Светлая")];
                for (i, name) in names.into_iter().enumerate() {
                    changed |= ui.selectable_value(&mut self.theme, i as u8, name).changed();
                }
            });
            let label = self.t("Start with Windows", "Запускать вместе с Windows");
            if ui.checkbox(&mut self.autostart, label).changed() {
                if let Err(e) = set_autostart(self.autostart) {
                    self.status = e.to_string();
                    self.autostart = autostart_enabled();
                }
            }
            let label = self.t("Resume farming on launch", "Возобновлять фарм при запуске");
            changed |= ui.checkbox(&mut self.resume, label).changed();
        });
        self.settings = open;
        if changed { self.save() }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.set_theme(match self.theme {
            1 => egui::ThemePreference::Dark,
            2 => egui::ThemePreference::Light,
            _ => egui::ThemePreference::System,
        });
        self.tick();

        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.t("Auto-stop, hours (0 = off):", "Автостоп, часов (0 = нет):"));
                if ui.add(egui::DragValue::new(&mut self.limit).range(0..=1000)).changed() { self.save() }
                if ui.button(self.t("Stop all", "Стоп все")).clicked() { self.run.clear(); self.save() }
                if ui.button(self.t("⚙ Settings", "⚙ Настройки")).clicked() { self.settings = !self.settings }
                ui.label(&self.status);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.heading(self.t("All games", "Все игры"));
                let hint = self.t("search or ID", "поиск или ID");
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(hint));
                let query = self.search.trim().to_lowercase();
                let mut pick = None;
                egui::ScrollArea::vertical().id_salt("all").show(ui, |ui| {
                    for g in self.games.iter().filter(|g| g.name.to_lowercase().contains(&query) || g.id.to_string() == query) {
                        if ui.button(&g.name).clicked() { pick = Some((g.id, g.name.clone())) }
                    }
                    if let Ok(id) = query.parse::<u32>() {
                        if !self.games.iter().any(|g| g.id == id) && ui.button(format!("{} {id}", self.t("Start ID", "Запустить ID"))).clicked() {
                            pick = Some((id, format!("ID {id}")));
                        }
                    }
                });
                if let Some((id, name)) = pick { self.start(id, name) }

                let ui = &mut cols[1];
                ui.heading(self.t("Running", "Запущенные"));
                let mut stop = None;
                egui::ScrollArea::vertical().id_salt("run").show(ui, |ui| {
                    for r in &self.run {
                        ui.horizontal(|ui| {
                            if ui.button(self.t("Stop", "Стоп")).clicked() { stop = Some(r.id) }
                            if r.child.is_some() {
                                let s = r.start.elapsed().as_secs();
                                ui.label(format!("{}:{:02}:{:02}  {}", s / 3600, s / 60 % 60, s % 60, r.name));
                            } else {
                                ui.label(format!("{}  {}", self.t("Waiting for Steam…", "Жду Steam…"), r.name));
                            }
                        });
                    }
                });
                if let Some(id) = stop { self.run.retain(|r| r.id != id); self.save() }
            });
        });
        self.settings_window(ctx);
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}
