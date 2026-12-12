//! Keybinding definitions and help text

/// Get help text for all keybindings
pub fn get_help_text() -> Vec<(&'static str, &'static str)> {
    vec![
        // Navigation
        ("j / Down", "Move down"),
        ("k / Up", "Move up"),
        ("g / gg", "Go to first item"),
        ("G", "Go to last item"),
        ("PageUp", "Page up"),
        ("PageDown", "Page down"),
        ("", ""),
        // Pane Navigation
        ("Tab", "Switch between panes"),
        ("h / Left", "Focus trace list"),
        ("l / Right", "Focus observation tree"),
        ("", ""),
        // Actions
        ("Enter / Space", "Expand/collapse observation"),
        ("y", "Copy trace ID to clipboard"),
        ("o", "Open trace in browser"),
        ("r", "Refresh traces"),
        ("", ""),
        // Modes
        ("L", "Toggle live streaming mode"),
        ("/", "Enter search/filter mode"),
        (":", "Enter command mode"),
        ("?", "Show this help"),
        ("q / Ctrl+C", "Quit"),
        ("", ""),
        // Commands (in : mode)
        (":filter <expr>", "Filter traces"),
        (":refresh", "Refresh traces"),
        (":live", "Toggle live mode"),
        (":quit", "Quit"),
    ]
}

/// Get a formatted help string for display
pub fn get_help_display() -> String {
    let mut output = String::new();
    output.push_str("LLMTrace TUI - Keyboard Shortcuts\n");
    output.push_str("==================================\n\n");

    for (key, description) in get_help_text() {
        if key.is_empty() {
            output.push('\n');
        } else {
            output.push_str(&format!("  {:20} {}\n", key, description));
        }
    }

    output.push_str("\nFilter Examples:\n");
    output.push_str("  :filter name contains chat    - Filter by trace name\n");
    output.push_str("  :filter user = john           - Filter by user ID\n");
    output.push_str("  :filter bookmarked = true     - Show only bookmarked\n");
    output.push_str("  :filter                       - Clear filter\n");

    output
}

/// Key binding category
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCategory {
    Navigation,
    PaneControl,
    Actions,
    Modes,
    Commands,
}

/// A single key binding definition
#[derive(Debug, Clone)]
pub struct KeyBinding {
    pub key: &'static str,
    pub description: &'static str,
    pub category: KeyCategory,
}

/// Get all key bindings organized by category
pub fn get_keybindings() -> Vec<KeyBinding> {
    vec![
        // Navigation
        KeyBinding {
            key: "j",
            description: "Move down",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "k",
            description: "Move up",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "Down",
            description: "Move down",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "Up",
            description: "Move up",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "g",
            description: "Go to first",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "G",
            description: "Go to last",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "PageUp",
            description: "Page up",
            category: KeyCategory::Navigation,
        },
        KeyBinding {
            key: "PageDown",
            description: "Page down",
            category: KeyCategory::Navigation,
        },
        // Pane control
        KeyBinding {
            key: "Tab",
            description: "Switch panes",
            category: KeyCategory::PaneControl,
        },
        KeyBinding {
            key: "h",
            description: "Focus trace list",
            category: KeyCategory::PaneControl,
        },
        KeyBinding {
            key: "l",
            description: "Focus observations",
            category: KeyCategory::PaneControl,
        },
        KeyBinding {
            key: "Left",
            description: "Focus trace list",
            category: KeyCategory::PaneControl,
        },
        KeyBinding {
            key: "Right",
            description: "Focus observations",
            category: KeyCategory::PaneControl,
        },
        // Actions
        KeyBinding {
            key: "Enter",
            description: "Expand/collapse",
            category: KeyCategory::Actions,
        },
        KeyBinding {
            key: "Space",
            description: "Expand/collapse",
            category: KeyCategory::Actions,
        },
        KeyBinding {
            key: "y",
            description: "Copy trace ID",
            category: KeyCategory::Actions,
        },
        KeyBinding {
            key: "o",
            description: "Open in browser",
            category: KeyCategory::Actions,
        },
        KeyBinding {
            key: "r",
            description: "Refresh",
            category: KeyCategory::Actions,
        },
        // Modes
        KeyBinding {
            key: "L",
            description: "Toggle live mode",
            category: KeyCategory::Modes,
        },
        KeyBinding {
            key: "/",
            description: "Search/filter",
            category: KeyCategory::Modes,
        },
        KeyBinding {
            key: ":",
            description: "Command mode",
            category: KeyCategory::Modes,
        },
        KeyBinding {
            key: "?",
            description: "Help",
            category: KeyCategory::Modes,
        },
        KeyBinding {
            key: "q",
            description: "Quit",
            category: KeyCategory::Modes,
        },
        KeyBinding {
            key: "Ctrl+C",
            description: "Quit",
            category: KeyCategory::Modes,
        },
    ]
}
