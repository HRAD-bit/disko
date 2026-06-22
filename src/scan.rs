//! Escaneo de carpetas: calcula el tamaño recursivo de cada hijo de un directorio.
//!
//! Usa `jwalk` para recorrer el árbol en paralelo. Para un directorio dado,
//! hacemos un único recorrido de todo el subárbol y atribuimos los bytes de
//! cada archivo al hijo inmediato bajo el que vive (estilo `ncdu`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use jwalk::WalkDir;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
}

/// Calcula los hijos inmediatos de `dir` con su tamaño recursivo total.
pub fn scan_children(dir: &Path) -> Vec<Entry> {
    // 1. Hijos inmediatos (archivos y carpetas), tamaño inicial 0.
    let mut by_name: HashMap<OsString, Entry> = HashMap::new();
    if let Ok(read) = std::fs::read_dir(dir) {
        for ent in read.flatten() {
            let file_name = ent.file_name();
            let is_dir = ent.file_type().map(|t| t.is_dir()).unwrap_or(false);
            by_name.insert(
                file_name.clone(),
                Entry {
                    name: file_name.to_string_lossy().to_string(),
                    path: ent.path(),
                    size: 0,
                    is_dir,
                },
            );
        }
    }

    // 2. Un solo recorrido paralelo del subárbol completo. Cada archivo suma
    //    sus bytes al hijo inmediato correspondiente. No seguimos symlinks
    //    (evita ciclos y doble conteo): file_type().is_file() es false para ellos.
    for entry in WalkDir::new(dir).skip_hidden(false).follow_links(false) {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(dir) else { continue };
        let Some(first) = rel.components().next() else { continue };
        let key = first.as_os_str().to_os_string();
        if let Some(e) = by_name.get_mut(&key) {
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            e.size += len;
        }
    }

    by_name.into_values().collect()
}
