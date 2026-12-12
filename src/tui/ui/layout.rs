//! Layout utilities for the TUI

use ratatui::prelude::*;

/// Calculate the layout for the main view
pub fn main_layout(area: Rect) -> (Rect, Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    (chunks[0], chunks[1])
}

/// Calculate centered popup area
pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

/// Calculate the visible range for a list with scrolling
pub fn visible_range(total_items: usize, selected: usize, view_height: usize) -> (usize, usize) {
    if total_items == 0 || view_height == 0 {
        return (0, 0);
    }

    // Keep selected item in the middle when possible
    let half_height = view_height / 2;

    let start = if selected < half_height {
        0
    } else if selected >= total_items.saturating_sub(half_height) {
        total_items.saturating_sub(view_height)
    } else {
        selected.saturating_sub(half_height)
    };

    let end = (start + view_height).min(total_items);

    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_visible_range_empty() {
        assert_eq!(visible_range(0, 0, 10), (0, 0));
    }

    #[test]
    fn test_visible_range_small_list() {
        // List smaller than view
        assert_eq!(visible_range(5, 2, 10), (0, 5));
    }

    #[test]
    fn test_visible_range_large_list() {
        // List larger than view, selected in middle
        let (start, end) = visible_range(100, 50, 20);
        assert!(start <= 50);
        assert!(end > 50);
        assert_eq!(end - start, 20);
    }
}
