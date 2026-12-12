//! Observation tree widget

use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::models::{Observation, ObservationLevel, ObservationType};
use crate::tui::app::App;

/// Draw the observation tree
pub fn draw(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let trace_name = app
        .get_selected_trace()
        .and_then(|t| t.name.as_ref())
        .map(|n| format!(" {} ", n))
        .unwrap_or_else(|| " Observations ".to_string());

    let title = format!(" {} ({}) ", trace_name, app.observations.len());

    let border_style = if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style);

    let inner_area = block.inner(area);
    frame.render_widget(block, area);

    if app.visible_observations.is_empty() {
        let empty_text = "No observations";
        let paragraph = Paragraph::new(empty_text)
            .style(Style::default().fg(Color::DarkGray))
            .alignment(Alignment::Center);
        frame.render_widget(paragraph, inner_area);
        return;
    }

    // Build tree lines
    let mut lines: Vec<Line> = Vec::new();

    for (i, obs_id) in app.visible_observations.iter().enumerate() {
        if let Some(obs) = app.observations.get(obs_id) {
            let is_selected = i == app.selected_obs_index && focused;
            let depth = calculate_depth(app, obs_id);
            let has_children = app
                .observation_tree
                .get(&Some(obs_id.clone()))
                .map(|c| !c.is_empty())
                .unwrap_or(false);
            let is_expanded = app.expanded_observations.contains(obs_id);

            let line = format_observation_line(obs, depth, has_children, is_expanded, is_selected);
            lines.push(line);
        }
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner_area);
}

/// Calculate the depth of an observation in the tree
fn calculate_depth(app: &App, obs_id: &str) -> usize {
    let mut depth = 0;
    let mut current_id = Some(obs_id.to_string());

    while let Some(id) = current_id {
        if let Some(obs) = app.observations.get(&id) {
            if let Some(parent_id) = &obs.parent_observation_id {
                depth += 1;
                current_id = Some(parent_id.clone());
            } else {
                break;
            }
        } else {
            break;
        }
    }

    depth
}

/// Format a single observation line
fn format_observation_line(
    obs: &Observation,
    depth: usize,
    has_children: bool,
    is_expanded: bool,
    selected: bool,
) -> Line<'static> {
    // Build indent with tree characters
    let indent = "  ".repeat(depth);

    // Tree branch character
    let branch = if has_children {
        if is_expanded {
            "▼ "
        } else {
            "▶ "
        }
    } else {
        "  "
    };

    // Type indicator
    let type_indicator = match obs.observation_type {
        ObservationType::Span => ("S", Color::Blue),
        ObservationType::Generation => ("G", Color::Magenta),
        ObservationType::Event => ("E", Color::Cyan),
        ObservationType::Agent => ("A", Color::Yellow),
        ObservationType::Tool => ("T", Color::Green),
        ObservationType::Chain => ("C", Color::Blue),
        ObservationType::Retriever => ("R", Color::LightBlue),
        ObservationType::Evaluator => ("V", Color::LightMagenta),
        ObservationType::Embedding => ("B", Color::LightGreen),
        ObservationType::Guardrail => ("D", Color::Red),
    };

    // Level indicator
    let level_color = match obs.level {
        ObservationLevel::Debug => Color::DarkGray,
        ObservationLevel::Default => Color::White,
        ObservationLevel::Warning => Color::Yellow,
        ObservationLevel::Error => Color::Red,
    };

    // Name
    let name = obs
        .name
        .as_ref()
        .map(|n| truncate(n, 30))
        .unwrap_or_else(|| obs.id[..8].to_string());

    // Duration
    let duration = if let Some(end) = obs.end_time {
        let dur = end - obs.start_time;
        format_duration(dur.num_milliseconds())
    } else {
        "...".to_string()
    };

    // Cost/tokens
    let metrics = if obs.total_cost.is_some() || obs.total_usage > 0 {
        format!(
            " ${:.4} {}tok",
            obs.total_cost.unwrap_or(0.0),
            obs.total_usage
        )
    } else {
        String::new()
    };

    // Model (for generations)
    let model = obs
        .model
        .as_ref()
        .map(|m| format!(" [{}]", truncate(m, 15)))
        .unwrap_or_default();

    let mut spans = vec![
        Span::raw(indent),
        Span::raw(branch),
        Span::styled(
            format!("[{}]", type_indicator.0),
            Style::default().fg(type_indicator.1),
        ),
        Span::raw(" "),
        Span::styled(name, Style::default().fg(level_color)),
        Span::styled(model, Style::default().fg(Color::DarkGray)),
        Span::raw(" "),
        Span::styled(duration, Style::default().fg(Color::Gray)),
        Span::styled(metrics, Style::default().fg(Color::Green)),
    ];

    // Status message for errors
    if obs.level == ObservationLevel::Error {
        if let Some(ref msg) = obs.status_message {
            spans.push(Span::styled(
                format!(" - {}", truncate(msg, 30)),
                Style::default().fg(Color::Red),
            ));
        }
    }

    if selected {
        Line::from(spans).style(Style::default().bg(Color::Blue))
    } else {
        Line::from(spans)
    }
}

/// Truncate a string to max length with ellipsis
fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

/// Format duration in human-readable form
fn format_duration(ms: i64) -> String {
    if ms < 1000 {
        format!("{}ms", ms)
    } else if ms < 60000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{:.1}m", ms as f64 / 60000.0)
    }
}
