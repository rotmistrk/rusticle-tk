//! Widget event polling — detects state changes and fires script callbacks.

use std::collections::HashMap;

use rusticle::interpreter::Interpreter;

use txv_widgets::{FileTreeData, InputLine, ListView, TabBar, TreeView};

use crate::desktop::TkDesktop;
use crate::event_mgr::EventState;
use crate::tk_bridge::{get_widget, Shared};
use crate::widget_mgr::StringListData;

/// Snapshot of widget state for change detection.
#[derive(Default)]
pub struct WidgetPoller {
    cursors: HashMap<String, usize>,
    texts: HashMap<String, String>,
    /// Pending Enter key — set before dispatch, cleared after poll.
    enter_pressed: bool,
}

impl WidgetPoller {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call before dispatching an Enter key event.
    pub fn note_enter(&mut self) {
        self.enter_pressed = true;
    }

    /// Poll widget state and fire callbacks. `desktop` is the live desktop from Program.
    /// `shared` is used to temporarily restore desktop so bridge commands work during eval.
    pub fn poll(
        &mut self,
        interp: &mut Interpreter,
        events: &EventState,
        desktop: &mut TkDesktop,
        shared: &Shared,
    ) {
        let enter = self.enter_pressed;
        self.enter_pressed = false;

        let mut to_fire: Vec<(String, String)> = Vec::new(); // (script, arg)

        for ((widget_id, event_name), proc_name) in &events.widget_handlers {
            match event_name.as_str() {
                "on-select" => {
                    if let Some(val) = self.check_cursor_changed_val(desktop, widget_id) {
                        to_fire.push((proc_name.clone(), val));
                    }
                }
                "on-activate" => {
                    if enter {
                        if let Some(val) = get_selected_value(desktop, widget_id) {
                            to_fire.push((proc_name.clone(), val));
                        }
                    }
                }
                "on-change" => {
                    if let Some(val) = self.check_change_val(desktop, widget_id) {
                        to_fire.push((proc_name.clone(), val));
                    }
                }
                "on-submit" => {
                    if enter {
                        if let Some(val) = get_input_text(desktop, widget_id) {
                            to_fire.push((proc_name.clone(), val));
                        }
                    }
                }
                _ => {}
            }
        }

        if !to_fire.is_empty() {
            // Swap desktop into shared state so bridge commands work during eval
            if let Ok(mut st) = shared.lock() {
                std::mem::swap(&mut st.desktop, desktop);
            }
            for (script, arg) in &to_fire {
                let call = if arg.is_empty() || script.contains(' ') || script.starts_with('{') {
                    script.clone()
                } else {
                    format!("{script} {{{arg}}}")
                };
                let _ = interp.eval(&call);
            }
            // Swap it back
            if let Ok(mut st) = shared.lock() {
                std::mem::swap(&mut st.desktop, desktop);
            }
        }
    }

    fn check_cursor_changed_val(&mut self, desktop: &mut TkDesktop, id: &str) -> Option<String> {
        let cursor = get_list_cursor(desktop, id).or_else(|| get_tree_cursor(desktop, id));
        let cur = cursor?;
        let prev = self.cursors.get(id).copied();
        if prev != Some(cur) {
            let is_init = prev.is_none();
            self.cursors.insert(id.to_string(), cur);
            if !is_init {
                return get_selected_value(desktop, id);
            }
        }
        None
    }

    fn check_change_val(&mut self, desktop: &mut TkDesktop, id: &str) -> Option<String> {
        if let Ok(inp) = get_widget::<InputLine>(desktop, id, "") {
            let text = inp.text().to_string();
            let prev = self.texts.get(id);
            if prev.map(|s| s.as_str()) != Some(&text) {
                let is_init = prev.is_none();
                self.texts.insert(id.to_string(), text.clone());
                if !is_init {
                    return Some(text);
                }
            }
            return None;
        }
        if let Ok(tb) = get_widget::<TabBar>(desktop, id, "") {
            let idx = tb.active_index();
            let prev = self.cursors.get(id).copied();
            if prev != Some(idx) {
                let is_init = prev.is_none();
                self.cursors.insert(id.to_string(), idx);
                if !is_init {
                    return Some(idx.to_string());
                }
            }
        }
        None
    }
}

fn get_list_cursor(desktop: &mut TkDesktop, id: &str) -> Option<usize> {
    get_widget::<ListView<StringListData>>(desktop, id, "")
        .ok()
        .map(|lv| lv.cursor())
}

fn get_tree_cursor(desktop: &mut TkDesktop, id: &str) -> Option<usize> {
    get_widget::<TreeView<FileTreeData>>(desktop, id, "")
        .ok()
        .map(|tv| tv.cursor())
}

fn get_selected_value(desktop: &mut TkDesktop, id: &str) -> Option<String> {
    if let Ok(lv) = get_widget::<ListView<StringListData>>(desktop, id, "") {
        let idx = lv.cursor();
        return Some(lv.data().selected_text(idx));
    }
    if let Ok(tv) = get_widget::<TreeView<FileTreeData>>(desktop, id, "") {
        let path = tv.data().path(tv.cursor()).display().to_string();
        return Some(path);
    }
    None
}

fn get_input_text(desktop: &mut TkDesktop, id: &str) -> Option<String> {
    get_widget::<InputLine>(desktop, id, "")
        .ok()
        .map(|inp| inp.text().to_string())
}
