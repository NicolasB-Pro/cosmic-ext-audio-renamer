//! Calls to the system: commands and D-Bus. Kept apart so that `compat` and
//! `devices` stay pure functions, tested without PipeWire.

use crate::compat::{self, Probes, Report};
use crate::devices::{self, Device};
use tokio::process::Command;

/// Result of a scan, sent to the interface.
#[derive(Debug, Clone)]
pub struct Scan {
    pub report: Report,
    /// `Err` holds a message when `pw-dump` printed something unreadable.
    pub devices: Result<Vec<Device>, String>,
}

pub async fn scan() -> Scan {
    let (dump, wireplumber, bluez) = tokio::join!(
        output("pw-dump", &[]),
        output("wireplumber", &["--version"]),
        bluez_on_dbus(),
    );
    let report = compat::evaluate(&Probes {
        pipewire_running: dump.is_some(),
        wireplumber_version_output: wireplumber,
        bluez_on_dbus: bluez,
    });
    let devices = match dump {
        Some(dump) => devices::parse(&dump).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    };
    Scan { report, devices }
}

/// Standard output of a command that succeeded, `None` otherwise (missing or failed).
async fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().await.ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

async fn bluez_on_dbus() -> bool {
    async {
        let connection = zbus::Connection::system().await.ok()?;
        let dbus = zbus::fdo::DBusProxy::new(&connection).await.ok()?;
        let name = zbus::names::BusName::try_from("org.bluez").ok()?;
        dbus.name_has_owner(name).await.ok()
    }
    .await
    .unwrap_or(false)
}
