//! Only notification text from the typed event formatter reaches the session bus.
use anyhow::{Result, ensure};

pub const HELP: &str =
    "Could not send a desktop notification. Check your notification service and permissions.";

fn accepted(id: Option<u32>) -> Result<()> {
    ensure!(id.is_some_and(|id| id != 0), HELP);
    Ok(())
}

#[cfg(target_os = "linux")]
fn arguments(title: &str, body: &str) -> gtk::glib::Variant {
    use gtk::glib::{Variant, variant::ToVariant};
    use std::collections::HashMap;
    // No actions, custom expiry or identifiers from the wallet.
    (
        "MyMFC",
        0u32,
        "mymfc",
        title,
        body,
        Vec::<String>::new(),
        HashMap::<String, Variant>::new(),
        -1i32,
    )
        .to_variant()
}

#[cfg(target_os = "linux")]
pub fn show(title: &str, body: &str) -> Result<()> {
    use gtk::gio;
    const SERVICE: &str = "org.freedesktop.Notifications";
    let bus = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)?;
    let args = arguments(title, body);
    let reply = bus.call_sync(
        Some(SERVICE),
        "/org/freedesktop/Notifications",
        SERVICE,
        "Notify",
        Some(&args),
        Some(gtk::glib::VariantTy::new("(u)")?),
        gio::DBusCallFlags::NONE,
        2000,
        None::<&gio::Cancellable>,
    )?;
    accepted(reply.get::<(u32,)>().map(|r| r.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn notification_signature_and_empty_actions_without_a_session_bus() {
        let args = arguments("MyMFC", "Fixture");
        assert_eq!(args.type_().as_str(), "(susssasa{sv}i)");
        assert_eq!(args.child_value(5).n_children(), 0);
        assert_eq!(args.child_value(6).n_children(), 0);
    }

    #[test]
    fn only_nonzero_notification_ids_confirm_acceptance() {
        assert!(accepted(None).is_err());
        assert!(accepted(Some(0)).is_err());
        assert!(accepted(Some(1)).is_ok());
    }
}
