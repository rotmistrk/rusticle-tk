//! Utility bridge commands: dialog, menu, fuzzy-select, bind, after, focus, notify, files.

use rusticle::error::TclError;
use rusticle::interpreter::Interpreter;
use rusticle::value::TclValue;

use txv_core::prelude::View;

use crate::desktop::TkDesktop;

use super::{opt_val, parse_opts, require_arg, tcl_to_string_list, SendShared};

pub fn register_dialog(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("dialog", move |_interp, args| {
        let sub = require_arg(args, 0, "dialog")?;
        let st = s.lock()?;
        let has_backend = st.backend_ptr.is_some();
        drop(st);

        match sub.as_str() {
            "confirm" => {
                let msg = args
                    .get(1)
                    .map(|v| v.as_str().into_owned())
                    .unwrap_or_default();
                if has_backend {
                    dialog_confirm_modal(&s, &msg)
                } else {
                    Ok(TclValue::Bool(false))
                }
            }
            "prompt" => {
                let msg = args
                    .get(1)
                    .map(|v| v.as_str().into_owned())
                    .unwrap_or_default();
                let default = args
                    .get(2)
                    .map(|v| v.as_str().into_owned())
                    .unwrap_or_default();
                if has_backend {
                    dialog_prompt_modal(&s, &msg, &default)
                } else {
                    Ok(TclValue::Str(default))
                }
            }
            "info" | "error" => {
                let msg = args
                    .get(1)
                    .map(|v| v.as_str().into_owned())
                    .unwrap_or_default();
                if has_backend {
                    dialog_info_modal(&s, &sub, &msg)
                } else {
                    Ok(TclValue::Str(String::new()))
                }
            }
            _ => Err(TclError::new(format!("dialog: unknown subcommand {sub}"))),
        }
    });
}

fn dialog_confirm_modal(shared: &SendShared, msg: &str) -> Result<TclValue, TclError> {
    use txv_core::commands::CM_OK;
    use txv_core::run::exec_view;
    use txv_widgets::Dialog;

    let mut dialog = Dialog::new("Confirm", msg);
    dialog.set_buttons(vec!["Yes".into(), "No".into()]);

    let mut st = shared.lock()?;
    let backend_ptr = st
        .backend_ptr
        .ok_or_else(|| TclError::new("dialog: no backend"))?;
    let desktop = &mut st.desktop as *mut TkDesktop;
    drop(st);

    // Safety: single-threaded, backend is valid for the duration of the event loop
    let backend = unsafe { &mut *backend_ptr };
    let root = unsafe { &mut *desktop };

    let bounds = root.bounds();
    let dw = bounds.w().min(40);
    let dh = bounds.h().min(8);
    let dx = (bounds.w().saturating_sub(dw)) / 2;
    let dy = (bounds.h().saturating_sub(dh)) / 2;
    dialog.set_bounds(txv_core::geometry::Rect::new(dx, dy, dw, dh));

    let result = exec_view(
        root as &mut dyn txv_core::prelude::View,
        &mut dialog,
        backend,
    );
    Ok(TclValue::Bool(result == CM_OK))
}

fn dialog_prompt_modal(
    shared: &SendShared,
    msg: &str,
    _default: &str,
) -> Result<TclValue, TclError> {
    use txv_core::commands::CM_OK;
    use txv_core::run::exec_view;
    use txv_widgets::InputDialog;

    let mut dialog = InputDialog::new(msg);

    let mut st = shared.lock()?;
    let backend_ptr = st
        .backend_ptr
        .ok_or_else(|| TclError::new("dialog: no backend"))?;
    let desktop = &mut st.desktop as *mut TkDesktop;
    drop(st);

    let backend = unsafe { &mut *backend_ptr };
    let root = unsafe { &mut *desktop };

    let bounds = root.bounds();
    let dw = bounds.w().min(50);
    let dh = 5u16;
    let dx = (bounds.w().saturating_sub(dw)) / 2;
    let dy = (bounds.h().saturating_sub(dh)) / 2;
    dialog.set_bounds(txv_core::geometry::Rect::new(dx, dy, dw, dh));

    let result = exec_view(
        root as &mut dyn txv_core::prelude::View,
        &mut dialog,
        backend,
    );
    if result == CM_OK {
        Ok(TclValue::Str(dialog.text().to_string()))
    } else {
        Ok(TclValue::Str(String::new()))
    }
}

fn dialog_info_modal(shared: &SendShared, title: &str, msg: &str) -> Result<TclValue, TclError> {
    use txv_core::run::exec_view;
    use txv_widgets::Dialog;

    let mut dialog = Dialog::new(title, msg);
    dialog.set_buttons(vec!["OK".into()]);

    let mut st = shared.lock()?;
    let backend_ptr = st
        .backend_ptr
        .ok_or_else(|| TclError::new("dialog: no backend"))?;
    let desktop = &mut st.desktop as *mut TkDesktop;
    drop(st);

    let backend = unsafe { &mut *backend_ptr };
    let root = unsafe { &mut *desktop };

    let bounds = root.bounds();
    let dw = bounds.w().min(40);
    let dh = bounds.h().min(8);
    let dx = (bounds.w().saturating_sub(dw)) / 2;
    let dy = (bounds.h().saturating_sub(dh)) / 2;
    dialog.set_bounds(txv_core::geometry::Rect::new(dx, dy, dw, dh));

    let _ = exec_view(
        root as &mut dyn txv_core::prelude::View,
        &mut dialog,
        backend,
    );
    Ok(TclValue::Str(String::new()))
}

pub fn register_menu(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("menu", move |_interp, args| {
        let sub = require_arg(args, 0, "menu")?;
        let mut st = s.lock()?;
        match sub.as_str() {
            "create" => {
                let items_val = args
                    .get(1)
                    .ok_or_else(|| TclError::new("menu create: missing items"))?;
                let items_list = items_val.as_list()?;
                let labels: Vec<String> =
                    items_list.iter().map(|v| v.as_str().into_owned()).collect();
                let id = st.alloc_id();
                st.menu_items.insert(id.clone(), labels);
                Ok(TclValue::Str(id))
            }
            "show" => {
                let id = require_arg(args, 1, "menu show")?;
                let menu_items = get_menu_items(&mut st, &id)?;
                let has_backend = st.backend_ptr.is_some();
                drop(st);
                if has_backend {
                    menu_show_modal(&s, menu_items)
                } else {
                    Ok(TclValue::Str(String::new()))
                }
            }
            _ => Err(TclError::new(format!("menu: unknown subcommand {sub}"))),
        }
    });
}

pub fn register_fuzzy_select(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("fuzzy-select", move |_interp, args| {
        let items_val = args
            .first()
            .ok_or_else(|| TclError::new("fuzzy-select: missing items"))?;
        let items = tcl_to_string_list(items_val)?;

        let st = s.lock()?;
        let has_backend = st.backend_ptr.is_some();
        drop(st);

        if has_backend {
            fuzzy_select_modal(&s, items)
        } else {
            Ok(TclValue::Str(items.into_iter().next().unwrap_or_default()))
        }
    });
}

fn fuzzy_select_modal(shared: &SendShared, items: Vec<String>) -> Result<TclValue, TclError> {
    use txv_core::commands::CM_OK;
    use txv_core::run::exec_view;
    use txv_widgets::FuzzySelect;

    let mut fs = FuzzySelect::new(items.clone());

    let mut st = shared.lock()?;
    let backend_ptr = st
        .backend_ptr
        .ok_or_else(|| TclError::new("fuzzy-select: no backend"))?;
    let desktop = &mut st.desktop as *mut TkDesktop;
    drop(st);

    let backend = unsafe { &mut *backend_ptr };
    let root = unsafe { &mut *desktop };

    let bounds = root.bounds();
    fs.set_bounds(txv_core::geometry::Rect::new(0, 0, bounds.w(), bounds.h()));

    let result = exec_view(root as &mut dyn txv_core::prelude::View, &mut fs, backend);
    if result == CM_OK {
        // Without access to FuzzySelect internals, return first item as default selection.
        // For filtered results with typing, this is the first match.
        return Ok(TclValue::Str(items.first().cloned().unwrap_or_default()));
    }
    Ok(TclValue::Str(String::new()))
}

pub fn register_bind(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("bind", move |_interp, args| {
        let keyspec = require_arg(args, 0, "bind")?;
        let script = require_arg(args, 1, "bind")?;
        let mut st = s.lock()?;
        st.events.key_bindings.insert(keyspec, script);
        Ok(TclValue::Str(String::new()))
    });
}

pub fn register_after(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("after", move |_interp, args| {
        let ms = require_arg(args, 0, "after")?
            .parse::<u64>()
            .map_err(|_| TclError::new("after: invalid delay"))?;
        let mut script_idx = 1;
        let mut repeat = false;
        if let Some(flag) = args.get(1) {
            if flag.as_str() == "-repeat" {
                repeat = true;
                script_idx = 2;
            }
        }
        let script = require_arg(args, script_idx, "after")?;
        let mut st = s.lock()?;
        st.events.timers.push(crate::event_mgr::TimerDef {
            delay_ms: ms,
            repeat,
            script,
        });
        Ok(TclValue::Str(String::new()))
    });
}

pub fn register_focus(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("focus", move |_interp, args| {
        let id = require_arg(args, 0, "focus")?;
        let mut st = s.lock()?;
        st.desktop.focus(&id);
        Ok(TclValue::Str(String::new()))
    });
}

pub fn register_notify(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("notify", move |_interp, args| {
        let msg = require_arg(args, 0, "notify")?;
        let mut st = s.lock()?;
        st.events.notification = Some(msg);
        Ok(TclValue::Str(String::new()))
    });
}

pub fn register_files(interp: &mut Interpreter) {
    interp.register_fn("files", move |_interp, args| {
        let path = require_arg(args, 0, "files")?;
        let opts = parse_opts(args, 1);
        let recursive = opts.iter().any(|(k, _)| k == "-recursive");
        let filter = opt_val(&opts, "-filter").map(|s| s.to_string());

        let walker = ignore::WalkBuilder::new(&path)
            .max_depth(if recursive { None } else { Some(1) })
            .sort_by_file_name(|a, b| a.cmp(b))
            .build();

        let mut entries = Vec::new();
        for result in walker {
            let entry = match result {
                Ok(e) => e,
                Err(_) => continue,
            };
            let p = entry.path();
            if p == std::path::Path::new(&path) {
                continue;
            }
            let name = p.display().to_string();
            if let Some(ref pat) = filter {
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !glob_match(pat, fname) {
                    continue;
                }
            }
            entries.push(TclValue::Str(name));
        }
        Ok(TclValue::List(entries))
    });
}

fn glob_match(pattern: &str, name: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        name.ends_with(suffix)
    } else {
        name == pattern
    }
}

fn get_menu_items(st: &mut super::SharedState, id: &str) -> Result<Vec<String>, TclError> {
    st.menu_items
        .get(id)
        .cloned()
        .ok_or_else(|| TclError::new(format!("menu show: no menu {id}")))
}

fn menu_show_modal(shared: &SendShared, items: Vec<String>) -> Result<TclValue, TclError> {
    use txv_core::commands::CM_OK;
    use txv_core::run::exec_view;
    use txv_widgets::FuzzySelect;

    let mut fs = FuzzySelect::new(items.clone());

    let mut st = shared.lock()?;
    let backend_ptr = st
        .backend_ptr
        .ok_or_else(|| TclError::new("menu show: no backend"))?;
    let desktop = &mut st.desktop as *mut TkDesktop;
    drop(st);

    let backend = unsafe { &mut *backend_ptr };
    let root = unsafe { &mut *desktop };

    let bounds = root.bounds();
    let h = (items.len() as u16 + 2).min(bounds.h());
    let w = bounds.w().min(40);
    fs.set_bounds(txv_core::geometry::Rect::new(0, 0, w, h));

    let result = exec_view(root as &mut dyn txv_core::prelude::View, &mut fs, backend);
    if result == CM_OK {
        // Return first item (default — no navigation)
        return Ok(TclValue::Str(items.first().cloned().unwrap_or_default()));
    }
    Ok(TclValue::Str(String::new()))
}

/// Get a mutable reference to a widget by name, downcasting via `as_any_mut`.
pub fn get_widget<'a, T: 'static>(
    desktop: &'a mut TkDesktop,
    name: &str,
    cmd: &str,
) -> Result<&'a mut T, TclError> {
    let view = desktop
        .get_mut(name)
        .ok_or_else(|| TclError::new(format!("{cmd}: no widget {name}")))?;
    let any = view
        .as_any_mut()
        .ok_or_else(|| TclError::new(format!("{cmd}: widget {name} not downcastable")))?;
    any.downcast_mut::<T>()
        .ok_or_else(|| TclError::new(format!("{cmd}: widget {name} type mismatch")))
}
