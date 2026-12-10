// SPDX-License-Identifier: GPL-3.0-only

//! The rules file of the application: one WirePlumber file, written in whole at each
//! "Apply". It is written in strict JSON, which SPA-JSON accepts, so that it can be
//! read back with `serde_json`.

use crate::devices::{Device, Direction, Endpoint, Kind, bluetooth_address};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Type of an output or an input: what WirePlumber calls `device.form-factor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFactor {
    Speaker,
    Portable,
    Hifi,
    Headphone,
    Headset,
    HandsFree,
    Tv,
    Car,
    Microphone,
    Webcam,
    Internal,
}

impl FormFactor {
    /// In the order of the list shown to the user.
    pub const ALL: [FormFactor; 11] = [
        FormFactor::Speaker,
        FormFactor::Portable,
        FormFactor::Hifi,
        FormFactor::Headphone,
        FormFactor::Headset,
        FormFactor::HandsFree,
        FormFactor::Tv,
        FormFactor::Car,
        FormFactor::Microphone,
        FormFactor::Webcam,
        FormFactor::Internal,
    ];

    /// Value of `device.form-factor`.
    pub fn value(self) -> &'static str {
        match self {
            FormFactor::Speaker => "speaker",
            FormFactor::Portable => "portable",
            FormFactor::Hifi => "hifi",
            FormFactor::HandsFree => "hands-free",
            FormFactor::Car => "car",
            FormFactor::Headphone => "headphone",
            FormFactor::Headset => "headset",
            FormFactor::Tv => "tv",
            FormFactor::Microphone => "microphone",
            FormFactor::Webcam => "webcam",
            FormFactor::Internal => "internal",
        }
    }

    /// Value of `device.icon-name`.
    pub fn icon(self) -> &'static str {
        match self {
            FormFactor::Speaker | FormFactor::Portable | FormFactor::Hifi => "audio-speakers",
            FormFactor::HandsFree => "audio-headset",
            FormFactor::Car => "audio-card",
            FormFactor::Headphone => "audio-headphones",
            FormFactor::Headset => "audio-headset",
            FormFactor::Tv => "video-display",
            FormFactor::Microphone => "audio-input-microphone",
            FormFactor::Webcam => "camera-web",
            FormFactor::Internal => "audio-card",
        }
    }

    pub fn from_value(value: &str) -> Option<FormFactor> {
        FormFactor::ALL.into_iter().find(|f| f.value() == value)
    }
}

/// What the user changed on one output or input. `None`: the original is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rename {
    /// Trimmed, never empty.
    pub description: Option<String>,
    pub form_factor: Option<FormFactor>,
}

/// Key: the target of the rule (see [`target`]).
pub type Renames = BTreeMap<String, Rename>;

/// The value matched against `node.name`. For Bluetooth, the last part of the
/// name (`.1`) can change with the profile: a regular expression (`~`) keeps the
/// stable part only.
pub fn target(device: &Device, endpoint: &Endpoint) -> String {
    if device.kind == Kind::Bluetooth
        && let Some((stable, suffix)) = endpoint.node_name.rsplit_once('.')
        && !suffix.is_empty()
        && suffix.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("~{stable}.*");
    }
    endpoint.node_name.clone()
}

/// The targets of every output and input present.
pub fn targets(devices: &[Device]) -> BTreeSet<String> {
    devices
        .iter()
        .flat_map(|device| device.endpoints.iter().map(|e| target(device, e)))
        .collect()
}

/// Every expected output and input is back (after WirePlumber restarted).
/// New ones do not matter.
pub fn all_back(expected: &BTreeSet<String>, devices: &[Device]) -> bool {
    expected.is_subset(&targets(devices))
}

/// What to save for one output or input, from what the user typed.
///
/// An empty name keeps the original name. A name equal to the current one is not
/// saved, unless it was already renamed by the application (`was_renamed`).
pub fn rename(
    typed: &str,
    current: &str,
    was_renamed: bool,
    form_factor: Option<FormFactor>,
) -> Option<Rename> {
    let typed = typed.trim();
    let description =
        (!typed.is_empty() && (was_renamed || typed != current)).then(|| typed.to_owned());
    (description.is_some() || form_factor.is_some()).then_some(Rename {
        description,
        form_factor,
    })
}

/// The saved renames, updated with those of the outputs and inputs present. The
/// rules of absent devices (Bluetooth switched off, USB unplugged) are kept.
pub fn updated(
    saved: &Renames,
    present: impl IntoIterator<Item = (String, Option<Rename>)>,
) -> Renames {
    let mut renames = saved.clone();
    for (target, rename) in present {
        match rename {
            Some(rename) => renames.insert(target, rename),
            None => renames.remove(&target),
        };
    }
    renames
}

/// A Bluetooth device whose alias changes at "Apply".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasChange {
    pub address: String,
    /// Empty: BlueZ gives back the name the device announces.
    pub alias: String,
}

/// The present Bluetooth devices whose alias changes. The alias is the name of the
/// output, otherwise that of the input.
pub fn alias_changes(devices: &[Device], before: &Renames, after: &Renames) -> Vec<AliasChange> {
    devices
        .iter()
        .filter(|d| d.kind == Kind::Bluetooth)
        .filter_map(|device| {
            let alias_after = alias(device, after);
            (alias(device, before) != alias_after).then_some(AliasChange {
                address: bluetooth_address(&device.name)?,
                alias: alias_after.unwrap_or_default(),
            })
        })
        .collect()
}

/// The addresses of the Bluetooth devices present: they are connected again once
/// WirePlumber restarted, so that their sound comes back at once.
pub fn bluetooth_addresses(devices: &[Device]) -> Vec<String> {
    devices
        .iter()
        .filter(|d| d.kind == Kind::Bluetooth)
        .filter_map(|d| bluetooth_address(&d.name))
        .collect()
}

fn alias(device: &Device, renames: &Renames) -> Option<String> {
    [Direction::Output, Direction::Input]
        .into_iter()
        .flat_map(|direction| {
            device
                .endpoints
                .iter()
                .filter(move |e| e.direction == direction)
        })
        .find_map(|e| renames.get(&target(device, e))?.description.clone())
}

#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(
        rename = "monitor.alsa.rules",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    alsa: Vec<Rule>,
    #[serde(
        rename = "monitor.bluez.rules",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    bluez: Vec<Rule>,
}

#[derive(Serialize, Deserialize)]
struct Rule {
    matches: Vec<Match>,
    actions: Actions,
}

#[derive(Serialize, Deserialize)]
struct Match {
    #[serde(rename = "node.name")]
    node_name: String,
}

#[derive(Serialize, Deserialize)]
struct Actions {
    #[serde(rename = "update-props")]
    update_props: Props,
}

#[derive(Serialize, Deserialize)]
struct Props {
    #[serde(
        rename = "node.description",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    description: Option<String>,
    #[serde(
        rename = "device.form-factor",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    form_factor: Option<String>,
    #[serde(
        rename = "device.icon-name",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    icon_name: Option<String>,
}

/// Content of the rules file.
pub fn render(renames: &Renames) -> String {
    let mut file = File::default();
    for (target, rename) in renames {
        let rule = Rule {
            matches: vec![Match {
                node_name: target.clone(),
            }],
            actions: Actions {
                update_props: Props {
                    description: rename.description.clone(),
                    form_factor: rename.form_factor.map(|f| f.value().to_owned()),
                    icon_name: rename.form_factor.map(|f| f.icon().to_owned()),
                },
            },
        };
        if target.trim_start_matches('~').starts_with("bluez_") {
            file.bluez.push(rule);
        } else {
            file.alsa.push(rule);
        }
    }
    let mut content =
        serde_json::to_string_pretty(&file).expect("the rules are always serializable");
    content.push('\n');
    content
}

/// Reads back a rules file written by [`render`].
pub fn parse(content: &str) -> Result<Renames, serde_json::Error> {
    let file: File = serde_json::from_str(content)?;
    Ok(file
        .alsa
        .into_iter()
        .chain(file.bluez)
        .flat_map(|rule| {
            let props = rule.actions.update_props;
            let rename = Rename {
                description: props.description,
                form_factor: props
                    .form_factor
                    .as_deref()
                    .and_then(FormFactor::from_value),
            };
            rule.matches
                .into_iter()
                .map(move |m| (m.node_name, rename.clone()))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(node_name: &str, direction: Direction) -> Endpoint {
        Endpoint {
            node_name: node_name.into(),
            description: node_name.into(),
            direction,
            form_factor: None,
            profile_description: None,
        }
    }

    fn speakers() -> Device {
        Device {
            name: "bluez_card.00_11_22_33_44_55".into(),
            description: "Casque audio SW-208".into(),
            kind: Kind::Bluetooth,
            endpoints: vec![
                endpoint("bluez_output.00_11_22_33_44_55.1", Direction::Output),
                endpoint("bluez_input.00_11_22_33_44_55.0", Direction::Input),
            ],
        }
    }

    fn named(description: &str) -> Rename {
        Rename {
            description: Some(description.into()),
            form_factor: None,
        }
    }

    #[test]
    fn bluetooth_target_keeps_the_stable_part_of_the_name() {
        let device = speakers();
        assert_eq!(
            target(&device, &device.endpoints[0]),
            "~bluez_output.00_11_22_33_44_55.*"
        );
    }

    #[test]
    fn alsa_target_is_the_node_name() {
        let device = Device {
            name: "alsa_card.usb-x".into(),
            description: "X".into(),
            kind: Kind::Usb,
            endpoints: vec![endpoint(
                "alsa_output.usb-x.analog-stereo",
                Direction::Output,
            )],
        };
        assert_eq!(
            target(&device, &device.endpoints[0]),
            "alsa_output.usb-x.analog-stereo"
        );
    }

    #[test]
    fn waits_until_every_output_and_input_is_back() {
        let usb = Device {
            name: "alsa_card.usb-x".into(),
            description: "X".into(),
            kind: Kind::Usb,
            endpoints: vec![endpoint(
                "alsa_output.usb-x.analog-stereo",
                Direction::Output,
            )],
        };
        let before = [speakers(), usb.clone()];
        let expected = targets(&before);
        assert_eq!(expected.len(), 3);

        // The Bluetooth speakers are not back yet.
        assert!(!all_back(&expected, std::slice::from_ref(&usb)));

        // Back, with another profile suffix (".2"): same target.
        let mut speakers = speakers();
        speakers.endpoints[0].node_name = "bluez_output.00_11_22_33_44_55.2".into();
        assert!(all_back(&expected, &[speakers.clone(), usb.clone()]));

        // A device plugged in meanwhile does not block.
        let new = Device {
            name: "alsa_card.usb-y".into(),
            description: "Y".into(),
            kind: Kind::Usb,
            endpoints: vec![endpoint(
                "alsa_output.usb-y.analog-stereo",
                Direction::Output,
            )],
        };
        assert!(all_back(&expected, &[speakers, usb, new]));
    }

    #[test]
    fn rename_trims_and_ignores_empty_or_unchanged_names() {
        assert_eq!(
            rename("  Enceintes ", "Casque audio", false, None),
            Some(named("Enceintes"))
        );
        assert_eq!(rename("   ", "Casque audio", false, None), None);
        assert_eq!(rename("Casque audio", "Casque audio", false, None), None);
        // Already renamed by the application: the rule is kept.
        assert_eq!(
            rename("Enceintes", "Enceintes", true, None),
            Some(named("Enceintes"))
        );
        // The type alone is saved.
        assert_eq!(
            rename("", "Casque audio", false, Some(FormFactor::Speaker)),
            Some(Rename {
                description: None,
                form_factor: Some(FormFactor::Speaker)
            })
        );
    }

    #[test]
    fn updated_keeps_the_rules_of_absent_devices() {
        let saved = Renames::from([
            ("absent".into(), named("Absent")),
            ("present".into(), named("Ancien")),
            ("reset".into(), named("Rétabli")),
        ]);
        let renames = updated(
            &saved,
            [
                ("present".into(), Some(named("Nouveau"))),
                ("reset".into(), None),
            ],
        );
        assert_eq!(
            renames,
            Renames::from([
                ("absent".into(), named("Absent")),
                ("present".into(), named("Nouveau")),
            ])
        );
    }

    #[test]
    fn render_then_parse_gives_back_the_renames() {
        let renames = Renames::from([
            (
                "alsa_output.usb-x.analog-stereo".into(),
                Rename {
                    description: Some(r#"Enceintes "salon" \ bureau"#.into()),
                    form_factor: Some(FormFactor::Speaker),
                },
            ),
            (
                "~bluez_output.00_11_22_33_44_55.*".into(),
                named("Enceintes"),
            ),
            (
                "alsa_input.usb-y.mono".into(),
                Rename {
                    description: None,
                    form_factor: Some(FormFactor::Microphone),
                },
            ),
        ]);
        assert_eq!(parse(&render(&renames)).unwrap(), renames);
    }

    #[test]
    fn render_sorts_rules_by_monitor_and_sets_the_icon() {
        let renames = Renames::from([
            (
                "alsa_output.x".into(),
                Rename {
                    description: None,
                    form_factor: Some(FormFactor::Headphone),
                },
            ),
            (
                "~bluez_output.00_11_22_33_44_55.*".into(),
                named("Enceintes"),
            ),
        ]);
        let json: serde_json::Value = serde_json::from_str(&render(&renames)).unwrap();
        let alsa = &json["monitor.alsa.rules"][0];
        assert_eq!(alsa["matches"][0]["node.name"], "alsa_output.x");
        assert_eq!(
            alsa["actions"]["update-props"]["device.icon-name"],
            "audio-headphones"
        );
        assert!(alsa["actions"]["update-props"]["node.description"].is_null());
        assert_eq!(
            json["monitor.bluez.rules"][0]["matches"][0]["node.name"],
            "~bluez_output.00_11_22_33_44_55.*"
        );
    }

    #[test]
    fn no_rename_gives_an_empty_file_that_reads_back() {
        assert_eq!(render(&Renames::new()), "{}\n");
        assert!(parse("{}").unwrap().is_empty());
    }

    #[test]
    fn every_form_factor_reads_back_from_its_value() {
        for form_factor in FormFactor::ALL {
            assert_eq!(
                FormFactor::from_value(form_factor.value()),
                Some(form_factor)
            );
        }
        assert_eq!(
            FormFactor::from_value("hands-free"),
            Some(FormFactor::HandsFree)
        );
        assert_eq!(FormFactor::from_value("inconnu"), None);
    }

    #[test]
    fn rejects_a_file_that_is_not_json() {
        assert!(parse("monitor.alsa.rules = [ ]").is_err());
    }

    #[test]
    fn bluetooth_alias_is_the_output_name_then_the_input_name() {
        let devices = [speakers()];
        let output = "~bluez_output.00_11_22_33_44_55.*".to_owned();
        let input = "~bluez_input.00_11_22_33_44_55.*".to_owned();
        let after = Renames::from([
            (input.clone(), named("Micro")),
            (output.clone(), named("Enceintes")),
        ]);
        assert_eq!(
            alias_changes(&devices, &Renames::new(), &after),
            [AliasChange {
                address: "00:11:22:33:44:55".into(),
                alias: "Enceintes".into()
            }]
        );
        let input_only = Renames::from([(input, named("Micro"))]);
        assert_eq!(
            alias_changes(&devices, &Renames::new(), &input_only)[0].alias,
            "Micro"
        );
        assert_eq!(
            alias_changes(&devices, &after, &input_only)[0].alias,
            "Micro"
        );
        // Reset: BlueZ gives back the name the device announces.
        assert_eq!(
            alias_changes(&devices, &input_only, &Renames::new())[0].alias,
            ""
        );
    }

    fn other_bluetooth_and_usb() -> [Device; 3] {
        let other = Device {
            name: "bluez_card.66_77_88_99_AA_BB".into(),
            description: "Casque".into(),
            kind: Kind::Bluetooth,
            endpoints: vec![endpoint(
                "bluez_output.66_77_88_99_AA_BB.1",
                Direction::Output,
            )],
        };
        let usb = Device {
            name: "alsa_card.usb-x".into(),
            description: "X".into(),
            kind: Kind::Usb,
            endpoints: vec![endpoint(
                "alsa_output.usb-x.analog-stereo",
                Direction::Output,
            )],
        };
        [speakers(), other, usb]
    }

    #[test]
    fn only_bluetooth_devices_whose_name_changes_get_a_new_alias() {
        let devices = other_bluetooth_and_usb();
        let before = Renames::from([(
            "~bluez_output.66_77_88_99_AA_BB.*".to_owned(),
            named("Casque"),
        )]);

        // A USB output only: no alias changes.
        let usb_only = updated(
            &before,
            [(
                "alsa_output.usb-x.analog-stereo".to_owned(),
                Some(named("Bureau")),
            )],
        );
        assert!(alias_changes(&devices, &before, &usb_only).is_empty());

        // One of the two Bluetooth devices: only this one.
        let speakers_only = updated(
            &before,
            [(
                "~bluez_output.00_11_22_33_44_55.*".to_owned(),
                Some(named("Enceintes")),
            )],
        );
        let changes = alias_changes(&devices, &before, &speakers_only);
        let addresses: Vec<&str> = changes.iter().map(|c| c.address.as_str()).collect();
        assert_eq!(addresses, ["00:11:22:33:44:55"]);
    }

    #[test]
    fn a_type_change_does_not_change_the_alias() {
        let devices = [speakers()];
        let output = "~bluez_output.00_11_22_33_44_55.*".to_owned();
        let before = Renames::from([(output.clone(), named("Enceintes"))]);
        let after = Renames::from([(
            output,
            Rename {
                description: Some("Enceintes".into()),
                form_factor: Some(FormFactor::Speaker),
            },
        )]);
        assert!(alias_changes(&devices, &before, &after).is_empty());
    }

    #[test]
    fn every_bluetooth_device_present_is_connected_again() {
        assert_eq!(
            bluetooth_addresses(&other_bluetooth_and_usb()),
            ["00:11:22:33:44:55", "66:77:88:99:AA:BB"]
        );
    }
}
