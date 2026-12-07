//! Calls to the system: commands and D-Bus. Kept apart so that `compat` and
//! `devices` stay pure functions, tested without PipeWire.

use crate::compat::{self, Probes, Report};
use crate::devices::{self, Device};
use crate::rules::{self, BluetoothChange, Renames};
use std::path::PathBuf;
use tokio::process::Command;
use zbus::zvariant::{OwnedObjectPath, Value};

const RULES_FILE: &str = "wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf";

/// Result of a scan, sent to the interface.
#[derive(Debug, Clone)]
pub struct Scan {
    pub report: Report,
    /// `Err` holds a message when `pw-dump` printed something unreadable.
    pub devices: Result<Vec<Device>, String>,
    /// Renames saved in the rules file; `Err` holds a message when it is unreadable.
    pub rules: Result<Renames, String>,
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
    Scan {
        report,
        devices,
        rules: read_rules(),
    }
}

/// `$XDG_CONFIG_HOME/…`, otherwise `~/.config/…`.
fn rules_path() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(config.join(RULES_FILE))
}

/// No file yet: no rename.
fn read_rules() -> Result<Renames, String> {
    let path = rules_path().ok_or("HOME n'est pas défini")?;
    match std::fs::read_to_string(&path) {
        Ok(content) => rules::parse(&content).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Renames::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Writes the rules file, changes the Bluetooth aliases, restarts WirePlumber, then
/// reconnects the Bluetooth devices so that they take their new name.
pub async fn apply(content: String, bluetooth: Vec<BluetoothChange>) -> Result<(), String> {
    write_rules(&content)?;
    let bluez = match bluetooth.is_empty() {
        true => None,
        false => Some(
            zbus::Connection::system()
                .await
                .map_err(|e| e.to_string())?,
        ),
    };
    if let Some(connection) = &bluez {
        for change in &bluetooth {
            let Some(alias) = &change.alias else { continue };
            let path = bluetooth_path(connection, &change.address).await?;
            let body = ("org.bluez.Device1", "Alias", Value::from(alias.as_str()));
            let properties = "org.freedesktop.DBus.Properties";
            device_call(connection, &path, properties, "Set", &body).await?;
        }
    }
    restart_wireplumber().await?;
    if let Some(connection) = &bluez {
        for change in &bluetooth {
            let path = bluetooth_path(connection, &change.address).await?;
            device_call(connection, &path, "org.bluez.Device1", "Disconnect", &()).await?;
            device_call(connection, &path, "org.bluez.Device1", "Connect", &()).await?;
        }
    }
    // Lets WirePlumber create the outputs and inputs again before the next scan.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    Ok(())
}

/// Writes a temporary file, then renames it: the rules file is never half written.
fn write_rules(content: &str) -> Result<(), String> {
    let path = rules_path().ok_or("HOME n'est pas défini")?;
    let error = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(error)?;
    }
    let temporary = path.with_extension("conf.tmp");
    std::fs::write(&temporary, content).map_err(error)?;
    std::fs::rename(&temporary, &path).map_err(error)
}

async fn restart_wireplumber() -> Result<(), String> {
    let status = Command::new("systemctl")
        .args(["--user", "restart", "wireplumber"])
        .status()
        .await
        .map_err(|e| format!("systemctl: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("systemctl --user restart wireplumber: {status}"))
    }
}

/// D-Bus path of the BlueZ device with this address (`/org/bluez/hci0/dev_…`).
async fn bluetooth_path(
    connection: &zbus::Connection,
    address: &str,
) -> Result<OwnedObjectPath, String> {
    let manager = zbus::fdo::ObjectManagerProxy::builder(connection)
        .destination("org.bluez")
        .and_then(|b| b.path("/"))
        .map_err(|e| e.to_string())?
        .build()
        .await
        .map_err(|e| e.to_string())?;
    let objects = manager
        .get_managed_objects()
        .await
        .map_err(|e| e.to_string())?;
    objects
        .into_iter()
        .find(|(_, interfaces)| {
            interfaces
                .iter()
                .find(|(name, _)| name.as_str() == "org.bluez.Device1")
                .and_then(|(_, props)| props.get("Address"))
                .and_then(|value| <&str>::try_from(value).ok())
                == Some(address)
        })
        .map(|(path, _)| path)
        .ok_or_else(|| format!("BlueZ : appareil {address} introuvable"))
}

async fn device_call<B>(
    connection: &zbus::Connection,
    path: &OwnedObjectPath,
    interface: &str,
    method: &str,
    body: &B,
) -> Result<(), String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    connection
        .call_method(Some("org.bluez"), path, Some(interface), method, body)
        .await
        .map(|_| ())
        .map_err(|e| format!("BlueZ {method} : {e}"))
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
