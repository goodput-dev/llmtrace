//! Trace list widget

use chrono::{DateTime, Local, Utc};
use ratatui::prelude::*;
use ratatui::widgets::*;

use super::layout::visible_range;
use crate::models::Trace;
use crate::tui::app::App;

/// Draw the trace list
pub fn draw(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let title = if app.live_streaming {
        format!(" Traces [LIVE] ({}) ", app.traces.len())
    } else {
        format!(" Traces ({}) ", app.traces.len())
    };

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

    // Get visible traces
    let traces: Vec<&Trace> = if let Some(ref filtered) = app.filtered_indices {
        filtered.iter().filter_map(|&i| app.traces.get(i)).collect()
    } else {
        app.traces.iter().collect()
    };

    if traces.is_empty() {
        let empty_text = if app.filter_expr.is_some() {
            "No traces match filter"
        } else {
            "No traces found"
        };
        let paragraph = Paragraph::new(empty_text)
            .style(Style::default().fg(Color::DarkGray))
            .alignment(Alignment::Center);
        frame.render_widget(paragraph, inner_area);
        return;
    }

    // Calculate visible range
    let view_height = inner_area.height as usize;
    let (start, end) = visible_range(traces.len(), app.selected_trace_index, view_height);

    // Build list items
    let items: Vec<ListItem> = traces[start..end]
        .iter()
        .enumerate()
        .map(|(i, trace)| {
            let idx = start + i;
            let is_selected = idx == app.selected_trace_index;
            format_trace_item(trace, is_selected)
        })
        .collect();

    let list = List::new(items);
    frame.render_widget(list, inner_area);
}

/// Format a single trace as a list item
fn format_trace_item(trace: &Trace, selected: bool) -> ListItem<'static> {
    // Format: [ENV] Name - User @ Time
    let env_badge = trace
        .environment
        .as_ref()
        .map(|e| format!("[{}]", e.to_uppercase()))
        .unwrap_or_else(|| "[---]".to_string());

    let name = trace
        .name
        .as_ref()
        .map(|n| truncate(n, 25))
        .unwrap_or_else(|| trace.id[..8].to_string());

    let user = trace
        .user_id
        .as_ref()
        .map(|u| format!("@{}", truncate(u, 10)))
        .unwrap_or_default();

    let time = trace
        .timestamp
        .map(format_timestamp)
        .unwrap_or_else(|| "---".to_string());

    let bookmarked = if trace.bookmarked.unwrap_or(false) {
        "*"
    } else {
        " "
    };

    let _line = format!("{} {} {} {} {}", bookmarked, env_badge, name, user, time);

    let style = if selected {
        Style::default().bg(Color::Blue).fg(Color::White)
    } else {
        Style::default()
    };

    // Add color based on environment
    let env_color = match trace.environment.as_deref() {
        Some("prod") | Some("production") => Color::Red,
        Some("staging") => Color::Yellow,
        Some("dev") | Some("development") => Color::Green,
        Some("test") => Color::Cyan,
        _ => Color::White,
    };

    let spans = vec![
        Span::styled(bookmarked, Style::default().fg(Color::Yellow)),
        Span::raw(" "),
        Span::styled(env_badge, Style::default().fg(env_color)),
        Span::raw(" "),
        Span::styled(name, style),
        Span::raw(" "),
        Span::styled(user, Style::default().fg(Color::DarkGray)),
        Span::raw(" "),
        Span::styled(time, Style::default().fg(Color::DarkGray)),
    ];

    if selected {
        ListItem::new(Line::from(spans)).style(Style::default().bg(Color::Blue))
    } else {
        ListItem::new(Line::from(spans))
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

/// Format a timestamp for display
fn format_timestamp(ts: DateTime<Utc>) -> String {
    let local: DateTime<Local> = ts.into();
    let now = Local::now();

    // If today, show just time
    if local.date_naive() == now.date_naive() {
        local.format("%H:%M:%S").to_string()
    } else {
        local.format("%m-%d %H:%M").to_string()
    }
}
