//! Recolección de información de discos físicos.
//!
//! En sistemas con btrfs (como CachyOS) un mismo dispositivo físico aparece
//! varias veces en la lista de montajes (uno por subvolumen: /, /home, /var/log…).
//! Aquí deduplicamos por dispositivo para mostrar el disco físico una sola vez.

use std::collections::BTreeMap;
use sysinfo::Disks;

#[derive(Debug, Clone)]
pub struct DiskInfo {
    /// Dispositivo, p. ej. "/dev/nvme0n1p6".
    pub device: String,
    /// Sistema de archivos, p. ej. "btrfs".
    pub fs: String,
    /// Todos los puntos de montaje que comparten este dispositivo.
    pub mount_points: Vec<String>,
    pub total: u64,
    pub used: u64,
    pub available: u64,
}

impl DiskInfo {
    /// Porcentaje de ocupación (0-100).
    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f64 / self.total as f64 * 100.0
        }
    }
}

/// Lee los discos del sistema y los deduplica por dispositivo físico.
///
/// Solo consideramos dispositivos de bloque reales (los que empiezan con
/// "/dev/"), descartando pseudo-sistemas como tmpfs, devtmpfs o efivarfs.
pub fn gather_disks() -> Vec<DiskInfo> {
    let disks = Disks::new_with_refreshed_list();
    let mut by_device: BTreeMap<String, DiskInfo> = BTreeMap::new();

    for disk in &disks {
        let device = disk.name().to_string_lossy().to_string();

        // Solo dispositivos de bloque reales.
        if !device.starts_with("/dev/") {
            continue;
        }

        let total = disk.total_space();
        if total == 0 {
            continue;
        }

        let fs = disk.file_system().to_string_lossy().to_string();
        let mount = disk.mount_point().to_string_lossy().to_string();
        let available = disk.available_space();
        let used = total.saturating_sub(available);

        by_device
            .entry(device.clone())
            .and_modify(|d| {
                // Mismo dispositivo (otro subvolumen): solo añadimos el montaje.
                if !d.mount_points.contains(&mount) {
                    d.mount_points.push(mount.clone());
                }
            })
            .or_insert_with(|| DiskInfo {
                device,
                fs,
                mount_points: vec![mount],
                total,
                used,
                available,
            });
    }

    let mut result: Vec<DiskInfo> = by_device.into_values().collect();
    // El disco más grande primero.
    result.sort_by(|a, b| b.total.cmp(&a.total));
    result
}

/// Formatea bytes en una unidad legible (B, KB, MB, GB, TB…).
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}
