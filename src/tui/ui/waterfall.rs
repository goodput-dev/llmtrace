//! ASCII timing waterfall visualization

use chrono::{DateTime, Utc};
use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::models::{Observation, ObservationType};
use crate::tui::app::App;

/// Draw the timing waterfall chart
pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(" Timing Waterfall ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner_area = block.inner(area);
    frame.render_widget(block, area);

    if app.visible_observations.is_empty() {
        return;
    }

    // Get trace start time and total duration
    let trace = match app.get_selected_trace() {
        Some(t) => t,
        None => return,
    };

    let trace_start = trace.timestamp.unwrap_or_else(Utc::now);

    // Find the total duration
    let mut max_end: DateTime<Utc> = trace_start;
    for obs in app.observations.values() {
        if let Some(end) = obs.end_time {
            if end > max_end {
                max_end = end;
            }
        }
    }

    let total_duration_ms = (max_end - trace_start).num_milliseconds().max(1);
    let chart_width = inner_area.width.saturating_sub(20) as i64; // Reserve space for label

    if chart_width <= 0 {
        return;
    }

    // Build waterfall lines
    let mut lines: Vec<Line> = Vec::new();

    // Header with time scale
    let scale_line = build_scale_line(total_duration_ms, chart_width as usize);
    lines.push(scale_line);
    lines.push(Line::from(""));

    // Draw each observation
    for obs_id in &app.visible_observations {
        if let Some(obs) = app.observations.get(obs_id) {
            let line = build_waterfall_line(obs, trace_start, total_duration_ms, chart_width);
            lines.push(line);
        }

        // Limit to available height
        if lines.len() >= inner_area.height as usize {
            break;
        }
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner_area);
}

/// Build the time scale header line
fn build_scale_line(total_ms: i64, width: usize) -> Line<'static> {
    let mut scale = String::new();

    // Time markers at 0%, 25%, 50%, 75%, 100%
    let markers = [0, 25, 50, 75, 100];
    let mut last_pos = 0;

    for pct in markers {
        let pos = (width as i64 * pct / 100) as usize;
        let time_ms = total_ms * pct / 100;
        let time_str = format_time(time_ms);

        // Pad to position
        if pos > last_pos {
            scale.push_str(&" ".repeat(pos - last_pos));
        }
        scale.push_str(&time_str);
        last_pos = pos + time_str.len();
    }

    Line::from(vec![
        Span::raw("                    "), // Offset for labels
        Span::styled(scale, Style::default().fg(Color::DarkGray)),
    ])
}

/// Build a waterfall line for an observation
fn build_waterfall_line(
    obs: &Observation,
    trace_start: DateTime<Utc>,
    total_ms: i64,
    chart_width: i64,
) -> Line<'static> {
    // Calculate position and width
    let start_offset = (obs.start_time - trace_start).num_milliseconds();
    let duration = obs
        .end_time
        .map(|e| (e - obs.start_time).num_milliseconds())
        .unwrap_or(0);

    let bar_start = ((start_offset * chart_width) / total_ms).max(0) as usize;
    let bar_width = ((duration * chart_width) / total_ms).max(1) as usize;

    // Label (truncated name)
    let label = obs
        .name
        .as_ref()
        .map(|n| truncate(n, 15))
        .unwrap_or_else(|| obs.id[..6].to_string());
    let label_padded = format!("{:<16}", label);

    // Build the bar
    let mut bar = String::new();

    // Leading space
    if bar_start > 0 {
        bar.push_str(&" ".repeat(bar_start.min(chart_width as usize)));
    }

    // The bar itself
    let bar_char = match obs.observation_type {
        ObservationType::Span => "█",
        ObservationType::Generation => "▓",
        ObservationType::Event => "▪",
        ObservationType::Agent => "▒",
        ObservationType::Tool => "░",
        ObservationType::Chain => "█",
        ObservationType::Retriever => "▒",
        ObservationType::Evaluator => "░",
        ObservationType::Embedding => "▒",
        ObservationType::Guardrail => "░",
    };
    let actual_bar_width = bar_width.min(chart_width as usize - bar_start);
    bar.push_str(&bar_char.repeat(actual_bar_width.max(1)));

    // Duration label
    let dur_label = format!(" {}", format_time(duration));

    // Color based on type
    let bar_color = match obs.observation_type {
        ObservationType::Span => Color::Blue,
        ObservationType::Generation => Color::Magenta,
        ObservationType::Event => Color::Cyan,
        ObservationType::Agent => Color::Yellow,
        ObservationType::Tool => Color::Green,
        ObservationType::Chain => Color::Blue,
        ObservationType::Retriever => Color::LightBlue,
        ObservationType::Evaluator => Color::LightMagenta,
        ObservationType::Embedding => Color::LightGreen,
        ObservationType::Guardrail => Color::Red,
    };

    Line::from(vec![
        Span::styled(label_padded, Style::default().fg(Color::White)),
        Span::raw(" "),
        Span::raw(" ".repeat(bar_start.min(chart_width as usize))),
        Span::styled(
            bar_char.repeat(actual_bar_width.max(1)),
            Style::default().fg(bar_color),
        ),
        Span::styled(dur_label, Style::default().fg(Color::DarkGray)),
    ])
}

/// Format time in milliseconds
fn format_time(ms: i64) -> String {
    if ms < 1000 {
        format!("{}ms", ms)
    } else if ms < 60000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{:.1}m", ms as f64 / 60000.0)
    }
}

/// Truncate a string
fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}
