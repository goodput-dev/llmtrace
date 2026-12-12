//! Terminal User Interface for LLMTrace
//!
//! A Ratatui-based TUI for exploring traces, viewing live data, and debugging
//! LLM applications from the terminal. Connects to a running LLMTrace server
//! via HTTP and WebSocket.
//!
//! ## Features
//!
//! - Browse traces with vim-style navigation (j/k, gg/G)
//! - View observation trees with expand/collapse
//! - Live streaming mode with auto-scroll
//! - SQL-like filtering (`:filter cost > 0.01`)
//! - ASCII timing waterfall visualization
//! - Copy trace IDs, open in browser
//!
//! ## Usage
//!
//! ```bash
//! llmtrace tui                           # Connect to localhost:8080
//! llmtrace tui --url http://server:8080  # Connect to specific server
//! llmtrace tui --live                    # Start in live mode
//! ```

pub mod app;
pub mod client;
pub mod event;
pub mod keybindings;
pub mod ui;

use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;
use std::io;

pub use app::{App, AppMode};
pub use event::EventHandler;

/// Configuration for the TUI
#[derive(Debug, Clone)]
pub struct TuiConfig {
    /// Server URL to connect to
    pub server_url: String,
    /// Start in live streaming mode
    pub live_mode: bool,
    /// Initial filter expression
    pub filter: Option<String>,
    /// Tick rate in milliseconds (for UI updates)
    pub tick_rate_ms: u64,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            server_url: "http://localhost:8080".to_string(),
            live_mode: false,
            filter: None,
            tick_rate_ms: 250,
        }
    }
}

/// Run the TUI application
pub async fn run(config: TuiConfig) -> io::Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app and event handler
    let mut app = App::new(config.clone());
    let event_handler = EventHandler::new(config.tick_rate_ms);

    // Connect to server
    if let Err(e) = app.connect().await {
        // Restore terminal before showing error
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()?;
        return Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("Failed to connect to {}: {}", config.server_url, e),
        ));
    }

    // Start in live mode if requested
    if config.live_mode {
        app.toggle_live_mode().await;
    }

    // Apply initial filter if specified
    if let Some(filter) = config.filter {
        app.set_filter(&filter);
    }

    // Run the main loop
    let result = run_app(&mut terminal, &mut app, event_handler).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

/// Main application loop
async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut event_handler: EventHandler,
) -> io::Result<()> {
    loop {
        // Draw UI
        terminal.draw(|f| ui::draw(f, app))?;

        // Handle events
        if let Some(event) = event_handler.next().await {
            match event {
                event::Event::Tick => {
                    app.on_tick().await;
                }
                event::Event::Key(key) => {
                    if app.handle_key(key).await {
                        return Ok(());
                    }
                }
                event::Event::Mouse(mouse) => {
                    app.handle_mouse(mouse);
                }
                event::Event::Resize(width, height) => {
                    app.handle_resize(width, height);
                }
            }
        }
    }
}
