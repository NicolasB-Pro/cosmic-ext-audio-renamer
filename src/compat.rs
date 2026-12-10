// SPDX-License-Identifier: GPL-3.0-only

//! Checks that the system has what the application needs: PipeWire running,
//! WirePlumber 0.5 or later (configuration files in SPA-JSON, not Lua scripts),
//! and BlueZ for the Bluetooth devices.

use std::fmt;

/// What was observed on the system (see `system::probe`).
#[derive(Debug, Clone, Default)]
pub struct Probes {
    /// `pw-dump` answered.
    pub pipewire_running: bool,
    /// Output of `wireplumber --version`, `None` if the command is missing.
    pub wireplumber_version_output: Option<String>,
    /// The `org.bluez` name has an owner on the system D-Bus.
    pub bluez_on_dbus: bool,
    /// `spa-json-dump` answered (it reads the rules files written by hand).
    pub spa_json_dump: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

pub const MIN_WIREPLUMBER: Version = Version(0, 5, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Missing,
    TooOld(Version),
    /// The version could not be read from the command output.
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub pipewire: Status,
    pub wireplumber: Status,
    /// Not blocking: without BlueZ, only the Bluetooth devices are missing.
    pub bluez: Status,
    /// Not blocking: without it, only the import of existing files is missing.
    pub spa_json_dump: Status,
}

impl Report {
    /// PipeWire and WirePlumber are required; BlueZ is not.
    pub fn is_compatible(&self) -> bool {
        self.pipewire == Status::Ok && self.wireplumber == Status::Ok
    }
}

pub fn evaluate(probes: &Probes) -> Report {
    let present = |ok: bool| if ok { Status::Ok } else { Status::Missing };
    let wireplumber = match &probes.wireplumber_version_output {
        None => Status::Missing,
        Some(output) => match wireplumber_version(output) {
            None => Status::Unreadable,
            Some(version) if version < MIN_WIREPLUMBER => Status::TooOld(version),
            Some(_) => Status::Ok,
        },
    };
    Report {
        pipewire: present(probes.pipewire_running),
        wireplumber,
        bluez: present(probes.bluez_on_dbus),
        spa_json_dump: present(probes.spa_json_dump),
    }
}

/// Reads the version of the library actually loaded ("Linked with libwireplumber
/// 0.5.12"), which may differ from the one the binary was compiled with.
fn wireplumber_version(output: &str) -> Option<Version> {
    let line = output
        .lines()
        .find(|line| line.starts_with("Linked with libwireplumber"))?;
    let mut numbers = line.split_whitespace().last()?.split('.');
    let mut next = || numbers.next()?.parse().ok();
    Some(Version(next()?, next()?, next()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wireplumber(version: &str) -> Probes {
        Probes {
            pipewire_running: true,
            wireplumber_version_output: Some(format!(
                "wireplumber\nCompiled with libwireplumber 0.5.12\nLinked with libwireplumber {version}\n"
            )),
            bluez_on_dbus: true,
            spa_json_dump: true,
        }
    }

    #[test]
    fn everything_present_is_compatible() {
        let report = evaluate(&wireplumber("0.5.12"));
        assert_eq!(
            report,
            Report {
                pipewire: Status::Ok,
                wireplumber: Status::Ok,
                bluez: Status::Ok,
                spa_json_dump: Status::Ok,
            }
        );
        assert!(report.is_compatible());
    }

    #[test]
    fn reads_the_linked_version_not_the_compiled_one() {
        let report = evaluate(&wireplumber("0.4.17"));
        assert_eq!(report.wireplumber, Status::TooOld(Version(0, 4, 17)));
        assert!(!report.is_compatible());
    }

    #[test]
    fn wireplumber_0_5_0_is_enough() {
        assert_eq!(evaluate(&wireplumber("0.5.0")).wireplumber, Status::Ok);
    }

    #[test]
    fn missing_wireplumber_is_not_compatible() {
        let probes = Probes {
            wireplumber_version_output: None,
            ..wireplumber("0.5.12")
        };
        let report = evaluate(&probes);
        assert_eq!(report.wireplumber, Status::Missing);
        assert!(!report.is_compatible());
    }

    #[test]
    fn unreadable_version_is_not_compatible() {
        let probes = Probes {
            wireplumber_version_output: Some(
                "wireplumber\nLinked with libwireplumber 0.x\n".into(),
            ),
            ..wireplumber("0.5.12")
        };
        let report = evaluate(&probes);
        assert_eq!(report.wireplumber, Status::Unreadable);
        assert!(!report.is_compatible());
    }

    #[test]
    fn pipewire_not_running_is_not_compatible() {
        let probes = Probes {
            pipewire_running: false,
            ..wireplumber("0.5.12")
        };
        let report = evaluate(&probes);
        assert_eq!(report.pipewire, Status::Missing);
        assert!(!report.is_compatible());
    }

    #[test]
    fn missing_spa_json_dump_is_still_compatible() {
        let probes = Probes {
            spa_json_dump: false,
            ..wireplumber("0.5.12")
        };
        let report = evaluate(&probes);
        assert_eq!(report.spa_json_dump, Status::Missing);
        assert!(report.is_compatible());
    }

    #[test]
    fn missing_bluez_is_still_compatible() {
        let probes = Probes {
            bluez_on_dbus: false,
            ..wireplumber("0.5.12")
        };
        let report = evaluate(&probes);
        assert_eq!(report.bluez, Status::Missing);
        assert!(report.is_compatible());
    }
}
