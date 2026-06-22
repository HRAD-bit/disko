//! Renderizado del TUI con ratatui.

use ratatui::{prelude::*, widgets::*};

use crate::disk::{human_bytes, DiskInfo};
use crate::explorer::{Explorer, State};
use crate::types::{Report, Types};
use crate::{App, Screen};

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const BAR_WIDTH: usize = 14;

/// Color según el nivel de ocupación (estilo semáforo).
fn usage_color(pct: f64) -> Color {
    if pct >= 90.0 {
        Color::Red
    } else if pct >= 75.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

pub fn render(f: &mut Frame, app: &mut App) {
    let chunks = Layout::vertical([
        Constraint::Length(3), // pestañas
        Constraint::Min(0),    // cuerpo
        Constraint::Length(1), // pie / ayuda
    ])
    .split(f.area());

    render_tabs(f, chunks[0], app);
    match app.screen {
        Screen::Dashboard => render_dashboard(f, chunks[1], app),
        Screen::Explorer => render_explorer(f, chunks[1], &mut app.explorer),
        Screen::Types => render_types(f, chunks[1], &app.types),
    }
    render_footer(f, chunks[2], app.screen);
}

fn render_tabs(f: &mut Frame, area: Rect, app: &App) {
    let total: u64 = app.disks.iter().map(|d| d.total).sum();
    let used: u64 = app.disks.iter().map(|d| d.used).sum();
    let pct = if total == 0 {
        0.0
    } else {
        used as f64 / total as f64 * 100.0
    };

    let summary = Line::from(vec![
        Span::styled(
            format!(" {} / {} ", human_bytes(used), human_bytes(total)),
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("({pct:.0}%) "), Style::new().fg(usage_color(pct))),
    ]);

    let selected = match app.screen {
        Screen::Dashboard => 0,
        Screen::Explorer => 1,
        Screen::Types => 2,
    };

    let tabs = Tabs::new(vec!["💽 Discos", "🗂  Explorador", "🧩 Tipos"])
        .select(selected)
        .style(Style::new().fg(Color::Gray))
        .highlight_style(
            Style::new()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .divider("│")
        .block(
            Block::bordered()
                .title(" disko ")
                .title(summary.right_aligned())
                .border_style(Style::new().fg(Color::Cyan)),
        );
    f.render_widget(tabs, area);
}

// ---------------------------------------------------------------------------
// Dashboard de discos
// ---------------------------------------------------------------------------

fn render_dashboard(f: &mut Frame, area: Rect, app: &App) {
    if app.disks.is_empty() {
        let p = Paragraph::new("No se encontraron discos físicos.")
            .block(Block::bordered().title(" Discos "));
        f.render_widget(p, area);
        return;
    }

    let constraints: Vec<Constraint> =
        app.disks.iter().map(|_| Constraint::Length(5)).collect();
    let rows = Layout::vertical(constraints).split(area);

    for (i, d) in app.disks.iter().enumerate() {
        if i < rows.len() {
            render_disk(f, rows[i], d);
        }
    }
}

fn render_disk(f: &mut Frame, area: Rect, d: &DiskInfo) {
    let pct = d.percent();
    let color = usage_color(pct);

    let block = Block::bordered()
        .title(format!(" {} ({}) ", d.device, d.fs))
        .border_style(Style::new().fg(color));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let parts = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let mounts = Paragraph::new(format!("Montado en: {}", d.mount_points.join(", ")))
        .style(Style::new().fg(Color::DarkGray));
    f.render_widget(mounts, parts[0]);

    let gauge = Gauge::default()
        .gauge_style(Style::new().fg(color).bg(Color::Black))
        .ratio((pct / 100.0).clamp(0.0, 1.0))
        .label(format!("{pct:.1}%"));
    f.render_widget(gauge, parts[1]);

    let stats = Line::from(vec![
        Span::styled("Usado ", Style::new().fg(Color::Gray)),
        Span::styled(human_bytes(d.used), Style::new().fg(Color::White)),
        Span::raw(" / "),
        Span::styled(human_bytes(d.total), Style::new().fg(Color::White)),
        Span::styled("   ·   Libre ", Style::new().fg(Color::Gray)),
        Span::styled(human_bytes(d.available), Style::new().fg(Color::Green)),
    ]);
    f.render_widget(Paragraph::new(stats), parts[2]);
}

// ---------------------------------------------------------------------------
// Explorador de carpetas
// ---------------------------------------------------------------------------

fn render_explorer(f: &mut Frame, area: Rect, ex: &mut Explorer) {
    let path = ex.cwd.display().to_string();

    if let State::Scanning { .. } = ex.state {
        let frame = SPINNER[ex.spinner % SPINNER.len()];
        let block = Block::bordered()
            .title(format!(" 📂 {path} "))
            .border_style(Style::new().fg(Color::Yellow));
        let inner = block.inner(area);
        f.render_widget(block, area);

        let msg = Paragraph::new(Line::from(vec![
            Span::styled(format!("{frame} "), Style::new().fg(Color::Yellow)),
            Span::styled("Escaneando…", Style::new().fg(Color::Gray)),
        ]))
        .alignment(Alignment::Center);
        // Centrado vertical aproximado.
        let mid = Layout::vertical([
            Constraint::Percentage(45),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);
        f.render_widget(msg, mid[1]);
        return;
    }

    let total = ex.total();
    let max = ex.max_size();

    let title = Line::from(vec![
        Span::raw(format!(" 📂 {path} ")),
        Span::styled(
            format!("· {} ", human_bytes(total)),
            Style::new().fg(Color::Cyan),
        ),
    ]);
    let block = Block::bordered()
        .title(title)
        .border_style(Style::new().fg(Color::Cyan));

    if ex.entries.is_empty() {
        let p = Paragraph::new("(carpeta vacía o sin acceso)")
            .style(Style::new().fg(Color::DarkGray))
            .block(block);
        f.render_widget(p, area);
        return;
    }

    let items: Vec<ListItem> = ex
        .entries
        .iter()
        .map(|e| {
            let frac = if max == 0 {
                0.0
            } else {
                e.size as f64 / max as f64
            };
            let filled = (frac * BAR_WIDTH as f64).round() as usize;
            let bar: String =
                "█".repeat(filled) + &"░".repeat(BAR_WIDTH.saturating_sub(filled));
            let pct = if total == 0 {
                0.0
            } else {
                e.size as f64 / total as f64 * 100.0
            };

            let (icon, name_style) = if e.is_dir {
                ("📁", Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD))
            } else {
                ("📄", Style::new().fg(Color::White))
            };
            let name = if e.is_dir {
                format!("{}/", e.name)
            } else {
                e.name.clone()
            };

            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:>10} ", human_bytes(e.size)),
                    Style::new().fg(Color::White),
                ),
                Span::styled(bar, Style::new().fg(Color::Blue)),
                Span::styled(format!(" {pct:>5.1}%  "), Style::new().fg(Color::DarkGray)),
                Span::raw(format!("{icon} ")),
                Span::styled(name, name_style),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("▶ ");

    ex.list_state.select(Some(ex.selected));
    f.render_stateful_widget(list, area, &mut ex.list_state);
}

// ---------------------------------------------------------------------------
// Desglose por tipo de archivo
// ---------------------------------------------------------------------------

fn render_types(f: &mut Frame, area: Rect, ty: &Types) {
    let root = ty.root.display().to_string();

    // Escaneando: spinner centrado.
    if ty.report.is_none() {
        let frame = SPINNER[ty.spinner % SPINNER.len()];
        let block = Block::bordered()
            .title(format!(" 🧩 {root} "))
            .border_style(Style::new().fg(Color::Yellow));
        let inner = block.inner(area);
        f.render_widget(block, area);
        let msg = Paragraph::new(Line::from(vec![
            Span::styled(format!("{frame} "), Style::new().fg(Color::Yellow)),
            Span::styled("Analizando tipos de archivo…", Style::new().fg(Color::Gray)),
        ]))
        .alignment(Alignment::Center);
        let mid = Layout::vertical([
            Constraint::Percentage(45),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);
        f.render_widget(msg, mid[1]);
        return;
    }

    let report = ty.report.as_ref().unwrap();
    let title = Line::from(vec![
        Span::raw(format!(" 🧩 {root} ")),
        Span::styled(
            format!("· {} · {} archivos ", human_bytes(report.total), report.files),
            Style::new().fg(Color::Cyan),
        ),
    ]);
    let block = Block::bordered()
        .title(title)
        .border_style(Style::new().fg(Color::Cyan));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if report.total == 0 {
        let p = Paragraph::new("(sin archivos)").style(Style::new().fg(Color::DarkGray));
        f.render_widget(p, inner);
        return;
    }

    let parts = Layout::vertical([
        Constraint::Length(1), // barra apilada
        Constraint::Length(1), // separador
        Constraint::Min(0),    // leyenda
    ])
    .split(inner);

    render_stacked_bar(f, parts[0], report);
    render_legend(f, parts[2], report);
}

/// Barra horizontal apilada: un segmento coloreado por categoría.
fn render_stacked_bar(f: &mut Frame, area: Rect, report: &Report) {
    let width = area.width as usize;
    let mut spans = Vec::new();
    let mut remaining = width;

    for (i, (cat, size)) in report.totals.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        // El último segmento se queda con el resto, para llenar el ancho exacto.
        let seg = if i == report.totals.len() - 1 {
            remaining
        } else {
            ((*size as f64 / report.total as f64) * width as f64).round() as usize
        };
        let seg = seg.min(remaining);
        if seg > 0 {
            spans.push(Span::styled(
                "█".repeat(seg),
                Style::new().fg(cat.color()),
            ));
            remaining -= seg;
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Leyenda: una fila por categoría con swatch, tamaño, % y mini-barra.
fn render_legend(f: &mut Frame, area: Rect, report: &Report) {
    let lines: Vec<Line> = report
        .totals
        .iter()
        .map(|(cat, size)| {
            let pct = *size as f64 / report.total as f64 * 100.0;
            let mini = (pct / 100.0 * 20.0).round() as usize;
            let color = cat.color();
            Line::from(vec![
                Span::styled("██ ", Style::new().fg(color)),
                Span::raw(format!("{} ", cat.icon())),
                Span::styled(
                    format!("{:<14}", cat.label()),
                    Style::new().fg(Color::White),
                ),
                Span::styled(
                    format!("{:>10}  ", human_bytes(*size)),
                    Style::new().fg(Color::White),
                ),
                Span::styled(
                    format!("{pct:>5.1}%  "),
                    Style::new().fg(Color::DarkGray),
                ),
                Span::styled("▕".to_string() + &"▰".repeat(mini), Style::new().fg(color)),
            ])
        })
        .collect();

    f.render_widget(Paragraph::new(lines), area);
}

// ---------------------------------------------------------------------------
// Pie de ayuda
// ---------------------------------------------------------------------------

fn render_footer(f: &mut Frame, area: Rect, screen: Screen) {
    let keys: &[(&str, &str)] = match screen {
        Screen::Dashboard => &[("Tab", "explorador"), ("r", "refrescar"), ("q", "salir")],
        Screen::Explorer => &[
            ("↑↓", "mover"),
            ("⏎", "entrar"),
            ("←", "subir"),
            ("s", "ordenar"),
            ("r", "reescanear"),
            ("Tab", "tipos"),
            ("q", "salir"),
        ],
        Screen::Types => &[
            ("Tab", "discos"),
            ("r", "reescanear"),
            ("1/2/3", "ir a pestaña"),
            ("q", "salir"),
        ],
    };

    let mut spans = Vec::new();
    for (key, desc) in keys {
        spans.push(Span::styled(
            format!(" {key} "),
            Style::new().fg(Color::Black).bg(Color::Cyan),
        ));
        spans.push(Span::styled(
            format!(" {desc}   "),
            Style::new().fg(Color::DarkGray),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
