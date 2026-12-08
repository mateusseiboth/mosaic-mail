//! Aviso de email novo pelo org.freedesktop.Notifications, com o
//! `desktop-entry` do app: o shell agrupa por ele e mostra o contador no
//! bloco do Email.

use std::collections::HashMap;

use zbus::{Connection, Variant};

pub const DESKTOP_ENTRY: &str = "org.mosaic.Mail";

/// Mostra a notificação numa thread, sem segurar a tela.
pub fn send_notification(summary: String, body: String) {
    std::thread::spawn(move || {
        if let Err(e) = zbus::block_on(notify(&summary, &body)) {
            eprintln!("mosaic-mail: notificação: {e}");
        }
    });
}

async fn notify(summary: &str, body: &str) -> zbus::Result<()> {
    let conn = Connection::session().await?;
    let hints: HashMap<&str, Variant> =
        HashMap::from([("desktop-entry", Variant::from(DESKTOP_ENTRY)), ("category", Variant::from("email.arrived"))]);
    let actions: Vec<&str> = vec!["default", "abrir"];
    conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &("Email", 0u32, "mail-unread", summary, body, actions, hints, -1i32),
    )
    .await?;
    Ok(())
}
