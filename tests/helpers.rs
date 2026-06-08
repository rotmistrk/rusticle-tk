//! Test harness for rusticle-tk scenario tests.
//!
//! Mirrors the kairn/f4 TestHarness pattern: eval a script, build Program,
//! inject keys, run cycles, assert on screen content.

#![allow(dead_code)]

use tempfile::TempDir;
use txv_core::event::{KeyCode, KeyMod};
use txv_core::program::{CommandContext, Program};
use txv_core::run::MockBackend;
use txv_core::status_bar::{StatusBar, StatusSlot};

use txv_widgets::KeyLabelView;

use rusticle::interpreter::Interpreter;
use rusticle_tk::event_mgr::{EventState, CM_SCRIPT_BASE};
use rusticle_tk::keyspec::{format_key_label, parse_keyspec};
use rusticle_tk::timer_mgr::TimerManager;
use rusticle_tk::tk_bridge::{self, Shared};
use rusticle_tk::widget_poll::WidgetPoller;

/// Scenario test harness.
pub struct TestHarness {
    pub interp: Interpreter,
    pub program: Program,
    pub backend: MockBackend,
    pub shared: Shared,
    binding_scripts: Vec<String>,
    pub poller: WidgetPoller,
    pub timers: TimerManager,
}

impl TestHarness {
    /// Create harness from a script string. Evaluates the script, builds Program.
    pub fn from_script(script: &str) -> Self {
        Self::from_script_with_size(script, 80, 24)
    }

    /// Create with custom terminal size.
    pub fn from_script_with_size(script: &str, width: u16, height: u16) -> Self {
        let mut interp = Interpreter::new();
        let shared = tk_bridge::register_all(&mut interp);

        interp
            .eval(script)
            .unwrap_or_else(|e| panic!("script eval failed: {e}"));

        let (events, desktop) = {
            let mut st = shared.lock().unwrap();
            st.has_run = true;
            let desktop = std::mem::take(&mut st.desktop);
            let events = std::mem::take(&mut st.events);
            (events, desktop)
        };

        let (program, binding_scripts) = build_program(&events, desktop);
        // Put widget handlers and quit handler back so they're accessible during event loop
        if let Ok(mut st) = shared.lock() {
            st.events.widget_handlers = events.widget_handlers.clone();
            st.events.quit_handler = events.quit_handler.clone();
        }
        let backend = MockBackend::new(width, height);

        // Load timers
        let mut timers = TimerManager::new();
        timers.load(&events.timers);

        Self {
            interp,
            program,
            backend,
            shared,
            binding_scripts,
            poller: WidgetPoller::new(),
            timers,
        }
    }

    /// Load and eval a script file.
    pub fn from_file(path: &str) -> Self {
        let script =
            std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
        Self::from_script(&script)
    }

    /// Inject a key event.
    pub fn inject_key(&mut self, code: KeyCode, mods: KeyMod) {
        if code == KeyCode::Enter && mods == KeyMod::NONE {
            self.poller.note_enter();
        }
        self.backend.inject_key(code, mods);
    }

    /// Inject a string (char by char).
    pub fn inject_str(&mut self, s: &str) {
        self.backend.inject_str(s);
    }

    /// Run N cycles of the event loop.
    pub fn run_cycles(&mut self, n: usize) {
        // Set backend pointer so dialog commands can use exec_view
        let backend_ptr = &mut self.backend as *mut MockBackend as *mut dyn txv_core::run::Backend;
        if let Ok(mut st) = self.shared.lock() {
            st.backend_ptr = Some(backend_ptr);
        }

        let interp = &mut self.interp as *mut Interpreter;
        let scripts = &self.binding_scripts;
        let shared = &self.shared;
        let poller = &mut self.poller as *mut WidgetPoller;
        self.program.run_cycles(
            &mut self.backend,
            &mut |ctx| {
                let ip = unsafe { &mut *interp };
                let pl = unsafe { &mut *poller };
                handle_command(ip, scripts, shared, pl, ctx);
            },
            n,
        );

        // Clear backend pointer
        if let Ok(mut st) = self.shared.lock() {
            st.backend_ptr = None;
        }

        // Poll widget events after cycles complete
        self.poll_widgets();
    }

    /// Advance simulated time and fire expired timers.
    pub fn advance_time(&mut self, ms: u64) {
        self.timers
            .tick_simulated(ms, &mut self.interp, &self.shared);
    }

    /// Poll widget state and fire callbacks.
    fn poll_widgets(&mut self) {
        let handlers = {
            let st = self.shared.lock().unwrap();
            if st.events.widget_handlers.is_empty() {
                return;
            }
            st.events.widget_handlers.clone()
        };
        let mut tmp_events = EventState::new();
        tmp_events.widget_handlers = handlers;
        let desktop = self.program.desktop_mut();
        if let Some(any) = desktop.as_any_mut() {
            if let Some(tk_desktop) = any.downcast_mut::<rusticle_tk::desktop::TkDesktop>() {
                self.poller
                    .poll(&mut self.interp, &tmp_events, tk_desktop, &self.shared);
            }
        }
    }

    /// Check if text appears anywhere on screen.
    pub fn contains(&self, text: &str) -> bool {
        self.backend.contains(text)
    }

    /// Check if text appears in content area (excludes status bar).
    pub fn content_contains(&self, text: &str) -> bool {
        self.backend.content_contains(text)
    }

    /// Get a specific row's text.
    pub fn row(&self, y: u16) -> String {
        self.backend.row(y)
    }

    /// Get full screen text.
    pub fn screen_text(&self) -> String {
        self.backend.screen_text()
    }

    /// Whether the program received CM_QUIT.
    pub fn quit(&self) -> bool {
        self.program.should_quit()
    }

    /// Eval a script in the interpreter (e.g., to check variable state).
    /// Temporarily swaps desktop back into shared state so bridge commands work.
    pub fn eval(&mut self, script: &str) -> String {
        // Swap desktop from Program into SharedState
        let desktop = self.program.desktop_mut();
        if let Some(any) = desktop.as_any_mut() {
            if let Some(tk) = any.downcast_mut::<rusticle_tk::desktop::TkDesktop>() {
                if let Ok(mut st) = self.shared.lock() {
                    std::mem::swap(&mut st.desktop, tk);
                }
            }
        }
        let result = self
            .interp
            .eval(script)
            .unwrap_or_else(|e| panic!("eval failed: {e}"))
            .as_str()
            .into_owned();
        // Swap it back
        let desktop = self.program.desktop_mut();
        if let Some(any) = desktop.as_any_mut() {
            if let Some(tk) = any.downcast_mut::<rusticle_tk::desktop::TkDesktop>() {
                if let Ok(mut st) = self.shared.lock() {
                    std::mem::swap(&mut st.desktop, tk);
                }
            }
        }
        result
    }
}

/// Build a Program from EventState and desktop (same logic as event_mgr::run_event_loop).
fn build_program(
    events: &EventState,
    desktop: rusticle_tk::desktop::TkDesktop,
) -> (Program, Vec<String>) {
    let mut bar = StatusBar::new();
    let mut bindings: Vec<(&String, &String)> = events.key_bindings.iter().collect();
    bindings.sort_by_key(|(k, _)| k.as_str());

    let binding_scripts: Vec<String> = bindings.iter().map(|(_, s)| s.to_string()).collect();

    for (i, (keyspec, _)) in bindings.iter().enumerate() {
        if let Some(key_event) = parse_keyspec(keyspec) {
            let cmd_id = CM_SCRIPT_BASE + i as u16;
            let label = format_key_label(keyspec);
            bar.add(StatusSlot::new(Box::new(KeyLabelView::new(
                key_event, cmd_id, label,
            ))));
        }
    }

    let program = Program::new(Box::new(bar), Box::new(desktop));
    (program, binding_scripts)
}

/// Handle commands from the event loop.
fn handle_command(
    interp: &mut Interpreter,
    binding_scripts: &[String],
    shared: &Shared,
    _poller: &mut WidgetPoller,
    ctx: &mut CommandContext,
) {
    let cmd = ctx.command();

    if cmd >= CM_SCRIPT_BASE {
        let idx = (cmd - CM_SCRIPT_BASE) as usize;
        if let Some(script) = binding_scripts.get(idx) {
            // Swap desktop into shared so bridge commands work
            let desktop = ctx.desktop_mut();
            if let Some(any) = desktop.as_any_mut() {
                if let Some(tk) = any.downcast_mut::<rusticle_tk::desktop::TkDesktop>() {
                    if let Ok(mut st) = shared.lock() {
                        std::mem::swap(&mut st.desktop, tk);
                    }
                    let _ = interp.eval(script);
                    if let Ok(mut st) = shared.lock() {
                        std::mem::swap(&mut st.desktop, tk);
                    }
                }
            }
        }
    }

    // Check if a script requested quit
    if let Ok(st) = shared.lock() {
        if st.events.quit_requested {
            // Run quit handler if defined
            let quit_handler = st.events.quit_handler.clone();
            if let Some(ref handler) = quit_handler {
                let handler = handler.clone();
                drop(st);
                let result = interp.eval(&handler);
                let cancelled = result
                    .as_ref()
                    .map(|v| v.as_str() == "cancel")
                    .unwrap_or(false);
                if cancelled {
                    // Suppress quit
                    if let Ok(mut st) = shared.lock() {
                        st.events.quit_requested = false;
                    }
                    return;
                }
                ctx.sink().push_command(txv_core::commands::CM_QUIT, None);
            } else {
                ctx.sink().push_command(txv_core::commands::CM_QUIT, None);
            }
        }
    }
}

/// Create a temp directory with given files (for tree/files tests).
pub fn temp_project(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for (path, content) in files {
        let full = dir.path().join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, content).unwrap();
    }
    dir
}
