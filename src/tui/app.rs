//! Application state and logic for the TUI

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use std::collections::HashMap;

use super::client::ApiClient;
use super::TuiConfig;
use crate::models::{Observation, Trace};

/// Application mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Normal browsing mode (vim navigation)
    Normal,
    /// Live streaming mode (auto-scroll new traces)
    Live,
    /// Command input mode (: prefix)
    Command,
    /// Search mode (/ prefix)
    Search,
    /// Help overlay
    Help,
}

/// Selected pane in split view
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePane {
    /// Trace list (left pane)
    TraceList,
    /// Observation tree (right pane)
    ObservationTree,
}

/// Application state
pub struct App {
    /// Configuration
    pub config: TuiConfig,
    /// API client
    client: Option<ApiClient>,
    /// Current mode
    pub mode: AppMode,
    /// Active pane
    pub active_pane: ActivePane,
    /// Whether the app should quit
    pub should_quit: bool,
    /// Status message
    pub status_message: Option<String>,

    // Trace list state
    /// All loaded traces
    pub traces: Vec<Trace>,
    /// Filtered trace indices (None = show all)
    pub filtered_indices: Option<Vec<usize>>,
    /// Currently selected trace index
    pub selected_trace_index: usize,
    /// Scroll offset for trace list
    pub trace_scroll_offset: usize,

    // Observation tree state
    /// Observations for selected trace (keyed by ID)
    pub observations: HashMap<String, Observation>,
    /// Observation tree structure (parent_id -> children)
    pub observation_tree: HashMap<Option<String>, Vec<String>>,
    /// Expanded observation IDs
    pub expanded_observations: std::collections::HashSet<String>,
    /// Selected observation ID
    pub selected_observation_id: Option<String>,
    /// Flattened visible observation list (for navigation)
    pub visible_observations: Vec<String>,
    /// Selected index in visible observations
    pub selected_obs_index: usize,

    // Input state
    /// Command input buffer
    pub command_input: String,
    /// Search input buffer
    pub search_input: String,
    /// Current filter expression
    pub filter_expr: Option<String>,

    // Connection state
    /// Whether connected to server
    pub connected: bool,
    /// Connection error message
    pub connection_error: Option<String>,

    // Live mode state
    /// Whether live streaming is active
    pub live_streaming: bool,
    /// Number of new traces since last view
    pub new_trace_count: usize,
}

impl App {
    /// Create a new App with the given configuration
    pub fn new(config: TuiConfig) -> Self {
        Self {
            config,
            client: None,
            mode: AppMode::Normal,
            active_pane: ActivePane::TraceList,
            should_quit: false,
            status_message: None,

            traces: Vec::new(),
            filtered_indices: None,
            selected_trace_index: 0,
            trace_scroll_offset: 0,

            observations: HashMap::new(),
            observation_tree: HashMap::new(),
            expanded_observations: std::collections::HashSet::new(),
            selected_observation_id: None,
            visible_observations: Vec::new(),
            selected_obs_index: 0,

            command_input: String::new(),
            search_input: String::new(),
            filter_expr: None,

            connected: false,
            connection_error: None,

            live_streaming: false,
            new_trace_count: 0,
        }
    }

    /// Connect to the server
    pub async fn connect(&mut self) -> Result<(), String> {
        let client = ApiClient::new(&self.config.server_url);

        // Test connection with health check
        match client.health_check().await {
            Ok(true) => {
                self.client = Some(client);
                self.connected = true;
                self.connection_error = None;
                self.status_message = Some(format!("Connected to {}", self.config.server_url));

                // Load initial traces
                self.load_traces().await;
                Ok(())
            }
            Ok(false) => {
                let err = "Server health check failed".to_string();
                self.connection_error = Some(err.clone());
                Err(err)
            }
            Err(e) => {
                self.connection_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Load traces from server
    pub async fn load_traces(&mut self) {
        if let Some(client) = &self.client {
            match client.get_traces(100, 0).await {
                Ok(traces) => {
                    self.traces = traces;
                    self.apply_filter();
                    if !self.traces.is_empty() && self.selected_trace_index == 0 {
                        self.load_observations_for_selected().await;
                    }
                }
                Err(e) => {
                    self.status_message = Some(format!("Failed to load traces: {}", e));
                }
            }
        }
    }

    /// Load observations for the currently selected trace
    pub async fn load_observations_for_selected(&mut self) {
        let trace_id = match self.get_selected_trace() {
            Some(t) => t.id.clone(),
            None => return,
        };

        if let Some(client) = &self.client {
            match client.get_observations(&trace_id).await {
                Ok(obs) => {
                    self.observations.clear();
                    self.observation_tree.clear();
                    self.visible_observations.clear();
                    self.selected_obs_index = 0;

                    // Build observation map and tree
                    for o in obs {
                        let parent = o.parent_observation_id.clone();
                        self.observation_tree
                            .entry(parent)
                            .or_default()
                            .push(o.id.clone());
                        self.observations.insert(o.id.clone(), o);
                    }

                    // Expand root level by default
                    if let Some(roots) = self.observation_tree.get(&None) {
                        for id in roots {
                            self.expanded_observations.insert(id.clone());
                        }
                    }

                    // Update visible observations
                    self.update_visible_observations();
                }
                Err(e) => {
                    self.status_message = Some(format!("Failed to load observations: {}", e));
                }
            }
        }
    }

    /// Update the list of visible observations based on expanded state
    fn update_visible_observations(&mut self) {
        self.visible_observations.clear();
        self.collect_visible_observations(None, 0);
    }

    /// Recursively collect visible observations
    fn collect_visible_observations(&mut self, parent_id: Option<String>, _depth: usize) {
        if let Some(children) = self.observation_tree.get(&parent_id).cloned() {
            for child_id in children {
                self.visible_observations.push(child_id.clone());
                if self.expanded_observations.contains(&child_id) {
                    self.collect_visible_observations(Some(child_id), _depth + 1);
                }
            }
        }
    }

    /// Get the currently selected trace
    pub fn get_selected_trace(&self) -> Option<&Trace> {
        let idx = if let Some(ref filtered) = self.filtered_indices {
            filtered.get(self.selected_trace_index).copied()?
        } else {
            self.selected_trace_index
        };
        self.traces.get(idx)
    }

    /// Get the currently selected observation
    pub fn get_selected_observation(&self) -> Option<&Observation> {
        let id = self.visible_observations.get(self.selected_obs_index)?;
        self.observations.get(id)
    }

    /// Set filter expression
    pub fn set_filter(&mut self, filter: &str) {
        if filter.is_empty() {
            self.filter_expr = None;
            self.filtered_indices = None;
        } else {
            self.filter_expr = Some(filter.to_string());
            self.apply_filter();
        }
    }

    /// Apply the current filter to traces
    fn apply_filter(&mut self) {
        if let Some(ref expr) = self.filter_expr {
            let mut indices = Vec::new();
            for (i, trace) in self.traces.iter().enumerate() {
                if self.matches_filter(trace, expr) {
                    indices.push(i);
                }
            }
            self.filtered_indices = Some(indices);
            self.selected_trace_index = 0;
        } else {
            self.filtered_indices = None;
        }
    }

    /// Check if a trace matches the filter expression
    fn matches_filter(&self, trace: &Trace, expr: &str) -> bool {
        // Simple filter parsing: "field op value"
        // Examples: "cost > 0.01", "name contains chat", "error = true"
        let parts: Vec<&str> = expr.split_whitespace().collect();

        if parts.len() < 3 {
            // Simple substring match on trace name
            return trace
                .name
                .as_ref()
                .map(|n| n.to_lowercase().contains(&expr.to_lowercase()))
                .unwrap_or(false);
        }

        let field = parts[0];
        let op = parts[1];
        let value = parts[2..].join(" ");

        match field {
            "name" => {
                let name = trace.name.as_deref().unwrap_or("");
                match op {
                    "=" | "==" => name == value,
                    "contains" | "~" => name.to_lowercase().contains(&value.to_lowercase()),
                    _ => false,
                }
            }
            "user" | "user_id" => {
                let user = trace.user_id.as_deref().unwrap_or("");
                match op {
                    "=" | "==" => user == value,
                    "contains" | "~" => user.to_lowercase().contains(&value.to_lowercase()),
                    _ => false,
                }
            }
            "env" | "environment" => {
                let env = trace.environment.as_deref().unwrap_or("");
                match op {
                    "=" | "==" => env == value,
                    _ => false,
                }
            }
            "bookmarked" => {
                let bookmarked = trace.bookmarked.unwrap_or(false);
                match op {
                    "=" | "==" => {
                        let val = value.parse::<bool>().unwrap_or(false);
                        bookmarked == val
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Toggle live streaming mode
    pub async fn toggle_live_mode(&mut self) {
        self.live_streaming = !self.live_streaming;
        if self.live_streaming {
            self.mode = AppMode::Live;
            self.status_message =
                Some("Live mode enabled - new traces will auto-scroll".to_string());
            // Start WebSocket connection for live updates
            if let Some(client) = &self.client {
                if let Err(e) = client.start_live_stream().await {
                    self.status_message = Some(format!("Failed to start live stream: {}", e));
                    self.live_streaming = false;
                    self.mode = AppMode::Normal;
                }
            }
        } else {
            self.mode = AppMode::Normal;
            self.status_message = Some("Live mode disabled".to_string());
            // Stop WebSocket connection
            if let Some(client) = &self.client {
                client.stop_live_stream().await;
            }
        }
    }

    /// Handle tick event (periodic updates)
    pub async fn on_tick(&mut self) {
        // Check for new traces in live mode
        if self.live_streaming {
            if let Some(client) = &self.client {
                if let Some(new_traces) = client.poll_live_traces().await {
                    self.new_trace_count += new_traces.len();
                    // Prepend new traces to the list
                    for trace in new_traces.into_iter().rev() {
                        self.traces.insert(0, trace);
                    }
                    self.apply_filter();
                    // Auto-scroll to top in live mode
                    self.selected_trace_index = 0;
                    self.trace_scroll_offset = 0;
                    // Load observations for new selected trace
                    self.load_observations_for_selected().await;
                }
            }
        }
    }

    /// Handle key event. Returns true if the app should quit.
    pub async fn handle_key(&mut self, key: KeyEvent) -> bool {
        match self.mode {
            AppMode::Help => {
                // Any key exits help
                self.mode = AppMode::Normal;
                false
            }
            AppMode::Command => self.handle_command_key(key).await,
            AppMode::Search => self.handle_search_key(key),
            AppMode::Normal | AppMode::Live => self.handle_normal_key(key).await,
        }
    }

    /// Handle key in normal/live mode
    async fn handle_normal_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            // Quit
            KeyCode::Char('q') => return true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return true,

            // Mode switching
            KeyCode::Char(':') => {
                self.mode = AppMode::Command;
                self.command_input.clear();
            }
            KeyCode::Char('/') => {
                self.mode = AppMode::Search;
                self.search_input.clear();
            }
            KeyCode::Char('?') => {
                self.mode = AppMode::Help;
            }
            KeyCode::Char('L') => {
                self.toggle_live_mode().await;
            }

            // Pane switching
            KeyCode::Tab => {
                self.active_pane = match self.active_pane {
                    ActivePane::TraceList => ActivePane::ObservationTree,
                    ActivePane::ObservationTree => ActivePane::TraceList,
                };
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.active_pane = ActivePane::TraceList;
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.active_pane = ActivePane::ObservationTree;
            }

            // Navigation
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_selection(1).await;
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_selection(-1).await;
            }
            KeyCode::Char('g') => {
                // gg to go to top (simplified: single g goes to top)
                self.goto_start().await;
            }
            KeyCode::Char('G') => {
                self.goto_end().await;
            }
            KeyCode::PageDown => {
                self.move_selection(10).await;
            }
            KeyCode::PageUp => {
                self.move_selection(-10).await;
            }

            // Half-page scroll
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_selection(15).await;
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_selection(-15).await;
            }

            // Expand/collapse
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.toggle_expand();
            }
            KeyCode::Char('e') => {
                self.expand_all();
            }
            KeyCode::Char('E') => {
                self.collapse_all();
            }

            // Actions
            KeyCode::Char('y') => {
                self.copy_trace_id();
            }
            KeyCode::Char('o') => {
                self.open_in_browser();
            }
            KeyCode::Char('r') => {
                self.load_traces().await;
                self.status_message = Some("Refreshed".to_string());
            }

            _ => {}
        }
        false
    }

    /// Handle key in command mode
    async fn handle_command_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.command_input.clear();
            }
            KeyCode::Enter => {
                let cmd = self.command_input.clone();
                self.mode = AppMode::Normal;
                self.command_input.clear();
                self.execute_command(&cmd).await;
            }
            KeyCode::Backspace => {
                self.command_input.pop();
            }
            KeyCode::Char(c) => {
                self.command_input.push(c);
            }
            _ => {}
        }
        false
    }

    /// Handle key in search mode
    fn handle_search_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.search_input.clear();
            }
            KeyCode::Enter => {
                let search = self.search_input.clone();
                self.mode = AppMode::Normal;
                self.set_filter(&search);
                self.status_message = Some(format!("Filter: {}", search));
            }
            KeyCode::Backspace => {
                self.search_input.pop();
            }
            KeyCode::Char(c) => {
                self.search_input.push(c);
            }
            _ => {}
        }
        false
    }

    /// Execute a command
    async fn execute_command(&mut self, cmd: &str) {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            return;
        }

        match parts[0] {
            "q" | "quit" => {
                self.should_quit = true;
            }
            "filter" | "f" => {
                if parts.len() > 1 {
                    let filter = parts[1..].join(" ");
                    self.set_filter(&filter);
                    self.status_message = Some(format!("Filter: {}", filter));
                } else {
                    self.set_filter("");
                    self.status_message = Some("Filter cleared".to_string());
                }
            }
            "refresh" | "r" => {
                self.load_traces().await;
                self.status_message = Some("Refreshed".to_string());
            }
            "live" => {
                self.toggle_live_mode().await;
            }
            "help" | "h" => {
                self.mode = AppMode::Help;
            }
            _ => {
                self.status_message = Some(format!("Unknown command: {}", parts[0]));
            }
        }
    }

    /// Move selection by delta
    async fn move_selection(&mut self, delta: i32) {
        match self.active_pane {
            ActivePane::TraceList => {
                let len = if let Some(ref filtered) = self.filtered_indices {
                    filtered.len()
                } else {
                    self.traces.len()
                };
                if len == 0 {
                    return;
                }

                let new_idx = if delta > 0 {
                    (self.selected_trace_index + delta as usize).min(len - 1)
                } else {
                    self.selected_trace_index.saturating_sub((-delta) as usize)
                };

                if new_idx != self.selected_trace_index {
                    self.selected_trace_index = new_idx;
                    self.load_observations_for_selected().await;
                }
            }
            ActivePane::ObservationTree => {
                let len = self.visible_observations.len();
                if len == 0 {
                    return;
                }

                self.selected_obs_index = if delta > 0 {
                    (self.selected_obs_index + delta as usize).min(len - 1)
                } else {
                    self.selected_obs_index.saturating_sub((-delta) as usize)
                };
            }
        }
    }

    /// Go to start of list
    async fn goto_start(&mut self) {
        match self.active_pane {
            ActivePane::TraceList => {
                if self.selected_trace_index != 0 {
                    self.selected_trace_index = 0;
                    self.trace_scroll_offset = 0;
                    self.load_observations_for_selected().await;
                }
            }
            ActivePane::ObservationTree => {
                self.selected_obs_index = 0;
            }
        }
    }

    /// Go to end of list
    async fn goto_end(&mut self) {
        match self.active_pane {
            ActivePane::TraceList => {
                let len = if let Some(ref filtered) = self.filtered_indices {
                    filtered.len()
                } else {
                    self.traces.len()
                };
                if len > 0 && self.selected_trace_index != len - 1 {
                    self.selected_trace_index = len - 1;
                    self.load_observations_for_selected().await;
                }
            }
            ActivePane::ObservationTree => {
                if !self.visible_observations.is_empty() {
                    self.selected_obs_index = self.visible_observations.len() - 1;
                }
            }
        }
    }

    /// Toggle expand/collapse for selected observation
    fn toggle_expand(&mut self) {
        if self.active_pane == ActivePane::ObservationTree {
            if let Some(id) = self
                .visible_observations
                .get(self.selected_obs_index)
                .cloned()
            {
                if self.expanded_observations.contains(&id) {
                    self.expanded_observations.remove(&id);
                } else {
                    self.expanded_observations.insert(id);
                }
                self.update_visible_observations();
            }
        }
    }

    /// Expand all observations
    fn expand_all(&mut self) {
        if self.active_pane == ActivePane::ObservationTree {
            for id in self.observations.keys() {
                self.expanded_observations.insert(id.clone());
            }
            self.update_visible_observations();
            self.status_message = Some("Expanded all observations".to_string());
        }
    }

    /// Collapse all observations
    fn collapse_all(&mut self) {
        if self.active_pane == ActivePane::ObservationTree {
            self.expanded_observations.clear();
            // Keep root level expanded
            if let Some(roots) = self.observation_tree.get(&None) {
                for id in roots {
                    self.expanded_observations.insert(id.clone());
                }
            }
            self.update_visible_observations();
            self.selected_obs_index = 0;
            self.status_message = Some("Collapsed all observations".to_string());
        }
    }

    /// Copy trace ID to clipboard
    fn copy_trace_id(&mut self) {
        if let Some(trace) = self.get_selected_trace() {
            match copypasta::ClipboardContext::new() {
                Ok(mut ctx) => {
                    use copypasta::ClipboardProvider;
                    if ctx.set_contents(trace.id.clone()).is_ok() {
                        self.status_message = Some(format!("Copied: {}", trace.id));
                    } else {
                        self.status_message = Some("Failed to copy to clipboard".to_string());
                    }
                }
                Err(_) => {
                    self.status_message = Some("Clipboard not available".to_string());
                }
            }
        }
    }

    /// Open trace in browser
    fn open_in_browser(&mut self) {
        if let Some(trace) = self.get_selected_trace() {
            let url = format!("{}/traces/{}", self.config.server_url, trace.id);
            if webbrowser::open(&url).is_ok() {
                self.status_message = Some(format!("Opened: {}", url));
            } else {
                self.status_message = Some("Failed to open browser".to_string());
            }
        }
    }

    /// Handle mouse event
    pub fn handle_mouse(&mut self, _mouse: MouseEvent) {
        // Mouse handling can be added later
    }

    /// Handle resize event
    pub fn handle_resize(&mut self, _width: u16, _height: u16) {
        // Resize handling can be added later
    }
}
