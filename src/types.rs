//! Desglose por tipo de archivo (estilo macOS): clasifica cada archivo de un
//! subárbol en categorías (videos, imágenes, documentos, cachés…) y suma bytes.
//!
//! El escaneo corre en un hilo aparte, igual que el explorador.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use jwalk::WalkDir;
use ratatui::style::Color;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Video,
    Image,
    Audio,
    Document,
    Archive,
    Code,
    Binary,
    Cache,
    Other,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Video,
        Category::Image,
        Category::Audio,
        Category::Document,
        Category::Archive,
        Category::Code,
        Category::Binary,
        Category::Cache,
        Category::Other,
    ];

    fn index(self) -> usize {
        match self {
            Category::Video => 0,
            Category::Image => 1,
            Category::Audio => 2,
            Category::Document => 3,
            Category::Archive => 4,
            Category::Code => 5,
            Category::Binary => 6,
            Category::Cache => 7,
            Category::Other => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Video => "Videos",
            Category::Image => "Imágenes",
            Category::Audio => "Audio",
            Category::Document => "Documentos",
            Category::Archive => "Comprimidos",
            Category::Code => "Código",
            Category::Binary => "Binarios/Apps",
            Category::Cache => "Cachés/Temp",
            Category::Other => "Otros",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Category::Video => "🎬",
            Category::Image => "🖼 ",
            Category::Audio => "🎵",
            Category::Document => "📄",
            Category::Archive => "📦",
            Category::Code => "💻",
            Category::Binary => "⚙ ",
            Category::Cache => "🗑 ",
            Category::Other => "▫ ",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Category::Video => Color::Magenta,
            Category::Image => Color::Green,
            Category::Audio => Color::Cyan,
            Category::Document => Color::Yellow,
            Category::Archive => Color::Red,
            Category::Code => Color::Blue,
            Category::Binary => Color::LightMagenta,
            Category::Cache => Color::DarkGray,
            Category::Other => Color::Gray,
        }
    }
}

/// Clasifica un archivo: primero por heurística de caché en la ruta, luego por extensión.
fn classify(path: &Path) -> Category {
    for comp in path.components() {
        if let Some(s) = comp.as_os_str().to_str() {
            let l = s.to_ascii_lowercase();
            if matches!(
                l.as_str(),
                ".cache" | "cache" | "caches" | "cachestorage" | ".thumbnails" | "tmp" | ".tmp"
            ) {
                return Category::Cache;
            }
        }
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    match ext.as_deref() {
        Some(
            "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg",
        ) => Category::Video,
        Some(
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "svg" | "webp" | "tiff" | "tif" | "heic"
            | "raw" | "ico" | "psd",
        ) => Category::Image,
        Some("mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus") => Category::Audio,
        Some(
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "odt"
            | "ods" | "odp" | "rtf" | "epub" | "csv",
        ) => Category::Document,
        Some(
            "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "iso" | "deb" | "pkg"
            | "tgz",
        ) => Category::Archive,
        Some(
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "cpp" | "h" | "hpp" | "java" | "go"
            | "rb" | "php" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "sh" | "lua"
            | "sql",
        ) => Category::Code,
        Some("exe" | "bin" | "so" | "dll" | "dylib" | "appimage" | "o" | "a" | "wasm") => {
            Category::Binary
        }
        _ => Category::Other,
    }
}

pub struct Report {
    /// Categorías con bytes > 0, ordenadas de mayor a menor.
    pub totals: Vec<(Category, u64)>,
    pub total: u64,
    pub files: u64,
}

/// Recorre el subárbol de `dir` y agrupa los bytes por categoría.
pub fn categorize(dir: &Path) -> Report {
    let mut sizes = [0u64; 9];
    let mut files = 0u64;
    let mut total = 0u64;

    for entry in WalkDir::new(dir).skip_hidden(false).follow_links(false) {
        let Ok(e) = entry else { continue };
        if !e.file_type().is_file() {
            continue;
        }
        let len = e.metadata().map(|m| m.len()).unwrap_or(0);
        sizes[classify(&e.path()).index()] += len;
        files += 1;
        total += len;
    }

    let mut totals: Vec<(Category, u64)> = Category::ALL
        .iter()
        .copied()
        .map(|c| (c, sizes[c.index()]))
        .filter(|(_, s)| *s > 0)
        .collect();
    totals.sort_by(|a, b| b.1.cmp(&a.1));

    Report {
        totals,
        total,
        files,
    }
}

pub enum State {
    Idle,
    Scanning { rx: Receiver<Report> },
}

pub struct Types {
    pub root: PathBuf,
    pub report: Option<Report>,
    pub state: State,
    pub spinner: usize,
    started: bool,
}

impl Types {
    pub fn new(root: PathBuf) -> Self {
        Types {
            root,
            report: None,
            state: State::Idle,
            spinner: 0,
            started: false,
        }
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self.state, State::Scanning { .. })
    }

    fn scan(&mut self, root: PathBuf) {
        self.root = root.clone();
        self.report = None;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(categorize(&root));
        });
        self.state = State::Scanning { rx };
    }

    /// Se llama al entrar a la pestaña: re-escanea si cambió la carpeta de contexto.
    pub fn sync(&mut self, root: PathBuf) {
        if !self.started || self.root != root {
            self.started = true;
            self.scan(root);
        }
    }

    pub fn rescan(&mut self) {
        if self.is_scanning() {
            return;
        }
        let root = self.root.clone();
        self.scan(root);
    }

    pub fn tick(&mut self) {
        self.spinner = self.spinner.wrapping_add(1);
        let received = match &self.state {
            State::Scanning { rx } => rx.try_recv().ok(),
            State::Idle => None,
        };
        if let Some(report) = received {
            self.report = Some(report);
            self.state = State::Idle;
        }
    }
}
