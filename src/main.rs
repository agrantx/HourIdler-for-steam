#![windows_subsystem = "windows"]

use eframe::egui;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

struct Game { id: u32, name: String }
struct Run { id: u32, name: String, child: Child, start: Instant }

impl Drop for Run {
    fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); }
}

#[derive(Default)]
struct App { games: Vec<Game>, run: Vec<Run>, search: String, limit: u32, status: String }

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--idle" {
        idle(args[2].parse().unwrap_or(0));
        return Ok(());
    }
    let app = App { games: installed(), ..Default::default() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([680.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native("Накрутка часов", options, Box::new(|_| Ok(Box::new(app))))
}

// one process per game; stdin closes when the main window process dies
fn idle(id: u32) {
    let Ok(_client) = steamworks::Client::init_app(id) else { std::process::exit(1) };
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
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let Ok(root) = hkcu.open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value::<String, _>("SteamPath")) else { return vec![] };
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
    fn start(&mut self, id: u32, name: String) {
        if self.run.iter().any(|r| r.id == id) { return }
        if self.run.len() >= 32 { self.status = "Максимум 32 игры".into(); return }
        let child = std::env::current_exe().and_then(|exe| {
            Command::new(exe).arg("--idle").arg(id.to_string())
                .stdin(Stdio::piped()).creation_flags(0x0800_0000).spawn()
        });
        match child {
            Ok(child) => self.run.push(Run { id, name, child, start: Instant::now() }),
            Err(e) => self.status = e.to_string(),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let (status, limit) = (&mut self.status, self.limit as u64 * 3600);
        self.run.retain_mut(|r| {
            if matches!(r.child.try_wait(), Ok(Some(_))) {
                *status = format!("Не запустилась: {} (Steam открыт?)", r.name);
                return false;
            }
            limit == 0 || r.start.elapsed().as_secs() < limit
        });

        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Автостоп, часов (0 = нет):");
                ui.add(egui::DragValue::new(&mut self.limit).range(0..=1000));
                if ui.button("Стоп все").clicked() { self.run.clear() }
                ui.label(&self.status);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.heading("Все игры");
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("поиск или ID"));
                let query = self.search.trim().to_lowercase();
                let mut pick = None;
                egui::ScrollArea::vertical().id_salt("all").show(ui, |ui| {
                    for g in self.games.iter().filter(|g| g.name.to_lowercase().contains(&query) || g.id.to_string() == query) {
                        if ui.button(&g.name).clicked() { pick = Some((g.id, g.name.clone())) }
                    }
                    if let Ok(id) = query.parse::<u32>() {
                        if !self.games.iter().any(|g| g.id == id) && ui.button(format!("Запустить ID {id}")).clicked() {
                            pick = Some((id, format!("Игра {id}")));
                        }
                    }
                });
                if let Some((id, name)) = pick { self.start(id, name) }

                let ui = &mut cols[1];
                ui.heading("Запущенные");
                let mut stop = None;
                egui::ScrollArea::vertical().id_salt("run").show(ui, |ui| {
                    for r in &self.run {
                        let s = r.start.elapsed().as_secs();
                        ui.horizontal(|ui| {
                            if ui.button("Стоп").clicked() { stop = Some(r.id) }
                            ui.label(format!("{}:{:02}:{:02}  {}", s / 3600, s / 60 % 60, s % 60, r.name));
                        });
                    }
                });
                if let Some(id) = stop { self.run.retain(|r| r.id != id) }
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}
