// SPDX-License-Identifier: GPL-3.0-only

//! Calls to the system: commands and D-Bus. Kept apart so that `compat` and
//! `devices` stay pure functions, tested without PipeWire.

use crate::compat::{self, Probes, Report};
use crate::devices::{self, Device};
use crate::fl;
use crate::import::{self, ExistingFile};
use crate::rules::{self, AliasChange, Renames};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::PathBuf;
use tokio::process::Command;
use zbus::zvariant::{OwnedObjectPath, Value};

const RULES_FILE: &str = "wireplumber/wireplumber.conf.d/90-cosmic-ext-audio-renamer.conf";

/// What "Apply" does, prepared by the interface.
#[derive(Debug, Clone, PartialEq)]
pub struct Changes {
    /// Every rename to write: the rules file is written in whole.
    pub renames: Renames,
    pub aliases: Vec<AliasChange>,
    /// Bluetooth devices to connect again once WirePlumber restarted.
    pub reconnect: Vec<String>,
    /// Targets of the outputs and inputs to wait for after the restart.
    pub expected: BTreeSet<String>,
    /// Files written by hand to disable (`.conf.bak`).
    pub disable: Vec<String>,
    /// The rules file as read by the scan: nothing is written if it changed.
    pub rules_at_scan: Option<String>,
}

/// Result of a scan, sent to the interface.
#[derive(Debug, Clone)]
pub struct Scan {
    pub report: Report,
    /// `Err` holds a message when `pw-dump` printed something unreadable.
    pub devices: Result<Vec<Device>, String>,
    /// Renames saved in the rules file; `Err` holds a message when it is unreadable.
    pub rules: Result<Renames, String>,
    /// The rules file as read by the scan (`None`: no file yet). "Apply" writes only
    /// if it is still the same.
    pub rules_file: Option<String>,
    /// Address → name the Bluetooth device announces (BlueZ `Name`). Empty without BlueZ.
    pub bluetooth_names: HashMap<String, String>,
    /// The other `.conf` files of `wireplumber.conf.d/`, sorted by name.
    pub existing: Vec<ExistingFile>,
}

pub async fn scan() -> Scan {
    let (dump, wireplumber, (bluez, bluetooth_names), spa_json_dump) = tokio::join!(
        output("pw-dump", &[]),
        output("wireplumber", &["--version"]),
        bluez(),
        output("spa-json-dump", &["--help"]),
    );
    let report = compat::evaluate(&Probes {
        pipewire_running: dump.is_some(),
        wireplumber_version_output: wireplumber,
        bluez_on_dbus: bluez,
        spa_json_dump: spa_json_dump.is_some(),
    });
    let existing = existing_files(spa_json_dump.is_some()).await;
    let devices = match dump {
        Some(dump) => devices::parse(&dump).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    };
    let (rules_file, rules) = match current_rules() {
        Ok(None) => (None, Ok(Renames::new())),
        Ok(Some(content)) => {
            let shown = rules_path().unwrap_or_default();
            let rules = rules::parse(&content).map_err(|e| format!("{}: {e}", shown.display()));
            (Some(content), rules)
        }
        Err(error) => (None, Err(error)),
    };
    Scan {
        report,
        devices,
        rules,
        rules_file,
        bluetooth_names,
        existing,
    }
}

/// Reads the other `.conf` files of the application's folder with `spa-json-dump`;
/// without it, they are listed as unreadable, with the reason.
async fn existing_files(spa_json_dump: bool) -> Vec<ExistingFile> {
    let Ok(dir) = rules_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".conf") && Some(name.as_str()) != own_file_name())
        .collect();
    names.sort();
    let mut files = Vec::with_capacity(names.len());
    for name in names {
        let path = dir.join(&name);
        if !spa_json_dump {
            let json = Err(fl!("spa-json-dump-missing"));
            files.push(ExistingFile { name, json });
            continue;
        }
        let json = match output("spa-json-dump", &[&path.to_string_lossy()]).await {
            Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string()),
            None => Err(fl!(
                "spa-json-dump-failed",
                file = path.display().to_string()
            )),
        };
        files.push(ExistingFile { name, json });
    }
    files
}

fn own_file_name() -> Option<&'static str> {
    RULES_FILE.rsplit('/').next()
}

/// `$XDG_CONFIG_HOME/…`, otherwise `~/.config/…`.
fn rules_path() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(config.join(RULES_FILE))
}

fn rules_dir() -> Result<PathBuf, String> {
    rules_path()
        .and_then(|p| p.parent().map(PathBuf::from))
        .ok_or_else(|| fl!("no-home"))
}

/// The rules file as it is now; `None` when there is none yet.
fn current_rules() -> Result<Option<String>, String> {
    let path = rules_path().ok_or_else(|| fl!("no-home"))?;
    match std::fs::read_to_string(&path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Writes the rules file, disables the files written by hand, changes the Bluetooth
/// aliases, restarts WirePlumber, connects the Bluetooth devices again so that their
/// sound comes back at once, then waits for the outputs and inputs to come back.
///
/// Nothing is written if the rules file changed since the scan, or if a file to
/// disable cannot be: everything is checked first.
pub async fn apply(changes: Changes) -> Result<(), String> {
    let Changes {
        renames,
        aliases,
        reconnect,
        expected,
        disable,
        rules_at_scan,
    } = changes;
    let disabled = check_disable(&disable)?;
    if current_rules()? != rules_at_scan {
        return Err(fl!("rules-changed"));
    }
    write_rules(&rules::render(&renames))?;
    for (from, to) in disabled {
        std::fs::rename(&from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
    }

    // From here on the rules are written: each Bluetooth step is tried, its errors
    // are gathered, and WirePlumber is restarted whatever happens.
    let mut errors = Vec::new();
    let bluez = if aliases.is_empty() && reconnect.is_empty() {
        None
    } else {
        zbus::Connection::system()
            .await
            .map_err(|e| errors.push(fl!("bluez-error", error = e.to_string())))
            .ok()
    };
    // The BlueZ devices are listed once: their D-Bus paths do not change when
    // WirePlumber restarts.
    let paths: HashMap<String, OwnedObjectPath> = match &bluez {
        Some(connection) => match bluez_devices(connection).await {
            Ok(devices) => devices.into_iter().map(|d| (d.address, d.path)).collect(),
            Err(error) => {
                errors.push(error);
                HashMap::new()
            }
        },
        None => HashMap::new(),
    };
    let path = |address: &str| {
        paths
            .get(address)
            .ok_or_else(|| fl!("bluetooth-not-found", address = address))
    };
    if let Some(connection) = &bluez {
        for change in &aliases {
            let result = match path(&change.address) {
                Ok(path) => set_alias(connection, path, &change.alias).await,
                Err(error) => Err(error),
            };
            errors.extend(result.err());
        }
    }
    restart_wireplumber().await?;
    if let Some(connection) = &bluez {
        for address in &reconnect {
            let result = match path(address) {
                Ok(path) => connect(connection, path).await,
                Err(error) => Err(error),
            };
            errors.extend(result.err());
        }
    }
    wait_for(&expected).await;
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" ; "))
    }
}

async fn set_alias(
    connection: &zbus::Connection,
    path: &OwnedObjectPath,
    alias: &str,
) -> Result<(), String> {
    let body = ("org.bluez.Device1", "Alias", Value::from(alias));
    device_call(
        connection,
        path,
        "org.freedesktop.DBus.Properties",
        "Set",
        &body,
    )
    .await
}

/// Connects a Bluetooth device without disconnecting it first. WirePlumber needs
/// about a second after its restart to offer its audio profiles to BlueZ: until
/// then BlueZ refuses ("Protocol not available"), so it is tried again every second,
/// ten times at most. "Already connected" is a success.
async fn connect(connection: &zbus::Connection, path: &OwnedObjectPath) -> Result<(), String> {
    let mut last_error = String::new();
    for _ in 0..10 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        match device_call(connection, path, "org.bluez.Device1", "Connect", &()).await {
            Ok(()) => return Ok(()),
            Err(error) if error.contains("AlreadyConnected") => return Ok(()),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

/// A Bluetooth device can take about twenty seconds to come back after WirePlumber
/// restarted. Gives up after 30 s: the scan then shows what is there.
async fn wait_for(expected: &BTreeSet<String>) {
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        if let Some(dump) = output("pw-dump", &[]).await
            && let Ok(devices) = devices::parse(&dump)
            && rules::all_back(expected, &devices)
        {
            return;
        }
    }
}

/// Writes a temporary file, forces it onto the disk, then renames it: the rules file
/// is never half written, even after a power cut.
fn write_rules(content: &str) -> Result<(), String> {
    let path = rules_path().ok_or_else(|| fl!("no-home"))?;
    let error = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(error)?;
    }
    let temporary = path.with_extension("conf.tmp");
    let mut file = std::fs::File::create(&temporary).map_err(error)?;
    file.write_all(content.as_bytes()).map_err(error)?;
    file.sync_all().map_err(error)?;
    std::fs::rename(&temporary, &path).map_err(error)
}

/// The renames `X.conf` → `X.conf.bak` to do in the application's folder (WirePlumber
/// only reads the `.conf` files), once every file is checked.
fn check_disable(names: &[String]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if let Some(name) = import::refused(names, own_file_name().unwrap_or_default()) {
        return Err(fl!("disable-refused", name = name));
    }
    let dir = rules_dir()?;
    names
        .iter()
        .map(|name| {
            let from = dir.join(name);
            let to = dir.join(format!("{name}.bak"));
            if !from.is_file() {
                return Err(fl!("disable-missing", file = from.display().to_string()));
            }
            if to.exists() {
                return Err(fl!("disable-exists", file = to.display().to_string()));
            }
            Ok((from, to))
        })
        .collect()
}

async fn restart_wireplumber() -> Result<(), String> {
    let status = Command::new("systemctl")
        .args(["--user", "restart", "wireplumber"])
        .status()
        .await
        .map_err(|e| fl!("restart-failed", error = e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(fl!("restart-failed", error = status.to_string()))
    }
}

/// A device known to BlueZ (`org.bluez.Device1`).
struct BluezDevice {
    path: OwnedObjectPath,
    address: String,
    name: Option<String>,
}

async fn bluez_devices(connection: &zbus::Connection) -> Result<Vec<BluezDevice>, String> {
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
    Ok(objects
        .into_iter()
        .filter_map(|(path, interfaces)| {
            let (_, props) = interfaces
                .iter()
                .find(|(name, _)| name.as_str() == "org.bluez.Device1")?;
            let text = |key: &str| {
                props
                    .get(key)
                    .and_then(|value| <&str>::try_from(value).ok())
                    .map(str::to_owned)
            };
            Some(BluezDevice {
                address: text("Address")?,
                name: text("Name"),
                path,
            })
        })
        .collect())
}

/// Whether BlueZ is on the system D-Bus, and the announced name of its devices
/// (address → `Name`), with one connection. The devices are only asked for when
/// BlueZ runs, so that the call does not start it.
async fn bluez() -> (bool, HashMap<String, String>) {
    let Ok(connection) = zbus::Connection::system().await else {
        return (false, HashMap::new());
    };
    let running = async {
        let dbus = zbus::fdo::DBusProxy::new(&connection).await.ok()?;
        let name = zbus::names::BusName::try_from("org.bluez").ok()?;
        dbus.name_has_owner(name).await.ok()
    }
    .await
    .unwrap_or(false);
    if !running {
        return (false, HashMap::new());
    }
    let names = bluez_devices(&connection)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|device| Some((device.address, device.name?)))
        .collect();
    (true, names)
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
        .map_err(|e| fl!("bluez-call-failed", method = method, error = e.to_string()))
}

/// Opens an address in the browser of the desktop (`xdg-open`).
pub async fn open_url(url: String) {
    let _ = Command::new("xdg-open").arg(url).status().await;
}

/// Standard output of a command that succeeded, `None` otherwise (missing or failed).
async fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().await.ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
