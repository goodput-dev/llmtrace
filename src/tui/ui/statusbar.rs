//! Status bar widget

use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::{App, AppMode};

/// Draw the status bar
pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    // Build status line components
    let mut spans = Vec::new();

    // Mode indicator
    let (mode_text, mode_color) = match app.mode {
        AppMode::Normal => ("NORMAL", Color::Blue),
        AppMode::Live => ("LIVE", Color::Green),
        AppMode::Command => ("COMMAND", Color::Yellow),
        AppMode::Search => ("SEARCH", Color::Cyan),
        AppMode::Help => ("HELP", Color::Magenta),
    };

    spans.push(Span::styled(
        format!(" {} ", mode_text),
        Style::default().fg(Color::Black).bg(mode_color),
    ));

    spans.push(Span::raw(" "));

    // Connection status
    if app.connected {
        spans.push(Span::styled("●", Style::default().fg(Color::Green)));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            truncate(&app.config.server_url, 30),
            Style::default().fg(Color::DarkGray),
        ));
    } else {
        spans.push(Span::styled("○", Style::default().fg(Color::Red)));
        spans.push(Span::raw(" Disconnected"));
    }

    spans.push(Span::raw(" │ "));

    // Filter indicator
    if let Some(ref filter) = app.filter_expr {
        spans.push(Span::styled("Filter: ", Style::default().fg(Color::Yellow)));
        spans.push(Span::styled(
            truncate(filter, 20),
            Style::default().fg(Color::White),
        ));
        spans.push(Span::raw(" │ "));
    }

    // Trace count
    let trace_count = if let Some(ref filtered) = app.filtered_indices {
        format!("{}/{}", filtered.len(), app.traces.len())
    } else {
        app.traces.len().to_string()
    };
    spans.push(Span::styled(
        format!("Traces: {}", trace_count),
        Style::default().fg(Color::White),
    ));

    // New traces in live mode
    if app.live_streaming && app.new_trace_count > 0 {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!("+{} new", app.new_trace_count),
            Style::default().fg(Color::Green),
        ));
    }

    // Fill remaining space
    let left_content = Line::from(spans);

    // Right side: help hint and status message
    let mut right_spans = Vec::new();

    // Status message (if any)
    if let Some(ref msg) = app.status_message {
        right_spans.push(Span::styled(
            truncate(msg, 40),
            Style::default().fg(Color::DarkGray),
        ));
        right_spans.push(Span::raw(" │ "));
    }

    // Help hint
    right_spans.push(Span::styled("?:Help", Style::default().fg(Color::DarkGray)));
    right_spans.push(Span::raw(" "));
    right_spans.push(Span::styled("q:Quit", Style::default().fg(Color::DarkGray)));
    right_spans.push(Span::raw(" "));

    let right_content = Line::from(right_spans);

    // Create a layout to position left and right content
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    // Render left content
    let left_paragraph =
        Paragraph::new(left_content).style(Style::default().bg(Color::DarkGray).fg(Color::White));
    frame.render_widget(left_paragraph, chunks[0]);

    // Render right content (right-aligned)
    let right_paragraph = Paragraph::new(right_content)
        .style(Style::default().bg(Color::DarkGray).fg(Color::White))
        .alignment(Alignment::Right);
    frame.render_widget(right_paragraph, chunks[1]);
}

/// Truncate a string
fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}
