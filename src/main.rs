//! disko — gestor de espacio en disco en la terminal (TUI).

mod disk;
mod explorer;
mod scan;
mod types;
mod ui;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use ratatui::{
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    prelude::*,
};

use explorer::Explorer;
use types::Types;

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Dashboard,
    Explorer,
    Types,
}

pub struct App {
    pub screen: Screen,
    pub disks: Vec<disk::DiskInfo>,
    pub explorer: Explorer,
    pub types: Types,
    pub should_quit: bool,
}

impl App {
    fn new(start: PathBuf) -> Self {
        App {
            screen: Screen::Dashboard,
            disks: disk::gather_disks(),
            explorer: Explorer::new(start.clone()),
            types: Types::new(start),
            should_quit: false,
        }
    }

    fn refresh(&mut self) {
        self.disks = disk::gather_disks();
    }

    fn cycle_screen(&mut self) {
        let next = match self.screen {
            Screen::Dashboard => Screen::Explorer,
            Screen::Explorer => Screen::Types,
            Screen::Types => Screen::Dashboard,
        };
        self.set_screen(next);
    }

    fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
        match screen {
            Screen::Explorer => self.explorer.ensure_started(),
            // El desglose por tipos es contextual a la carpeta del explorador.
            Screen::Types => self.types.sync(self.explorer.cwd.clone()),
            Screen::Dashboard => {}
        }
    }
}

fn main() -> io::Result<()> {
    // Modo no interactivo: `disko --list` imprime los discos y sale.
    if std::env::args().any(|a| a == "--list" || a == "-l") {
        print_disks();
        return Ok(());
    }

    // Modo no interactivo: `disko --scan [ruta]` lista las carpetas más grandes.
    if std::env::args().any(|a| a == "--scan") {
        print_scan(&start_path());
        return Ok(());
    }

    // Modo no interactivo: `disko --types [ruta]` muestra el desglose por tipo.
    if std::env::args().any(|a| a == "--types") {
        print_types(&start_path());
        return Ok(());
    }

    let mut terminal = setup_terminal()?;
    let mut app = App::new(start_path());
    let res = run(&mut terminal, &mut app);
    restore_terminal(&mut terminal)?;
    res
}

/// Punto de partida del explorador: primer argumento (si es carpeta) o $HOME.
fn start_path() -> PathBuf {
    if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) {
        let p = PathBuf::from(arg);
        if p.is_dir() {
            return p;
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()
}

fn run<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    while !app.should_quit {
        terminal.draw(|f| ui::render(f, app))?;

        // Poll con timeout: así podemos animar el spinner y recoger el
        // resultado del escaneo aunque el usuario no toque ninguna tecla.
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    handle_key(app, key.code);
                }
            }
        }
        app.explorer.tick();
        app.types.tick();
    }
    Ok(())
}

fn handle_key(app: &mut App, code: KeyCode) {
    // Teclas globales.
    match code {
        KeyCode::Char('q') => {
            app.should_quit = true;
            return;
        }
        KeyCode::Tab => {
            app.cycle_screen();
            return;
        }
        KeyCode::Char('1') => {
            app.set_screen(Screen::Dashboard);
            return;
        }
        KeyCode::Char('2') => {
            app.set_screen(Screen::Explorer);
            return;
        }
        KeyCode::Char('3') => {
            app.set_screen(Screen::Types);
            return;
        }
        _ => {}
    }

    match app.screen {
        Screen::Dashboard => match code {
            KeyCode::Esc => app.should_quit = true,
            KeyCode::Char('r') => app.refresh(),
            _ => {}
        },
        Screen::Explorer => match code {
            KeyCode::Down | KeyCode::Char('j') => app.explorer.move_down(),
            KeyCode::Up | KeyCode::Char('k') => app.explorer.move_up(),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => app.explorer.enter(),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace => app.explorer.parent(),
            KeyCode::Char('s') => app.explorer.toggle_sort(),
            KeyCode::Char('r') => app.explorer.rescan(),
            _ => {}
        },
        Screen::Types => match code {
            KeyCode::Char('r') => app.types.rescan(),
            _ => {}
        },
    }
}

/// Lista las carpetas/archivos más grandes de `dir` (modo no interactivo).
fn print_scan(dir: &std::path::Path) {
    let mut entries = scan::scan_children(dir);
    explorer::sort_entries(&mut entries, explorer::Sort::Size);
    let total: u64 = entries.iter().map(|e| e.size).sum();
    println!("Contenido de {} — total {}\n", dir.display(), disk::human_bytes(total));
    for e in entries.iter().take(20) {
        let marker = if e.is_dir { "/" } else { " " };
        println!("{:>10}  {}{}", disk::human_bytes(e.size), e.name, marker);
    }
}

/// Muestra el desglose por tipo de archivo (modo no interactivo).
fn print_types(dir: &std::path::Path) {
    let report = types::categorize(dir);
    println!(
        "Tipos en {} — total {} ({} archivos)\n",
        dir.display(),
        disk::human_bytes(report.total),
        report.files
    );
    for (cat, size) in &report.totals {
        let pct = if report.total == 0 {
            0.0
        } else {
            *size as f64 / report.total as f64 * 100.0
        };
        println!(
            "{:<14} {:>10}  {:>5.1}%",
            cat.label(),
            disk::human_bytes(*size),
            pct
        );
    }
}

/// Imprime los discos detectados (modo no interactivo, para depurar/scripting).
fn print_disks() {
    let disks = disk::gather_disks();
    if disks.is_empty() {
        println!("No se encontraron discos físicos.");
        return;
    }
    println!("Discos físicos detectados ({}):\n", disks.len());
    for d in &disks {
        println!(
            "{:<16} {:<6} {:>6.1}%  usado {} / {}  ·  libre {}",
            d.device,
            d.fs,
            d.percent(),
            disk::human_bytes(d.used),
            disk::human_bytes(d.total),
            disk::human_bytes(d.available),
        );
        println!("                 montajes: {}\n", d.mount_points.join(", "));
    }
}
