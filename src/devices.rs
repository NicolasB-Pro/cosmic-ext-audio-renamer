// SPDX-License-Identifier: GPL-3.0-only

//! Audio devices read from the JSON printed by `pw-dump`.
//!
//! A device is a sound card (ALSA) or a Bluetooth device (BlueZ). Its endpoints are
//! the outputs and inputs it currently offers: what the sound settings list.

use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Bluetooth,
    Usb,
    Hdmi,
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Output,
    Input,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Technical name, stable across renames: `alsa_output.usb-…analog-stereo`.
    pub node_name: String,
    /// Name shown in the sound settings.
    pub description: String,
    pub direction: Direction,
    /// `device.form-factor` of the node, otherwise of its device.
    pub form_factor: Option<String>,
    /// ALSA profile of the node ("Stéréo analogique"), part of its original name.
    pub profile_description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Technical name: `alsa_card.usb-…`, `bluez_card.00_11_…`.
    pub name: String,
    pub description: String,
    pub kind: Kind,
    /// Empty when no output or input is active (profile "off", for instance).
    pub endpoints: Vec<Endpoint>,
}

/// One object of `pw-dump`. Only the fields used here are read.
#[derive(Deserialize)]
struct Object {
    id: u64,
    #[serde(rename = "type")]
    object_type: String,
    /// `null` for an object being removed.
    info: Option<Info>,
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    props: HashMap<String, Value>,
    #[serde(default)]
    params: Params,
}

#[derive(Deserialize, Default)]
struct Params {
    #[serde(default, rename = "EnumProfile")]
    profiles: Vec<Profile>,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    name: String,
}

/// Reads the audio devices and their endpoints, sorted by kind then by name.
pub fn parse(pw_dump: &str) -> Result<Vec<Device>, serde_json::Error> {
    let objects: Vec<Object> = serde_json::from_str(pw_dump)?;

    // (id, form factor, device)
    let mut devices: Vec<(u64, Option<&str>, Device)> = objects
        .iter()
        .filter(|o| o.object_type.ends_with(":Device"))
        .filter_map(|o| Some((o.id, o.info.as_ref()?)))
        .filter(|(_, info)| text(&info.props, "media.class") == Some("Audio/Device"))
        .filter_map(|(id, info)| {
            Some((
                id,
                text(&info.props, "device.form-factor"),
                Device {
                    name: text(&info.props, "device.name")?.to_owned(),
                    description: text(&info.props, "device.description")
                        .unwrap_or_default()
                        .to_owned(),
                    kind: kind(info),
                    endpoints: Vec::new(),
                },
            ))
        })
        .collect();

    for object in objects.iter().filter(|o| o.object_type.ends_with(":Node")) {
        let Some(info) = &object.info else { continue };
        let direction = match text(&info.props, "media.class") {
            Some("Audio/Sink") => Direction::Output,
            Some("Audio/Source") => Direction::Input,
            _ => continue,
        };
        let (Some(device_id), Some(node_name)) = (
            info.props.get("device.id").and_then(Value::as_u64),
            text(&info.props, "node.name"),
        ) else {
            continue;
        };
        if let Some((_, device_form_factor, device)) =
            devices.iter_mut().find(|(id, _, _)| *id == device_id)
        {
            device.endpoints.push(Endpoint {
                node_name: node_name.to_owned(),
                description: text(&info.props, "node.description")
                    .unwrap_or(node_name)
                    .to_owned(),
                direction,
                form_factor: text(&info.props, "device.form-factor")
                    .or(*device_form_factor)
                    .map(str::to_owned),
                profile_description: text(&info.props, "device.profile.description")
                    .map(str::to_owned),
            });
        }
    }

    let mut devices: Vec<Device> = devices.into_iter().map(|(_, _, device)| device).collect();
    devices.sort_by(|a, b| (a.kind, &a.description).cmp(&(b.kind, &b.description)));
    Ok(devices)
}

/// The name WirePlumber gives without any rule of the application: the card name
/// and the profile for ALSA, the name the device announces for Bluetooth
/// (`bluetooth_names`: address → BlueZ `Name`).
pub fn original_description(
    device: &Device,
    endpoint: &Endpoint,
    bluetooth_names: &HashMap<String, String>,
) -> Option<String> {
    match device.kind {
        Kind::Bluetooth => bluetooth_names
            .get(&bluetooth_address(&device.name)?)
            .cloned(),
        _ => Some(format!(
            "{} {}",
            device.description,
            endpoint.profile_description.as_ref()?
        )),
    }
}

/// "bluez_card.00_11_22_33_44_55" → "00:11:22:33:44:55"
pub fn bluetooth_address(device_name: &str) -> Option<String> {
    let address = device_name.strip_prefix("bluez_card.")?.replace('_', ":");
    (address.len() == 17).then_some(address)
}

fn text<'a>(props: &'a HashMap<String, Value>, key: &str) -> Option<&'a str> {
    props.get(key).and_then(Value::as_str)
}

/// Bluetooth through BlueZ, USB by its bus, HDMI when every profile of the card is
/// an HDMI one (also for DisplayPort: ALSA names them "hdmi" too), internal otherwise.
fn kind(info: &Info) -> Kind {
    if text(&info.props, "device.api") == Some("bluez5") {
        return Kind::Bluetooth;
    }
    if text(&info.props, "device.bus") == Some("usb") {
        return Kind::Usb;
    }
    let mut profiles = info
        .params
        .profiles
        .iter()
        .map(|p| p.name.as_str())
        .filter(|name| *name != "off" && *name != "pro-audio")
        .peekable();
    if profiles.peek().is_some() && profiles.all(|name| name.contains("hdmi")) {
        Kind::Hdmi
    } else {
        Kind::Internal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/pw-dump.json");

    fn device<'a>(devices: &'a [Device], name: &str) -> &'a Device {
        devices
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("device {name} not found"))
    }

    #[test]
    fn keeps_audio_devices_only_sorted_by_kind() {
        let devices = parse(FIXTURE).unwrap();
        let kinds: Vec<Kind> = devices.iter().map(|d| d.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Bluetooth,
                Kind::Usb,
                Kind::Usb,
                Kind::Hdmi,
                Kind::Hdmi,
                Kind::Internal
            ]
        );
        assert!(devices.iter().all(|d| !d.name.starts_with("v4l2_")));
    }

    #[test]
    fn classifies_bluetooth_usb_hdmi_and_internal() {
        let devices = parse(FIXTURE).unwrap();
        assert_eq!(
            device(&devices, "bluez_card.00_11_22_33_44_55").kind,
            Kind::Bluetooth
        );
        assert_eq!(
            device(
                &devices,
                "alsa_card.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00"
            )
            .kind,
            Kind::Usb
        );
        // HDMI card of the graphics card, with an active output.
        assert_eq!(
            device(&devices, "alsa_card.pci-0000_01_00.1").kind,
            Kind::Hdmi
        );
        // HDMI card of the processor, profile "off": still HDMI.
        assert_eq!(
            device(&devices, "alsa_card.pci-0000_10_00.1").kind,
            Kind::Hdmi
        );
        // Analog and digital (IEC958) outputs.
        assert_eq!(
            device(&devices, "alsa_card.pci-0000_10_00.6").kind,
            Kind::Internal
        );
    }

    #[test]
    fn attaches_outputs_and_inputs_to_their_device() {
        let devices = parse(FIXTURE).unwrap();
        let arctis = device(
            &devices,
            "alsa_card.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00",
        );
        assert_eq!(
            arctis.endpoints,
            [
                Endpoint {
                    node_name:
                        "alsa_output.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.analog-stereo"
                            .into(),
                    description: "Arctis Nova Pro Stéréo analogique".into(),
                    direction: Direction::Output,
                    form_factor: None,
                    profile_description: Some("Stéréo analogique".into()),
                },
                Endpoint {
                    node_name:
                        "alsa_input.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.mono-fallback"
                            .into(),
                    description: "Arctis Nova Pro Mono".into(),
                    direction: Direction::Input,
                    form_factor: None,
                    profile_description: Some("Mono".into()),
                },
            ]
        );
    }

    #[test]
    fn a_card_without_active_profile_has_no_endpoint() {
        let devices = parse(FIXTURE).unwrap();
        assert!(
            device(&devices, "alsa_card.pci-0000_10_00.1")
                .endpoints
                .is_empty()
        );
    }

    #[test]
    fn ignores_streams_removed_objects_and_nodes_without_device() {
        let json = r#"[
          {"id": 1, "type": "PipeWire:Interface:Device",
           "info": {"props": {"media.class": "Audio/Device", "device.name": "alsa_card.x",
                              "device.description": "Carte", "device.api": "alsa"}}},
          {"id": 2, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Stream/Output/Audio", "node.name": "firefox",
                              "device.id": 1}}},
          {"id": 3, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Audio/Sink", "node.name": "null-sink"}}},
          {"id": 4, "type": "PipeWire:Interface:Node", "info": null},
          {"id": 5, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Audio/Sink", "node.name": "alsa_output.x",
                              "device.id": 1}}}
        ]"#;
        let devices = parse(json).unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].kind, Kind::Internal);
        // Without node.description, the technical name is shown.
        assert_eq!(
            devices[0].endpoints,
            [Endpoint {
                node_name: "alsa_output.x".into(),
                description: "alsa_output.x".into(),
                direction: Direction::Output,
                form_factor: None,
                profile_description: None,
            }]
        );
    }

    #[test]
    fn form_factor_comes_from_the_node_then_from_its_device() {
        let devices = parse(FIXTURE).unwrap();
        let webcam = device(
            &devices,
            "alsa_card.usb-046d_C922_Pro_Stream_Webcam_0000SERIAL-02",
        );
        assert_eq!(webcam.endpoints[0].form_factor.as_deref(), Some("webcam"));

        let json = r#"[
          {"id": 1, "type": "PipeWire:Interface:Device",
           "info": {"props": {"media.class": "Audio/Device", "device.name": "bluez_card.x",
                              "device.api": "bluez5", "device.form-factor": "headset"}}},
          {"id": 2, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Audio/Sink", "node.name": "bluez_output.x.1",
                              "device.id": 1, "device.form-factor": "speaker"}}}
        ]"#;
        let devices = parse(json).unwrap();
        assert_eq!(
            devices[0].endpoints[0].form_factor.as_deref(),
            Some("speaker")
        );
    }

    #[test]
    fn original_alsa_name_is_the_card_name_and_the_profile() {
        // Nothing is renamed in the fixture: the original name is the current one.
        let devices = parse(FIXTURE).unwrap();
        let alsa: Vec<(&Device, &Endpoint)> = devices
            .iter()
            .filter(|d| d.kind != Kind::Bluetooth)
            .flat_map(|d| d.endpoints.iter().map(move |e| (d, e)))
            .collect();
        assert_eq!(alsa.len(), 6);
        for (device, endpoint) in alsa {
            assert_eq!(
                original_description(device, endpoint, &HashMap::new()).as_deref(),
                Some(endpoint.description.as_str())
            );
        }
    }

    #[test]
    fn original_name_of_a_renamed_alsa_output_and_without_profile() {
        let json = r#"[
          {"id": 1, "type": "PipeWire:Interface:Device",
           "info": {"props": {"media.class": "Audio/Device", "device.name": "alsa_card.x",
                              "device.description": "Arctis Nova Pro", "device.bus": "usb"}}},
          {"id": 2, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Audio/Sink", "node.name": "alsa_output.x",
                              "node.description": "Casque", "device.id": 1,
                              "device.profile.description": "Stéréo analogique"}}},
          {"id": 3, "type": "PipeWire:Interface:Node",
           "info": {"props": {"media.class": "Audio/Source", "node.name": "alsa_input.x",
                              "device.id": 1}}}
        ]"#;
        let devices = parse(json).unwrap();
        let (device, output, input) = (
            &devices[0],
            &devices[0].endpoints[0],
            &devices[0].endpoints[1],
        );
        assert_eq!(
            original_description(device, output, &HashMap::new()).as_deref(),
            Some("Arctis Nova Pro Stéréo analogique")
        );
        assert_eq!(original_description(device, input, &HashMap::new()), None);
    }

    #[test]
    fn original_bluetooth_name_is_the_announced_name() {
        let devices = parse(FIXTURE).unwrap();
        let speakers = device(&devices, "bluez_card.00_11_22_33_44_55");
        let names = HashMap::from([("00:11:22:33:44:55".to_owned(), "SW-208".to_owned())]);
        assert_eq!(
            original_description(speakers, &speakers.endpoints[0], &names).as_deref(),
            Some("SW-208")
        );
        // BlueZ absent or device unknown to it.
        assert_eq!(
            original_description(speakers, &speakers.endpoints[0], &HashMap::new()),
            None
        );
    }

    #[test]
    fn reads_bluetooth_address() {
        assert_eq!(
            bluetooth_address("bluez_card.00_11_22_33_44_55").as_deref(),
            Some("00:11:22:33:44:55")
        );
        assert_eq!(bluetooth_address("alsa_card.usb-x"), None);
    }

    #[test]
    fn rejects_invalid_json() {
        assert!(parse("pas du json").is_err());
    }
}
