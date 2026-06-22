//! Estado y lógica del explorador de carpetas (estilo ncdu).
//!
//! El escaneo corre en un hilo aparte y se comunica por un canal, para que el
//! TUI siga respondiendo (y anime un spinner) mientras se calculan los tamaños.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use ratatui::widgets::ListState;

use crate::scan::{scan_children, Entry};

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Size,
    Name,
}

impl Sort {
    pub fn label(self) -> &'static str {
        match self {
            Sort::Size => "tamaño",
            Sort::Name => "nombre",
        }
    }

    fn next(self) -> Sort {
        match self {
            Sort::Size => Sort::Name,
            Sort::Name => Sort::Size,
        }
    }
}

pub enum State {
    Idle,
    Scanning {
        path: PathBuf,
        rx: Receiver<Vec<Entry>>,
    },
}

pub struct Explorer {
    pub cwd: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub sort: Sort,
    pub state: State,
    pub started: bool,
    pub spinner: usize,
    pub list_state: ListState,
    cache: HashMap<PathBuf, Vec<Entry>>,
}

impl Explorer {
    pub fn new(root: PathBuf) -> Self {
        Explorer {
            cwd: root,
            entries: Vec::new(),
            selected: 0,
            sort: Sort::Size,
            state: State::Idle,
            started: false,
            spinner: 0,
            list_state: ListState::default(),
            cache: HashMap::new(),
        }
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self.state, State::Scanning { .. })
    }

    /// Navega a `path`: usa la caché si existe, o lanza un escaneo en segundo plano.
    pub fn go(&mut self, path: PathBuf) {
        if let Some(cached) = self.cache.get(&path) {
            let mut entries = cached.clone();
            sort_entries(&mut entries, self.sort);
            self.load(path, entries);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let target = path.clone();
        thread::spawn(move || {
            let _ = tx.send(scan_children(&target));
        });
        self.state = State::Scanning { path, rx };
    }

    /// Primer escaneo perezoso al entrar por primera vez al explorador.
    pub fn ensure_started(&mut self) {
        if !self.started {
            self.started = true;
            let cwd = self.cwd.clone();
            self.go(cwd);
        }
    }

    /// Avanza el spinner y recoge el resultado del escaneo si ya está listo.
    pub fn tick(&mut self) {
        self.spinner = self.spinner.wrapping_add(1);
        let received = match &self.state {
            State::Scanning { rx, .. } => rx.try_recv().ok(),
            State::Idle => None,
        };
        if let Some(mut entries) = received {
            if let State::Scanning { path, .. } =
                std::mem::replace(&mut self.state, State::Idle)
            {
                self.cache.insert(path.clone(), entries.clone());
                sort_entries(&mut entries, self.sort);
                self.load(path, entries);
            }
        }
    }

    fn load(&mut self, path: PathBuf, entries: Vec<Entry>) {
        self.cwd = path;
        self.entries = entries;
        self.selected = 0;
        self.state = State::Idle;
    }

    pub fn move_down(&mut self) {
        if !self.entries.is_empty() {
            self.selected = (self.selected + 1).min(self.entries.len() - 1);
        }
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    /// Entra a la carpeta seleccionada (ignora archivos).
    pub fn enter(&mut self) {
        if self.is_scanning() {
            return;
        }
        if let Some(e) = self.entries.get(self.selected) {
            if e.is_dir {
                let path = e.path.clone();
                self.go(path);
            }
        }
    }

    /// Sube al directorio padre.
    pub fn parent(&mut self) {
        if self.is_scanning() {
            return;
        }
        if let Some(parent) = self.cwd.parent() {
            let parent = parent.to_path_buf();
            self.go(parent);
        }
    }

    pub fn toggle_sort(&mut self) {
        self.sort = self.sort.next();
        sort_entries(&mut self.entries, self.sort);
        self.selected = 0;
    }

    /// Re-escanea el directorio actual descartando la caché.
    pub fn rescan(&mut self) {
        if self.is_scanning() {
            return;
        }
        self.cache.remove(&self.cwd);
        let cwd = self.cwd.clone();
        self.go(cwd);
    }

    pub fn total(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }

    pub fn max_size(&self) -> u64 {
        self.entries.iter().map(|e| e.size).max().unwrap_or(0)
    }
}

pub fn sort_entries(entries: &mut [Entry], sort: Sort) {
    match sort {
        Sort::Size => entries.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))),
        Sort::Name => {
            entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }
    }
}
