//! Scenario tests using the TestHarness (M0 verification + M1 widget events).

mod helpers;

use helpers::TestHarness;
use txv_core::event::{KeyCode, KeyMod};

// ── M0: Basic rendering and quit ────────────────────────────────────

#[test]
fn hello_renders_content() {
    let mut h = TestHarness::from_script(HELLO_SCRIPT);
    h.run_cycles(3);
    assert!(
        h.content_contains("Hello, rusticle-tk!"),
        "expected 'Hello, rusticle-tk!' on screen, got:\n{}",
        h.screen_text()
    );
}

#[test]
fn hello_statusbar_shows_key_binding() {
    let mut h = TestHarness::from_file("examples/hello.tcl");
    h.run_cycles(3);
    assert!(
        h.contains("^Q"),
        "expected '^Q' key label in status bar, got:\n{}",
        h.screen_text()
    );
}

#[test]
fn ctrl_q_quits() {
    let mut h = TestHarness::from_file("examples/hello.tcl");
    h.run_cycles(2);
    h.inject_key(KeyCode::Char('q'), KeyMod::CTRL);
    h.run_cycles(3);
    assert!(h.quit(), "expected program to quit after Ctrl-Q");
}

// ── M1: Widget event dispatch ───────────────────────────────────────

#[test]
fn list_on_select_fires_on_cursor_move() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set l [list create]
        list set-items $l {alpha beta gamma}
        window add $win $l -side fill
        context state { set selected "" }
        proc on_sel {val} { set state::selected $val }
        list on-select $l on_sel
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    let val = h.eval("set state::selected");
    assert_eq!(val, "", "should not fire on-select initially");

    h.inject_key(KeyCode::Down, KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set state::selected");
    assert_eq!(val, "beta", "on-select should fire with 'beta' after Down");
}

#[test]
fn list_on_activate_fires_on_enter() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set l [list create]
        list set-items $l {one two three}
        window add $win $l -side fill
        context state { set activated "" }
        proc on_act {val} { set state::activated $val }
        list on-activate $l on_act
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set state::activated");
    assert_eq!(val, "one", "on-activate should fire with 'one' on Enter");
}

#[test]
fn input_on_change_fires_on_keystroke() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set inp [input create]
        window add $win $inp -side fill
        context state { set changed 0 }
        input on-change $inp { incr state::changed }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    h.inject_key(KeyCode::Char('a'), KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set state::changed");
    assert_eq!(val, "1", "on-change should fire once after typing 'a'");

    h.inject_key(KeyCode::Char('b'), KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set state::changed");
    assert_eq!(val, "2", "on-change should fire again after typing 'b'");
}

#[test]
fn input_on_submit_fires_on_enter() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set inp [input create]
        window add $win $inp -side fill
        context state { set submitted "" }
        proc on_sub {text} { set state::submitted $text }
        input on-submit $inp on_sub
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    h.inject_str("hello");
    h.run_cycles(3);

    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set state::submitted");
    assert_eq!(val, "hello", "on-submit should fire with 'hello' on Enter");
}

const HELLO_SCRIPT: &str = r#"
set win [window create "Hello"]
set txt [text create -content "Hello, rusticle-tk!"]
window add $win $txt -side fill
bind Ctrl-Q { app quit }
app run
"#;

// ── M2: Timer execution ────────────────────────────────────────────

#[test]
fn timer_one_shot_fires_once() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set count 0 }
        after 100 { incr state::count }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(1);

    // Before deadline
    h.advance_time(50);
    let val = h.eval("set state::count");
    assert_eq!(val, "0", "should not fire before deadline");

    // After deadline
    h.advance_time(60);
    let val = h.eval("set state::count");
    assert_eq!(val, "1", "should fire once after 100ms");

    // Should not fire again
    h.advance_time(200);
    let val = h.eval("set state::count");
    assert_eq!(val, "1", "one-shot should not fire again");
}

#[test]
fn timer_repeat_fires_multiple_times() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set ticks 0 }
        after 50 -repeat { incr state::ticks }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(1);

    h.advance_time(50);
    let val = h.eval("set state::ticks");
    assert_eq!(val, "1", "should fire after first 50ms");

    h.advance_time(50);
    let val = h.eval("set state::ticks");
    assert_eq!(val, "2", "should fire again after second 50ms");

    h.advance_time(50);
    let val = h.eval("set state::ticks");
    assert_eq!(val, "3", "should fire again after third 50ms");
}

// ── M3: Quit handler ───────────────────────────────────────────────

#[test]
fn quit_handler_fires_before_quit() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set cleanup_ran 0 }
        app on-quit { incr state::cleanup_ran }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::Char('q'), KeyMod::CTRL);
    h.run_cycles(3);

    assert!(h.quit(), "should still quit");
    let val = h.eval("set state::cleanup_ran");
    assert_eq!(val, "1", "quit handler should have run");
}

#[test]
fn quit_handler_cancel_aborts_quit() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        app on-quit { return "cancel" }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::Char('q'), KeyMod::CTRL);
    h.run_cycles(3);

    assert!(!h.quit(), "quit should be cancelled");
}

// ── M4: Dialog modals ──────────────────────────────────────────────

#[test]
fn dialog_confirm_returns_true_on_enter() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set answer "" }
        bind F1 { set state::answer [dialog confirm "Delete?"] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    // Inject: F1 triggers dialog, then Enter confirms (Yes is focused by default)
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::answer");
    assert_eq!(val, "1", "confirm should return true (1) on Enter");
}

#[test]
fn dialog_confirm_returns_false_on_escape() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set answer "" }
        bind F1 { set state::answer [dialog confirm "Delete?"] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Esc, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::answer");
    assert_eq!(val, "0", "confirm should return false (0) on Escape");
}

#[test]
fn dialog_prompt_returns_text_on_enter() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set name "" }
        bind F1 { set state::name [dialog prompt "Name:"] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_str("Alice");
    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::name");
    assert_eq!(val, "Alice", "prompt should return typed text on Enter");
}

#[test]
fn tabbar_on_change_fires_on_switch() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set tb [tabbar create]
        tabbar add $tb "Tab1"
        tabbar add $tb "Tab2"
        window add $win $tb -side top -height 1
        set txt [text create -content "content"]
        window add $win $txt -side fill
        set active_tab ""
        tabbar on-change $tb { set active_tab [tabbar active $tb] }
        bind F2 { tabbar set-active $tb 1 }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    // Switch tab via F2 binding
    h.inject_key(KeyCode::F(2), KeyMod::NONE);
    h.run_cycles(3);

    let val = h.eval("set active_tab");
    assert_eq!(val, "1", "tabbar on-change should fire with index 1");
}

// ── M5: Notify & Statusbar ─────────────────────────────────────────

#[test]
fn statusbar_left_right_render_separately() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create -content "body"]
        set status [statusbar create]
        statusbar left $status "Left Text"
        statusbar right $status "Right"
        window add $win $status -side bottom -height 1
        window add $win $txt -side fill
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(3);

    // Script statusbar is in the desktop area (row 22, since Program statusbar is row 23)
    let row = h.row(22);
    assert!(
        row.contains("Left Text"),
        "should show left text, got: '{row}'"
    );
    assert!(
        row.contains("Right"),
        "should show right text, got: '{row}'"
    );
}

#[test]
fn notify_sets_notification() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        bind F1 { notify "Saved!" }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.run_cycles(3);

    let notif = h.shared.lock().unwrap().events.notification.clone();
    assert_eq!(notif, Some("Saved!".to_string()));
}

// ── M6: Menu & Fuzzy-Select ────────────────────────────────────────

#[test]
fn fuzzy_select_returns_first_on_enter() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set picked "" }
        bind F1 { set state::picked [fuzzy-select {apple banana cherry}] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    // F1 opens fuzzy-select, Enter selects first item
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::picked");
    assert_eq!(
        val, "apple",
        "fuzzy-select should return first item on Enter"
    );
}

#[test]
fn fuzzy_select_returns_navigated_item() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set picked "" }
        bind F1 { set state::picked [fuzzy-select {apple banana cherry}] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    // F1 opens, Down moves to banana, Enter selects
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Down, KeyMod::NONE);
    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::picked");
    assert_eq!(
        val, "banana",
        "fuzzy-select should return 'banana' after Down+Enter"
    );
}

#[test]
fn fuzzy_select_returns_empty_on_escape() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        context state { set picked "none" }
        bind F1 { set state::picked [fuzzy-select {apple banana cherry}] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    h.run_cycles(2);
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Esc, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::picked");
    assert_eq!(val, "", "fuzzy-select should return empty on Escape");
}

#[test]
fn menu_show_returns_selected_item() {
    let mut h = TestHarness::from_script(
        r#"
        set win [window create "test"]
        set txt [text create]
        window add $win $txt -side fill
        set m [menu create {Open Save Quit}]
        context state { set choice "" }
        bind F1 { set state::choice [menu show $m] }
        bind Ctrl-Q { app quit }
        app run
        "#,
    );
    // Inject F1 + Enter before running — avoids timing issues
    h.inject_key(KeyCode::F(1), KeyMod::NONE);
    h.inject_key(KeyCode::Enter, KeyMod::NONE);
    h.run_cycles(5);

    let val = h.eval("set state::choice");
    assert_eq!(val, "Open", "menu show should return first item on Enter");
}
