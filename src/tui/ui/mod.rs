//! UI components for the TUI

pub mod layout;
pub mod observation_tree;
pub mod statusbar;
pub mod trace_list;
pub mod waterfall;

use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::tui::app::{ActivePane, App, AppMode};
use crate::tui::keybindings::get_help_display;

/// Draw the entire UI
pub fn draw(frame: &mut Frame, app: &App) {
    // Main layout: vertical split for status bar
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(1), // Status bar
        ])
        .split(frame.area());

    let main_area = chunks[0];
    let status_area = chunks[1];

    // Draw main content
    if app.mode == AppMode::Help {
        draw_help(frame, main_area);
    } else {
        draw_main_view(frame, app, main_area);
    }

    // Draw status bar
    statusbar::draw(frame, app, status_area);

    // Draw command/search input if in those modes
    match app.mode {
        AppMode::Command => {
            draw_command_input(frame, app);
        }
        AppMode::Search => {
            draw_search_input(frame, app);
        }
        _ => {}
    }
}

/// Draw the main split view
fn draw_main_view(frame: &mut Frame, app: &App, area: Rect) {
    // Horizontal split: trace list on left, observations on right
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    // Trace list
    trace_list::draw(
        frame,
        app,
        chunks[0],
        app.active_pane == ActivePane::TraceList,
    );

    // Observation tree or detail view
    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(chunks[1]);

    observation_tree::draw(
        frame,
        app,
        right_chunks[0],
        app.active_pane == ActivePane::ObservationTree,
    );
    waterfall::draw(frame, app, right_chunks[1]);
}

/// Draw help overlay
fn draw_help(frame: &mut Frame, area: Rect) {
    let help_text = get_help_display();

    let block = Block::default()
        .title(" Help (press any key to close) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(help_text)
        .block(block)
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, area);
}

/// Draw command input popup
fn draw_command_input(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Position at bottom of screen
    let input_area = Rect {
        x: 0,
        y: area.height.saturating_sub(3),
        width: area.width,
        height: 3,
    };

    let block = Block::default()
        .title(" Command ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    let input_text = format!(":{}", app.command_input);
    let paragraph = Paragraph::new(input_text)
        .block(block)
        .style(Style::default().fg(Color::White));

    frame.render_widget(Clear, input_area);
    frame.render_widget(paragraph, input_area);

    // Show cursor
    frame.set_cursor_position(Position::new(
        input_area.x + 1 + app.command_input.len() as u16 + 1,
        input_area.y + 1,
    ));
}

/// Draw search input popup
fn draw_search_input(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Position at bottom of screen
    let input_area = Rect {
        x: 0,
        y: area.height.saturating_sub(3),
        width: area.width,
        height: 3,
    };

    let block = Block::default()
        .title(" Search/Filter ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));

    let input_text = format!("/{}", app.search_input);
    let paragraph = Paragraph::new(input_text)
        .block(block)
        .style(Style::default().fg(Color::White));

    frame.render_widget(Clear, input_area);
    frame.render_widget(paragraph, input_area);

    // Show cursor
    frame.set_cursor_position(Position::new(
        input_area.x + 1 + app.search_input.len() as u16 + 1,
        input_area.y + 1,
    ));
}
