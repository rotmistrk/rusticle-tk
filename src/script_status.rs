//! ScriptStatusBar — a single-row view with left and right text sections.

use txv_core::prelude::*;

/// A simple statusbar with left-aligned and right-aligned text.
pub struct ScriptStatusBar {
    state: ViewState,
    left: String,
    right: String,
}

impl ScriptStatusBar {
    pub fn new() -> Self {
        Self {
            state: ViewState::default(),
            left: String::new(),
            right: String::new(),
        }
    }

    pub fn set_left(&mut self, text: &str) {
        self.left = text.to_string();
        self.state.mark_dirty();
    }

    pub fn set_right(&mut self, text: &str) {
        self.right = text.to_string();
        self.state.mark_dirty();
    }

    pub fn left(&self) -> &str {
        &self.left
    }

    pub fn right(&self) -> &str {
        &self.right
    }
}

impl Default for ScriptStatusBar {
    fn default() -> Self {
        Self::new()
    }
}

impl View for ScriptStatusBar {
    delegate_view_state!(state, override { draw, handle });

    fn draw(&mut self) {
        let buf = self.state.buffer_mut();
        let w = buf.width() as usize;
        let style = Style::default();
        buf.hline(0, 0, w as u16, ' ', style);

        if !self.left.is_empty() {
            let left: String = self.left.chars().take(w).collect();
            buf.print(0, 0, &left, style);
        }
        if !self.right.is_empty() {
            let right: String = self.right.chars().take(w).collect();
            let rx = w.saturating_sub(right.len());
            buf.print(rx as u16, 0, &right, style);
        }
    }

    fn handle(&mut self, _event: &Event) -> HandleResult {
        HandleResult::Ignored
    }
}
