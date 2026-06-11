//! Editor widget bridge — creates EditorView instances from rusticle scripts.
//!
//! Usage from script:
//!   editor create ?-file path?    → returns widget id
//!   editor set $id -content text  → set buffer content
//!   editor get $id                → get buffer content
//!   editor cursor $id             → get "line col"
//!   editor modified $id           → get modified flag

use rusticle::error::TclError;
use rusticle::interpreter::Interpreter;
use rusticle::value::TclValue;

use txv_edit::view::EditorView;

use super::{opt_val, parse_opts, require_arg, SendShared};

pub fn register_editor(interp: &mut Interpreter, shared: &SendShared) {
    let s = shared.clone();
    interp.register_fn("editor", move |_interp, args| {
        let sub = require_arg(args, 0, "editor")?;
        let mut st = s.lock()?;
        match sub.as_str() {
            "create" => {
                let opts = parse_opts(args, 1);
                let id = st.alloc_id();
                let editor = if let Some(path) = opt_val(&opts, "-file") {
                    EditorView::open(std::path::Path::new(path))
                        .map_err(|e| TclError::new(format!("editor create: {e}")))?
                } else {
                    EditorView::new()
                };
                st.desktop.insert_widget(id.clone(), Box::new(editor));
                Ok(TclValue::Str(id))
            }
            "set" => {
                let id = require_arg(args, 1, "editor set")?;
                let opts = parse_opts(args, 2);
                let ev = super::get_widget::<EditorView>(&mut st.desktop, &id, "editor set")?;
                if let Some(content) = opt_val(&opts, "-content") {
                    ev.set_content(content, "");
                }
                Ok(TclValue::Str(String::new()))
            }
            "get" => {
                let id = require_arg(args, 1, "editor get")?;
                let ev = super::get_widget::<EditorView>(&mut st.desktop, &id, "editor get")?;
                Ok(TclValue::Str(ev.content()))
            }
            "cursor" => {
                let id = require_arg(args, 1, "editor cursor")?;
                let ev = super::get_widget::<EditorView>(&mut st.desktop, &id, "editor cursor")?;
                let line = ev.editor().cursor_line();
                let col = ev.editor().cursor_col();
                Ok(TclValue::Str(format!("{line} {col}")))
            }
            "modified" => {
                let id = require_arg(args, 1, "editor modified")?;
                let ev = super::get_widget::<EditorView>(&mut st.desktop, &id, "editor modified")?;
                Ok(TclValue::Bool(ev.is_dirty()))
            }
            _ => Err(TclError::new(format!("editor: unknown subcommand {sub}"))),
        }
    });
}
