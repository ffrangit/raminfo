use std::{
    collections::VecDeque,
    env,
    io::{self, IsTerminal},
    time::{Duration, Instant},
};

use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use raminfo::{
    errors::{RaminfoError, Result},
    meminfo::MemoryUsage,
    output::format_bytes,
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

const INTERVAL: Duration = Duration::from_secs(1);
const WINDOW: Duration = Duration::from_secs(60);
const EXIT_KEYS: &str = "q/Esc/Ctrl+C Salir";

pub fn run(mut read_usage: impl FnMut() -> Result<MemoryUsage>) -> Result<()> {
    let stdout = io::stdout();
    if !stdout.is_terminal() || !io::stdin().is_terminal() {
        return Err(RaminfoError::InvalidInput(
            "--watch requiere una terminal. Usa --usage para obtener una instantánea".to_owned(),
        ));
    }

    let mut monitor = Monitor::start(&mut read_usage)?;
    let colors = env::var_os("NO_COLOR").is_none();
    let _session = TerminalSession::enter()?;
    // Register for resize events before drawing the first frame.
    event::poll(Duration::ZERO)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let mut next_sample = monitor.observed_at + INTERVAL;
    terminal.draw(|frame| render(frame, &monitor, colors))?;
    loop {
        let mut redraw = false;
        if event::poll(next_sample.saturating_duration_since(Instant::now()))? {
            match event::read()? {
                Event::Key(key) if is_exit_key(key) => return Ok(()),
                Event::Resize(..) => redraw = true,
                _ => {}
            }
        }

        if Instant::now() >= next_sample {
            let reading = read_usage();
            monitor.refresh(Instant::now(), reading);
            next_sample += INTERVAL;
            if next_sample <= monitor.observed_at {
                next_sample = monitor.observed_at + INTERVAL;
            }
            redraw = true;
        }

        if redraw {
            terminal.draw(|frame| render(frame, &monitor, colors))?;
        }
    }
}

fn is_exit_key(key: KeyEvent) -> bool {
    key.kind != KeyEventKind::Release
        && match key.code {
            KeyCode::Char('q') => key.modifiers.is_empty(),
            KeyCode::Esc => true,
            KeyCode::Char('c' | 'C') => key.modifiers.contains(KeyModifiers::CONTROL),
            _ => false,
        }
}

struct TerminalSession;

impl TerminalSession {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let session = Self;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(session)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
        let _ = disable_raw_mode();
    }
}

struct Sample {
    at: Instant,
    ram: f64,
    swap: Option<f64>,
}

struct Monitor {
    latest: MemoryUsage,
    samples: VecDeque<Sample>,
    observed_at: Instant,
    stale: bool,
}

impl Monitor {
    fn start(read_usage: impl FnOnce() -> Result<MemoryUsage>) -> Result<Self> {
        let latest = read_usage()?;
        let observed_at = Instant::now();
        let samples = VecDeque::from([Sample::new(observed_at, &latest)]);
        Ok(Self {
            latest,
            samples,
            observed_at,
            stale: false,
        })
    }

    fn refresh(&mut self, now: Instant, reading: Result<MemoryUsage>) {
        self.observed_at = now;
        self.stale = reading.is_err();
        if let Ok(usage) = reading {
            self.samples.push_back(Sample::new(now, &usage));
            self.latest = usage;
        }
        while self
            .samples
            .front()
            .is_some_and(|sample| now.duration_since(sample.at) >= WINDOW)
        {
            self.samples.pop_front();
        }
    }

    fn points(&self, percent: impl Fn(&Sample) -> Option<f64>) -> Vec<(f64, f64)> {
        self.samples
            .iter()
            .filter_map(|sample| {
                let age = self.observed_at.duration_since(sample.at).as_secs_f64();
                Some((-age, percent(sample)?))
            })
            .collect()
    }
}

impl Sample {
    fn new(at: Instant, usage: &MemoryUsage) -> Self {
        Self {
            at,
            ram: percent(usage.used_estimated_bytes, usage.total_bytes),
            swap: swap_percent(usage),
        }
    }
}

fn percent(used: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * (used as f64 / total as f64)
    }
}

fn swap_percent(usage: &MemoryUsage) -> Option<f64> {
    (usage.swap_total_bytes != 0).then(|| percent(usage.swap_used_bytes, usage.swap_total_bytes))
}

struct Panel<'a> {
    title: &'a str,
    accent: Color,
    figures: [(&'a str, u64); 3],
    usage: Option<f64>,
    points: Vec<(f64, f64)>,
}

fn render(frame: &mut Frame<'_>, monitor: &Monitor, colors: bool) {
    let area = frame.area();
    let mut footer = vec![Line::from(EXIT_KEYS)];
    if monitor.stale {
        if area.width >= 44 {
            footer[0] = Line::from(format!("{EXIT_KEYS}  ·  Datos desactualizados"));
        } else if area.height >= 4 {
            footer.push(Line::from("Datos desactualizados"));
        } else {
            footer[0] = Line::from(format!("{EXIT_KEYS} · Obsoleto"));
        }
    }

    let [body, controls] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(footer.len() as u16)]).areas(area);
    frame.render_widget(Paragraph::new(footer), controls);

    let halves = [Constraint::Fill(1), Constraint::Fill(1)];
    let [ram, swap] = if body.width >= 76 {
        Layout::horizontal(halves).spacing(2).areas(body)
    } else {
        Layout::vertical(halves).areas(body)
    };
    let usage = &monitor.latest;
    let accent = |color| if colors { color } else { Color::Reset };
    render_panel(
        frame,
        ram,
        Panel {
            title: "RAM",
            accent: accent(Color::Indexed(208)),
            figures: [
                ("Total", usage.total_bytes),
                ("Disponible", usage.available_bytes),
                ("Uso estimado", usage.used_estimated_bytes),
            ],
            usage: Some(percent(usage.used_estimated_bytes, usage.total_bytes)),
            points: monitor.points(|sample| Some(sample.ram)),
        },
    );
    render_panel(
        frame,
        swap,
        Panel {
            title: "Swap",
            accent: accent(Color::Cyan),
            figures: [
                ("Total", usage.swap_total_bytes),
                ("Libre", usage.swap_free_bytes),
                ("Usada", usage.swap_used_bytes),
            ],
            usage: swap_percent(usage),
            points: monitor.points(|sample| sample.swap),
        },
    );
}

fn render_panel(frame: &mut Frame<'_>, area: Rect, panel: Panel<'_>) {
    if area.is_empty() {
        return;
    }

    let style = Style::new().fg(panel.accent);
    let heading = style.add_modifier(Modifier::BOLD);
    let title = if panel.usage.is_some() {
        panel.title.to_owned()
    } else {
        format!("{} · Sin swap", panel.title)
    };
    let [total, free, used] = panel
        .figures
        .map(|(label, bytes)| format!("{label}  {}", format_bytes(bytes)));

    if area.height < 6 || area.width < 26 {
        let title = Span::styled(title, heading);
        let lines = match area.height {
            1 => vec![Line::from(vec![
                title,
                Span::raw(format!("  {total}  {free}  {used}")),
            ])],
            2 => vec![
                Line::from(vec![title, Span::raw(format!("  {total}"))]),
                Line::from(format!("{free}  {used}")),
            ],
            _ => vec![
                Line::from(vec![title, Span::raw(format!("  {total}"))]),
                Line::from(free),
                Line::from(used),
            ],
        };
        frame.render_widget(Paragraph::new(lines), area);
        return;
    }

    let [summary, mut plot] = Layout::vertical([Constraint::Length(6), Constraint::Min(0)])
        .spacing(u16::from(area.height >= 12))
        .areas(area);
    let block = Block::bordered()
        .title(Span::styled(format!(" {title} "), heading))
        .border_style(style);
    let inner = block.inner(summary);
    frame.render_widget(block, summary);
    let [figures, bar] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(vec![Line::from(total), Line::from(free), Line::from(used)]),
        figures,
    );
    let Some(usage) = panel.usage else {
        return;
    };
    let label = format!(" {usage:.1} %");
    let width = usize::from(bar.width).saturating_sub(label.len());
    let filled = (width as f64 * usage / 100.0).round() as usize;
    frame.render_widget(
        Line::from(vec![
            Span::styled("█".repeat(filled), style),
            Span::raw("░".repeat(width - filled)),
            Span::raw(label),
        ]),
        bar,
    );
    if plot.height >= 4 {
        // Las celdas de terminal suelen ser el doble de altas que de anchas.
        let width = plot
            .width
            .min(plot.height.saturating_mul(2).saturating_add(4).max(32));
        plot.x += (plot.width - width) / 2;
        plot.width = width;
        plot.height = plot.height.min((width - 4) / 2);
        render_history(frame, plot, &panel.points, style);
    }
}

fn history_columns(points: &[(f64, f64)], width: u16) -> Vec<Option<f64>> {
    let mut columns = vec![None; usize::from(width)];
    let mut previous = None;
    for &(time, usage) in points {
        // Reservar el extremo derecho para la lectura actual.
        let age = -time * f64::from(width - 1) / WINDOW.as_secs_f64();
        let x = usize::from(width - 1) - age.ceil() as usize;

        // Unir solo lecturas consecutivas. Un fallo o una pausa deja un hueco.
        if let Some((last_time, last_x, last_usage)) = previous {
            if x > last_x + 1 && time - last_time <= INTERVAL.as_secs_f64() * 1.5 {
                for (i, column) in columns[last_x + 1..x].iter_mut().enumerate() {
                    let progress = (i + 1) as f64 / (x - last_x) as f64;
                    *column = Some(last_usage + (usage - last_usage) * progress);
                }
            }
        }
        // Si varias lecturas comparten una columna, conservar el pico.
        columns[x] = Some(usage.max(columns[x].unwrap_or(usage)));
        previous = Some((time, x, usage));
    }
    columns
}

fn render_history(frame: &mut Frame<'_>, area: Rect, points: &[(f64, f64)], style: Style) {
    let block = Block::bordered()
        .border_style(style)
        .title_bottom(" −60 s ")
        .title_bottom(Line::from(" Ahora ").right_aligned());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [scale, graph] =
        Layout::horizontal([Constraint::Length(6), Constraint::Fill(1)]).areas(inner);
    let buffer = frame.buffer_mut();
    let bottom = graph.bottom() - 1;
    let row_at =
        |percent: f64| bottom - (percent / 100.0 * f64::from(graph.height - 1)).round() as u16;
    buffer.set_string(scale.x, scale.y, "100 %", Style::new());
    buffer.set_string(scale.x, bottom, "  0 %", Style::new());
    if graph.height >= 5 {
        buffer.set_string(scale.x, row_at(50.0), " 50 %", Style::new());
    }

    let ridge = style.add_modifier(Modifier::BOLD);
    let fill = style.add_modifier(Modifier::DIM);
    let columns = history_columns(points, graph.width);
    let mut previous_y = None;
    for (i, &usage) in columns.iter().enumerate() {
        let Some(usage) = usage else {
            previous_y = None;
            continue;
        };
        let x = graph.left() + i as u16;
        let y = row_at(usage);
        let last = previous_y.unwrap_or(y);
        let next = columns
            .get(i + 1)
            .copied()
            .flatten()
            .map(row_at)
            .unwrap_or(y);
        let slope = match y.cmp(&last) {
            std::cmp::Ordering::Less if next > y => '^',
            std::cmp::Ordering::Less => '/',
            std::cmp::Ordering::Greater => '\\',
            std::cmp::Ordering::Equal => '_',
        };
        for row in y + 1..=bottom {
            buffer[(x, row)].set_char(':').set_style(fill);
        }
        for row in y.min(last) + 1..y.max(last) {
            buffer[(x, row)].set_char('|').set_style(ridge);
        }
        buffer[(x, y)].set_char(slope).set_style(ridge);
        previous_y = Some(y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raminfo::meminfo::memory_usage;
    use ratatui::backend::TestBackend;

    fn reading(ram_available: u64, swap_total: u64, swap_free: u64) -> Result<MemoryUsage> {
        memory_usage(&format!(
            "MemTotal: 1024 kB\nMemAvailable: {ram_available} kB\nSwapTotal: {swap_total} kB\nSwapFree: {swap_free} kB\n"
        ))
    }

    #[test]
    fn starts_with_one_real_sample_and_propagates_initial_errors() {
        let monitor = Monitor::start(|| reading(512, 1024, 768)).unwrap();
        assert_eq!(monitor.points(|sample| Some(sample.ram)), [(0.0, 50.0)]);
        assert_eq!(monitor.points(|sample| sample.swap), [(0.0, 25.0)]);

        let Err(error) = Monitor::start(|| memory_usage("")) else {
            panic!("se esperaba un error en la primera lectura");
        };
        assert!(error.to_string().contains("MemTotal"));
    }

    #[test]
    fn keeps_valid_values_during_failures_and_expires_samples_by_age() {
        let mut monitor = Monitor::start(|| reading(512, 1024, 768)).unwrap();
        let start = monitor.observed_at;

        monitor.refresh(start + INTERVAL, memory_usage(""));
        assert!(monitor.stale);
        assert_eq!(monitor.latest.available_bytes, 512 * 1024);
        assert_eq!(monitor.points(|sample| Some(sample.ram)), [(-1.0, 50.0)]);

        monitor.refresh(start + 2 * INTERVAL, reading(256, 1024, 0));
        assert!(!monitor.stale);
        assert_eq!(monitor.latest.available_bytes, 256 * 1024);
        assert_eq!(
            monitor.points(|sample| Some(sample.ram)),
            [(-2.0, 50.0), (0.0, 75.0)]
        );
        assert_eq!(
            monitor.points(|sample| sample.swap),
            [(-2.0, 25.0), (0.0, 100.0)]
        );

        monitor.refresh(start + WINDOW, memory_usage(""));
        assert_eq!(monitor.points(|sample| Some(sample.ram)), [(-58.0, 75.0)]);
        monitor.refresh(start + WINDOW + 2 * INTERVAL, memory_usage(""));
        assert!(monitor.samples.is_empty());
        assert_eq!(monitor.latest.available_bytes, 256 * 1024);
    }

    fn dashboard(
        monitor: &Monitor,
        width: u16,
        height: u16,
        colors: bool,
    ) -> (Vec<String>, Vec<Color>) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render(frame, monitor, colors))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect();
        let colors = buffer.content().iter().map(|cell| cell.fg).collect();
        (rows, colors)
    }

    #[test]
    fn monochrome_keeps_bars_and_both_fixed_scale_charts() {
        let monitor = Monitor::start(|| reading(0, 1024, 1024)).unwrap();
        let (rows, colors) = dashboard(&monitor, 96, 18, false);
        assert!(rows[0].contains("RAM") && rows[0].contains("Swap"));
        let screen = rows.join("\n");
        for label in ["│100 %", "│  0 %", "−60 s", "Ahora"] {
            assert_eq!(screen.matches(label).count(), 2, "{screen}");
        }
        assert!(rows[4].contains('█') && rows[4].contains('░'));
        assert_eq!(rows[5].matches('┘').count(), 2);
        assert!(rows[6].trim().is_empty());
        assert_eq!(rows[7].matches('┌').count(), 2);
        assert!(rows[8].contains("_│"));
        assert!(rows[15].contains(":│") && rows[15].contains("_│"));
        assert!(colors.iter().all(|color| *color == Color::Reset));
    }

    #[test]
    fn history_interpolates_neighbors_leaves_gaps_and_preserves_peaks() {
        let points = [(-4.0, 0.0), (-3.0, 80.0), (-1.0, 25.0), (0.0, 50.0)];
        let wide = history_columns(&points, 121);
        assert!(wide[..112].iter().all(Option::is_none));
        assert_eq!(wide[112..115], [Some(0.0), Some(40.0), Some(80.0)]);
        assert_eq!(wide[115..118], [None; 3]);
        assert_eq!(wide[118..], [Some(25.0), Some(37.5), Some(50.0)]);
        assert_eq!(history_columns(&points, 6)[4..], [Some(80.0), Some(50.0)]);
    }

    #[test]
    fn history_draws_filled_ascii_slopes_below_each_bar() {
        let mut monitor = Monitor::start(|| reading(1000, 1024, 24)).unwrap();
        let start = monitor.observed_at;
        for i in 1_u32..60 {
            let free = u64::from((i % 20).abs_diff(10) * 100);
            monitor.refresh(start + i * INTERVAL, reading(free, 1024, 1024 - free));
        }
        for (width, height) in [(100, 25), (54, 40)] {
            let (rows, _) = dashboard(&monitor, width, height, false);
            let screen = rows.join("\n");
            assert_eq!(screen.matches("Ahora").count(), 2);
            for mark in ['/', '\\', '^', ':'] {
                assert!(screen.matches(mark).count() >= 2, "{screen}");
            }
        }
    }

    #[test]
    fn narrow_dashboard_keeps_figures_exit_keys_and_no_swap_status() {
        let mut monitor = Monitor::start(|| reading(512, 0, 0)).unwrap();
        assert!(monitor.points(|sample| sample.swap).is_empty());

        let (rows, colors) = dashboard(&monitor, 34, 7, true);
        assert!(rows[0].contains("RAM") && rows[0].contains("1.00 MiB"));
        assert!(rows[1].contains("Disponible") && rows[2].contains("Uso estimado"));
        assert!(rows[3].contains("Sin swap"));
        assert!(rows[4].contains("Libre") && rows[5].contains("Usada"));
        assert!(rows[6].contains(EXIT_KEYS));
        assert!(colors.contains(&Color::Indexed(208)) && colors.contains(&Color::Cyan));

        monitor.refresh(monitor.observed_at + INTERVAL, memory_usage(""));
        let (rows, _) = dashboard(&monitor, 34, 8, false);
        assert!(rows[6].contains(EXIT_KEYS));
        assert!(rows[7].contains("Datos desactualizados"));
    }
}
