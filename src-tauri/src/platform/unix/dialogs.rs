//! GTK objects stay on the UI thread. Workers receive only the decision or local path.
use gtk::{DialogFlags, FileChooserAction, ResponseType, prelude::*};
use std::{path::PathBuf, sync::mpsc};
use tauri::WebviewWindow;

pub struct DialogOwner(WebviewWindow);

pub fn dialog_owner(window: &WebviewWindow) -> Result<DialogOwner, String> {
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err("Focus MyMFC and try again.".into());
    }
    Ok(DialogOwner(window.clone()))
}

// Only called from spawn_blocking. A lost parent or dispatcher never implies approval.
fn prompt<T: Send + 'static>(
    owner: DialogOwner,
    show: impl FnOnce(&gtk::ApplicationWindow) -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    let window = owner.0;
    window
        .clone()
        .run_on_main_thread(move || {
            if let Ok(parent) = window.gtk_window()
                && parent.is_active()
                && parent.is_visible()
            {
                let _ = tx.send(show(&parent));
            }
        })
        .map_err(|_| "Dialog unavailable.")?;
    rx.recv()
        .map_err(|_| "Return to MyMFC and try again.".into())
}

fn payment_dialog(parent: &gtk::ApplicationWindow, text: &str) -> gtk::MessageDialog {
    let d = gtk::MessageDialog::new(
        Some(parent),
        DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
        gtk::MessageType::Warning,
        gtk::ButtonsType::None,
        text,
    );
    d.set_title("MyMFC · Confirm Mainnet payment");
    d.add_button("Cancel", ResponseType::Cancel);
    d.add_button("Send MFC", ResponseType::Accept);
    d.set_default_response(ResponseType::Cancel);
    d
}

pub fn confirm_payment(owner: DialogOwner, text: &str) -> bool {
    let text = text.to_owned();
    prompt(owner, move |parent| {
        let d = payment_dialog(parent, &text);
        let approved = d.run() == ResponseType::Accept;
        d.close();
        approved
    })
    .unwrap_or(false)
}
pub fn confirm_update(owner: DialogOwner, text: &str) -> bool {
    let text = text.to_owned();
    prompt(owner, move |parent| {
        let d = gtk::MessageDialog::new(
            Some(parent),
            DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
            gtk::MessageType::Question,
            gtk::ButtonsType::None,
            &text,
        );
        d.set_title("MyMFC · Install verified update");
        d.add_button("Cancel", ResponseType::Cancel);
        d.add_button("Install and restart", ResponseType::Accept);
        d.set_default_response(ResponseType::Cancel);
        let approved = d.run() == ResponseType::Accept;
        d.close();
        approved
    })
    .unwrap_or(false)
}
pub fn choose_backup_path(owner: DialogOwner, save: bool) -> Result<Option<PathBuf>, String> {
    let selected = prompt(owner, move |parent| {
        let (title, action, button) = if save {
            (
                "Save encrypted wallet backup",
                FileChooserAction::Save,
                "Save",
            )
        } else {
            (
                "Open encrypted wallet backup",
                FileChooserAction::Open,
                "Open",
            )
        };
        let d = gtk::FileChooserDialog::with_buttons(
            Some(title),
            Some(parent),
            action,
            &[
                ("Cancel", ResponseType::Cancel),
                (button, ResponseType::Accept),
            ],
        );
        d.set_modal(true);
        d.set_local_only(true);
        d.set_select_multiple(false);
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("MyMFC encrypted wallet (*.mymfc)"));
        filter.add_pattern("*.mymfc");
        d.add_filter(filter);
        if save {
            d.set_current_name("wallet.mymfc");
        }
        let path = if d.run() == ResponseType::Accept {
            d.filename()
        } else {
            None
        };
        // Let GTK finish dispatching the chooser response before destroying its window.
        gtk::glib::idle_add_local_once(move || d.close());
        path
    })?;
    if let Some(p) = &selected
        && (!p.is_absolute() || p.extension() != Some(std::ffi::OsStr::new("mymfc")))
    {
        return Err("Choose a local .mymfc file.".into());
    }
    Ok(selected)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a private GTK display"]
    fn native_cancel() {
        gtk::init().unwrap();
        let app = gtk::Application::new(Some("com.fraille.walletfixture"), Default::default());
        app.register(None::<&gtk::gio::Cancellable>).unwrap();
        let parent = gtk::ApplicationWindow::new(&app);
        let d = payment_dialog(&parent, "Offline test only");
        let cancel = d.widget_for_response(ResponseType::Cancel).unwrap();
        assert_eq!(d.default_widget(), Some(cancel));
        let copy = d.clone();
        gtk::glib::idle_add_local_once(move || {
            copy.activate_default();
        });
        assert_eq!(d.run(), ResponseType::Cancel);
        d.close();
        let approve = payment_dialog(&parent, "Offline fixture only");
        let copy = approve.clone();
        gtk::glib::idle_add_local_once(move || {
            copy.widget_for_response(ResponseType::Accept)
                .unwrap()
                .activate();
        });
        assert_eq!(approve.run(), ResponseType::Accept);
        approve.close();
    }
}
