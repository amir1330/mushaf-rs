//! Тёмный/светлый режим из xdg-desktop-portal (org.freedesktop.appearance
//! color-scheme) — так же, как это делают GTK/Qt-приложения. Портал главнее
//! файлов: файлы DMS могут содержать разные режимы, портал — истину.

use std::sync::{Arc, Mutex};

use gpui_kit::{App, Global};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.Settings";

/// 0 = нет предпочтения, 1 = тёмная, 2 = светлая.
fn scheme_to_dark(v: u32) -> Option<bool> {
    match v {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// Последнее значение портала: Some(true) = тёмная.
pub struct PortalScheme(pub Arc<Mutex<Option<bool>>>);

impl Global for PortalScheme {}

impl PortalScheme {
    /// Режим от портала, если он известен.
    pub fn mode(cx: &App) -> Option<bool> {
        cx.try_global::<PortalScheme>()
            .and_then(|p| *p.0.lock().unwrap())
    }
}

/// Прочитать color-scheme одним запросом (ReadOne).
fn query(proxy: &zbus::blocking::Proxy) -> Option<u32> {
    let reply = proxy
        .call_method("ReadOne", &("org.freedesktop.appearance", "color-scheme"))
        .ok()?;
    let body = reply.body();
    let v: zbus::zvariant::OwnedValue = body.deserialize().ok()?;
    u32::try_from(v).ok()
}

fn proxy() -> Option<zbus::blocking::Proxy<'static>> {
    let conn = zbus::blocking::Connection::session().ok()?;
    zbus::blocking::Proxy::new(&conn, PORTAL, PATH, IFACE).ok()
}

/// Прочитать режим сейчас (короткий локальный вызов) и подписаться на
/// изменения в фоне; события идут в `tx` (общий канал с watcher'ом DMS).
pub fn spawn(cx: &mut App, tx: async_channel::Sender<()>) {
    let initial = proxy().and_then(|p| query(&p)).and_then(scheme_to_dark);
    let slot: Arc<Mutex<Option<bool>>> = Arc::new(Mutex::new(initial));
    cx.set_global(PortalScheme(slot.clone()));

    std::thread::Builder::new()
        .name("theme-portal".into())
        .spawn(move || {
            let Some(proxy) = proxy() else { return };
            let Ok(signals) = proxy.receive_signal("SettingChanged") else {
                return;
            };
            for msg in signals {
                let Ok((ns, key, _v)) = msg
                    .body()
                    .deserialize::<(String, String, zbus::zvariant::OwnedValue)>()
                else {
                    continue;
                };
                if ns != "org.freedesktop.appearance" || key != "color-scheme" {
                    continue;
                }
                if let Some(dark) = query(&proxy).and_then(scheme_to_dark) {
                    *slot.lock().unwrap() = Some(dark);
                    let _ = tx.try_send(());
                }
            }
        })
        .ok();
}
