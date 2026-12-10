// SPDX-License-Identifier: GPL-3.0-only

//! Rules files written by hand in `wireplumber.conf.d/`: what the application can
//! take over (import), what it ignores, and whether the file can then be disabled.
//!
//! The files are read by `spa-json-dump` (PipeWire), which turns SPA-JSON into JSON.

use crate::devices::{Device, Endpoint, Kind};
use crate::rules::{self, FormFactor, Rename, Renames};
use serde_json::{Map, Value};

/// A `.conf` file of `wireplumber.conf.d/` that is not the application's own.
#[derive(Debug, Clone)]
pub struct ExistingFile {
    pub name: String,
    /// The file as JSON; `Err` holds a message when it could not be read.
    pub json: Result<Value, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileReport {
    pub name: String,
    pub error: Option<String>,
    pub rules: Vec<RuleReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleReport {
    /// The conditions of the rule, as written: `device.name = alsa_card.x`.
    pub matches: String,
    pub status: RuleStatus,
    /// Properties set by the rule that the application does not take over
    /// (`device.nick`, `device.description` of a card…).
    pub lost: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuleStatus {
    /// Target → rename, for the outputs and inputs not yet renamed by the application.
    Imported(Vec<(String, Rename)>),
    /// Every output and input it targets is already renamed by the application.
    AlreadyRenamed,
    /// No device present matches it.
    Orphan,
    /// It sets nothing the application handles (only a `nick`, for instance).
    NothingToImport,
    Unsupported(Unsupported),
}

/// Why a part of a file cannot be imported. The file must then be changed by hand.
#[derive(Debug, Clone, PartialEq)]
pub enum Unsupported {
    /// A section other than `monitor.alsa.rules` and `monitor.bluez.rules`.
    Section(String),
    /// A rule that is not `matches` + `actions.update-props`.
    Shape,
    /// A condition on another property, or a negation (`!`).
    Condition(String),
    Property(String),
    FormFactor(String),
    /// A regular expression that cannot be read.
    Regex(String),
}

impl FileReport {
    /// The file can be disabled when nothing in it would be lost unnoticed:
    /// every rule is imported, already renamed, orphan or without effect.
    pub fn can_disable(&self) -> bool {
        self.error.is_none()
            && self
                .rules
                .iter()
                .all(|r| !matches!(r.status, RuleStatus::Unsupported(_)))
    }

    /// The renames to import, in the order of the file (a later rule wins).
    pub fn imports(&self) -> impl Iterator<Item = &(String, Rename)> {
        self.rules.iter().flat_map(|rule| match &rule.status {
            RuleStatus::Imported(imports) => imports.as_slice(),
            _ => &[],
        })
    }
}

/// The first name that must not be disabled: not a plain `.conf` file name of the
/// folder (no `/`, not hidden), or the application's own file.
pub fn refused<'a>(names: &'a [String], own_file: &str) -> Option<&'a str> {
    names.iter().map(String::as_str).find(|name| {
        name.contains('/') || name.starts_with('.') || !name.ends_with(".conf") || *name == own_file
    })
}

const SECTIONS: [&str; 2] = ["monitor.alsa.rules", "monitor.bluez.rules"];
const NICKS: [&str; 2] = ["device.nick", "node.nick"];

pub fn analyse(files: &[ExistingFile], devices: &[Device], saved: &Renames) -> Vec<FileReport> {
    files
        .iter()
        .map(|file| match &file.json {
            Err(error) => FileReport {
                name: file.name.clone(),
                error: Some(error.clone()),
                rules: Vec::new(),
            },
            Ok(json) => FileReport {
                name: file.name.clone(),
                error: None,
                rules: file_rules(json, devices, saved),
            },
        })
        .collect()
}

fn file_rules(json: &Value, devices: &[Device], saved: &Renames) -> Vec<RuleReport> {
    let Some(sections) = json.as_object() else {
        return vec![unsupported(String::new(), Unsupported::Shape)];
    };
    let mut reports = Vec::new();
    for (section, rules) in sections {
        if !SECTIONS.contains(&section.as_str()) {
            reports.push(unsupported(
                String::new(),
                Unsupported::Section(section.clone()),
            ));
            continue;
        }
        match rules.as_array() {
            Some(rules) => reports.extend(rules.iter().map(|r| rule(r, devices, saved))),
            None => reports.push(unsupported(String::new(), Unsupported::Shape)),
        }
    }
    reports
}

fn unsupported(matches: String, why: Unsupported) -> RuleReport {
    RuleReport {
        matches,
        status: RuleStatus::Unsupported(why),
        lost: Vec::new(),
    }
}

/// One condition: `node.name` or `device.name`, exact or a regular expression (`~`).
struct Condition {
    on_node: bool,
    pattern: Pattern,
}

enum Pattern {
    Exact(String),
    /// Like WirePlumber: found anywhere in the name, not anchored.
    Regex(regex_lite::Regex),
}

impl Pattern {
    fn matches(&self, name: &str) -> bool {
        match self {
            Pattern::Exact(exact) => exact == name,
            Pattern::Regex(regex) => regex.is_match(name),
        }
    }
}

fn rule(rule: &Value, devices: &[Device], saved: &Renames) -> RuleReport {
    let (Some(matches), Some(props)) = (
        rule.get("matches").and_then(Value::as_array),
        rule.pointer("/actions/update-props")
            .and_then(Value::as_object),
    ) else {
        return unsupported(String::new(), Unsupported::Shape);
    };
    let only_update_props = rule
        .get("actions")
        .and_then(Value::as_object)
        .is_some_and(|actions| actions.len() == 1);
    let shown = show_matches(matches);
    if !only_update_props || rule.as_object().is_none_or(|r| r.len() != 2) {
        return unsupported(shown, Unsupported::Shape);
    }

    // Each object of `matches` is a set of conditions that must all hold.
    let mut alternatives: Vec<Vec<Condition>> = Vec::new();
    for object in matches {
        let Some(object) = object.as_object() else {
            return unsupported(shown, Unsupported::Shape);
        };
        match conditions(object) {
            Ok(conditions) => alternatives.push(conditions),
            Err(why) => return unsupported(shown, why),
        }
    }

    let read = match read_props(props) {
        Ok(read) => read,
        Err(why) => return unsupported(shown, why),
    };

    // The outputs and inputs targeted: by their own name, or through their device.
    let mut targeted: Vec<(&Device, &Endpoint, bool)> = Vec::new();
    for device in devices {
        for endpoint in &device.endpoints {
            let by = alternatives.iter().find_map(|conditions| {
                conditions
                    .iter()
                    .all(|c| {
                        c.pattern.matches(if c.on_node {
                            &endpoint.node_name
                        } else {
                            &device.name
                        })
                    })
                    .then(|| conditions.iter().all(|c| !c.on_node))
            });
            if let Some(by_device) = by {
                targeted.push((device, endpoint, by_device));
            }
        }
    }

    let mut lost = read.lost.clone();
    let card_renamed = targeted
        .iter()
        .any(|(device, _, by_device)| *by_device && device.kind != Kind::Bluetooth);
    if card_renamed && read.device_description.is_some() {
        lost.push("device.description".into());
    }

    let status = if targeted.is_empty() {
        RuleStatus::Orphan
    } else {
        let imports: Vec<(String, Rename)> = targeted
            .iter()
            .filter_map(|(device, endpoint, by_device)| {
                let description = if *by_device {
                    read.device_description
                        .is_some()
                        .then(|| endpoint.description.clone())
                } else {
                    read.node_description.clone()
                };
                let rename = Rename {
                    description,
                    form_factor: read.form_factor,
                };
                (rename != Rename::default()).then(|| (rules::target(device, endpoint), rename))
            })
            .collect();
        if imports.is_empty() {
            RuleStatus::NothingToImport
        } else {
            let new: Vec<(String, Rename)> = imports
                .into_iter()
                .filter(|(target, _)| !saved.contains_key(target))
                .collect();
            if new.is_empty() {
                RuleStatus::AlreadyRenamed
            } else {
                RuleStatus::Imported(new)
            }
        }
    };

    RuleReport {
        matches: shown,
        status,
        lost,
    }
}

fn conditions(object: &Map<String, Value>) -> Result<Vec<Condition>, Unsupported> {
    object
        .iter()
        .map(|(key, value)| {
            let on_node = match key.as_str() {
                "node.name" => true,
                "device.name" => false,
                _ => return Err(Unsupported::Condition(key.clone())),
            };
            let Some(value) = value.as_str().filter(|v| !v.starts_with('!')) else {
                return Err(Unsupported::Condition(format!("{key} = {value}")));
            };
            let pattern = match value.strip_prefix('~') {
                Some(regex) => Pattern::Regex(
                    regex_lite::Regex::new(regex).map_err(|_| Unsupported::Regex(value.into()))?,
                ),
                None => Pattern::Exact(value.into()),
            };
            Ok(Condition { on_node, pattern })
        })
        .collect()
}

#[derive(Clone)]
struct Props {
    node_description: Option<String>,
    device_description: Option<String>,
    form_factor: Option<FormFactor>,
    lost: Vec<String>,
}

fn read_props(props: &Map<String, Value>) -> Result<Props, Unsupported> {
    let text = |key: &str| -> Result<Option<String>, Unsupported> {
        match props.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.trim().to_owned()).filter(|s| !s.is_empty())),
            Some(_) => Err(Unsupported::Property(key.into())),
        }
    };
    let form_factor = match text("device.form-factor")? {
        None => None,
        Some(value) => Some(FormFactor::from_value(&value).ok_or(Unsupported::FormFactor(value))?),
    };
    let mut lost = Vec::new();
    for key in props.keys() {
        match key.as_str() {
            "node.description" | "device.description" | "device.form-factor" => {}
            // The icon follows the type.
            "device.icon-name" if form_factor.is_some() => {}
            "device.icon-name" => lost.push(key.clone()),
            key if NICKS.contains(&key) => lost.push(key.into()),
            _ => return Err(Unsupported::Property(key.clone())),
        }
    }
    Ok(Props {
        node_description: text("node.description")?,
        device_description: text("device.description")?,
        form_factor,
        lost,
    })
}

/// `device.name = alsa_card.x`, alternatives joined by " | ".
fn show_matches(matches: &[Value]) -> String {
    matches
        .iter()
        .map(|object| match object.as_object() {
            Some(object) => object
                .iter()
                .map(|(key, value)| match value.as_str() {
                    Some(value) => format!("{key} = {value}"),
                    None => format!("{key} = {value}"),
                })
                .collect::<Vec<_>>()
                .join(", "),
            None => object.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices;

    const PW_DUMP: &str = include_str!("../tests/fixtures/pw-dump.json");
    const SPEAKERS: &str = include_str!("../tests/fixtures/51-enceintes-sw208.json");
    const CARDS: &str = include_str!("../tests/fixtures/52-SWG-rename-devices.json");
    const ARCTIS_OUT: &str =
        "alsa_output.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.analog-stereo";
    const ARCTIS_IN: &str = "alsa_input.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.mono-fallback";
    const BT_OUT: &str = "~bluez_output.00_11_22_33_44_55.*";

    fn file(name: &str, json: &str) -> ExistingFile {
        ExistingFile {
            name: name.into(),
            json: Ok(serde_json::from_str(json).unwrap()),
        }
    }

    fn report(json: &str, saved: &Renames) -> FileReport {
        let devices = devices::parse(PW_DUMP).unwrap();
        analyse(&[file("x.conf", json)], &devices, saved).remove(0)
    }

    fn rename(description: Option<&str>, form_factor: Option<FormFactor>) -> Rename {
        Rename {
            description: description.map(str::to_owned),
            form_factor,
        }
    }

    #[test]
    fn imports_the_bluetooth_rules_of_a_hand_written_file() {
        let report = report(SPEAKERS, &Renames::new());
        let speaker = Some(FormFactor::Speaker);
        // The card rule: the current name of its output; the card name is the
        // Bluetooth alias, handled by the application, so it is not lost.
        assert_eq!(
            report.rules[0].status,
            RuleStatus::Imported(vec![(BT_OUT.into(), rename(Some("Enceintes"), speaker))])
        );
        assert!(report.rules[0].lost.is_empty());
        // The output rule, already in the application's target form.
        assert_eq!(
            report.rules[1].status,
            RuleStatus::Imported(vec![(BT_OUT.into(), rename(Some("Enceintes"), speaker))])
        );
        assert!(report.can_disable());
    }

    #[test]
    fn a_card_rule_keeps_the_current_names_of_its_outputs_and_inputs() {
        let report = report(CARDS, &Renames::new());
        let statuses: Vec<&RuleStatus> = report.rules.iter().map(|r| &r.status).collect();
        // Old card, absent.
        assert_eq!(statuses[0], &RuleStatus::Orphan);
        assert_eq!(
            statuses[1],
            &RuleStatus::Imported(vec![
                (
                    ARCTIS_OUT.into(),
                    rename(Some("Arctis Nova Pro Stéréo analogique"), None)
                ),
                (ARCTIS_IN.into(), rename(Some("Arctis Nova Pro Mono"), None)),
            ])
        );
        assert_eq!(
            report.rules[1].lost,
            ["device.nick".to_owned(), "device.description".to_owned()]
        );
        assert!(matches!(statuses[2], RuleStatus::Imported(i) if i.len() == 1));
        assert!(matches!(statuses[3], RuleStatus::Imported(i) if i.len() == 1));
        assert_eq!(
            report.rules[1].matches,
            "device.name = alsa_card.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00"
        );
        assert!(report.can_disable());
        assert_eq!(report.imports().count(), 4);
    }

    #[test]
    fn rules_already_renamed_by_the_application_are_not_imported() {
        let saved = Renames::from([(ARCTIS_OUT.to_owned(), rename(Some("Casque"), None))]);
        let report = report(CARDS, &saved);
        assert_eq!(
            report.rules[1].status,
            RuleStatus::Imported(vec![(
                ARCTIS_IN.into(),
                rename(Some("Arctis Nova Pro Mono"), None)
            )])
        );

        let saved = Renames::from([(BT_OUT.to_owned(), rename(Some("Salon"), None))]);
        let report = self::report(SPEAKERS, &saved);
        assert_eq!(report.rules[1].status, RuleStatus::AlreadyRenamed);
        assert!(report.can_disable());
    }

    #[test]
    fn a_rule_that_only_sets_a_nick_imports_nothing() {
        let json = r#"{"monitor.alsa.rules": [{
            "matches": [{"node.name": "alsa_output.pci-0000_01_00.1.hdmi-stereo"}],
            "actions": {"update-props": {"node.nick": "Écran"}}}]}"#;
        let report = report(json, &Renames::new());
        assert_eq!(report.rules[0].status, RuleStatus::NothingToImport);
        assert_eq!(report.rules[0].lost, ["node.nick".to_owned()]);
        assert!(report.can_disable());
    }

    #[test]
    fn an_icon_without_a_type_is_lost() {
        let json = r#"{"monitor.alsa.rules": [{
            "matches": [{"node.name": "alsa_output.pci-0000_01_00.1.hdmi-stereo"}],
            "actions": {"update-props": {"node.description": "Écran",
                                         "device.icon-name": "video-display"}}}]}"#;
        let report = report(json, &Renames::new());
        assert_eq!(report.rules[0].lost, ["device.icon-name".to_owned()]);
        assert!(matches!(report.rules[0].status, RuleStatus::Imported(_)));
    }

    #[test]
    fn conditions_must_all_hold_and_alternatives_add_up() {
        // Both conditions hold for the Arctis output only.
        let json = r#"{"monitor.alsa.rules": [{
            "matches": [{"device.name": "~Arctis", "node.name": "~analog-stereo$"},
                        {"node.name": "alsa_output.pci-0000_01_00.1.hdmi-stereo"}],
            "actions": {"update-props": {"node.description": "Sortie"}}}]}"#;
        let report = report(json, &Renames::new());
        let RuleStatus::Imported(imports) = &report.rules[0].status else {
            panic!("not imported: {:?}", report.rules[0].status);
        };
        let targets: Vec<&str> = imports.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(
            targets,
            [ARCTIS_OUT, "alsa_output.pci-0000_01_00.1.hdmi-stereo"]
        );
    }

    #[test]
    fn what_cannot_be_imported_keeps_the_file() {
        let cases = [
            (
                r#"{"wireplumber.settings": {"bluetooth.autoswitch-to-headset-profile": false}}"#,
                Unsupported::Section("wireplumber.settings".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"media.class": "Audio/Sink"}],
                    "actions": {"update-props": {"node.description": "X"}}}]}"#,
                Unsupported::Condition("media.class".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "!~bluez"}],
                    "actions": {"update-props": {"node.description": "X"}}}]}"#,
                Unsupported::Condition("node.name = \"!~bluez\"".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "~("}],
                    "actions": {"update-props": {"node.description": "X"}}}]}"#,
                Unsupported::Regex("~(".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "x"}],
                    "actions": {"update-props": {"audio.rate": 48000}}}]}"#,
                Unsupported::Property("audio.rate".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "x"}],
                    "actions": {"update-props": {"device.form-factor": "handset"}}}]}"#,
                Unsupported::FormFactor("handset".into()),
            ),
            (
                r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "x"}],
                    "actions": {"update-props": {"node.description": "X"},
                                "create-filter": {}}}]}"#,
                Unsupported::Shape,
            ),
            (r#"{"monitor.alsa.rules": {}}"#, Unsupported::Shape),
            (r#"[1]"#, Unsupported::Shape),
        ];
        for (json, why) in cases {
            let report = report(json, &Renames::new());
            assert_eq!(
                report.rules[0].status,
                RuleStatus::Unsupported(why),
                "{json}"
            );
            assert!(!report.can_disable(), "{json}");
        }
    }

    #[test]
    fn only_plain_conf_files_of_the_folder_can_be_disabled() {
        let own = "90-cosmic-ext-audio-renamer.conf";
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(refused(&names(&["51-a.conf", "52-b.conf"]), own), None);
        for bad in [
            own,
            "../etc.conf",
            "sub/x.conf",
            ".conf",
            ".hidden.conf",
            "x.conf.bak",
            "x",
        ] {
            assert_eq!(
                refused(&names(&["51-a.conf", bad]), own),
                Some(bad),
                "{bad}"
            );
        }
    }

    #[test]
    fn an_unreadable_file_cannot_be_disabled() {
        let devices = devices::parse(PW_DUMP).unwrap();
        let files = [ExistingFile {
            name: "x.conf".into(),
            json: Err("spa-json-dump".into()),
        }];
        let report = analyse(&files, &devices, &Renames::new()).remove(0);
        assert_eq!(report.error.as_deref(), Some("spa-json-dump"));
        assert!(!report.can_disable());
    }
}
