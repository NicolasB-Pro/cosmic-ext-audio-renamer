// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the window: the application is driven through `update` and `view`,
//! without a window.

use super::devices_page::empty_page;
use super::*;
use crate::import::ExistingFile;
use crate::rules::Rename;
use cosmic::Application;
use std::collections::HashMap;

const FIXTURE: &str = include_str!("../../tests/fixtures/pw-dump.json");
const ARCTIS: &str = "alsa_output.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.analog-stereo";
const SPEAKERS: &str = "~bluez_output.00_11_22_33_44_55.*";

fn compatible() -> Report {
    Report {
        pipewire: Status::Ok,
        wireplumber: Status::Ok,
        bluez: Status::Ok,
        spa_json_dump: Status::Ok,
    }
}

fn scan_with(rules: Result<Renames, String>) -> Scan {
    Scan {
        report: compatible(),
        devices: Ok(devices::parse(FIXTURE).unwrap()),
        rules,
        bluetooth_names: HashMap::from([("00:11:22:33:44:55".to_owned(), "SW-208".to_owned())]),
        existing: Vec::new(),
        rules_file: None,
    }
}

fn app_with(rules: Result<Renames, String>) -> App {
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let _ = app.update(Message::Scanned(scan_with(rules)));
    app
}

fn named(description: &str) -> Rename {
    Rename {
        description: Some(description.into()),
        form_factor: None,
    }
}

fn type_name(app: &mut App, target: &str, name: &str) {
    let _ = app.update(Message::NameChanged(target.into(), name.into()));
}

#[test]
fn each_output_and_input_starts_with_its_current_name_and_saved_type() {
    let saved = Renames::from([(
        ARCTIS.to_owned(),
        Rename {
            description: None,
            form_factor: Some(FormFactor::Headphone),
        },
    )]);
    let app = app_with(Ok(saved));
    let State::Done(_, edits) = &app.state else {
        panic!("scan not done");
    };
    assert_eq!(edits[ARCTIS].name, "Arctis Nova Pro Stéréo analogique");
    assert_eq!(edits[ARCTIS].form_factor, Some(FormFactor::Headphone));
    assert_eq!(edits[SPEAKERS].form_factor, None);
    let _ = app.view();
}

#[test]
fn nothing_to_apply_until_a_name_changes() {
    let mut app = app_with(Ok(Renames::new()));
    assert!(app.pending().is_none());

    type_name(&mut app, ARCTIS, "  Casque ");
    let (renames, bluetooth) = app.pending().unwrap();
    assert_eq!(
        renames,
        Renames::from([(ARCTIS.to_owned(), named("Casque"))])
    );
    assert!(bluetooth.is_empty());

    // Back to the current name: nothing to apply any more.
    type_name(&mut app, ARCTIS, "Arctis Nova Pro Stéréo analogique");
    assert!(app.pending().is_none());
}

#[test]
fn renaming_a_bluetooth_output_changes_its_alias() {
    let mut app = app_with(Ok(Renames::new()));
    type_name(&mut app, SPEAKERS, "Salon");
    let (_, bluetooth) = app.pending().unwrap();
    assert_eq!(
        bluetooth,
        [AliasChange {
            address: "00:11:22:33:44:55".into(),
            alias: "Salon".into(),
        }]
    );
}

#[test]
fn choosing_a_type_saves_it_without_a_name() {
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::FormFactorChanged(
        ARCTIS.into(),
        Some(FormFactor::Headset),
    ));
    let (renames, _) = app.pending().unwrap();
    assert_eq!(
        renames[ARCTIS],
        Rename {
            description: None,
            form_factor: Some(FormFactor::Headset),
        }
    );
    let _ = app.view();
}

#[test]
fn reset_removes_the_saved_rename_and_keeps_the_others() {
    let saved = Renames::from([
        (ARCTIS.to_owned(), named("Casque")),
        ("alsa_output.absent".to_owned(), named("Absent")),
    ]);
    let mut app = app_with(Ok(saved));
    let _ = app.update(Message::Reset(ARCTIS.into()));
    let (renames, _) = app.pending().unwrap();
    assert_eq!(
        renames,
        Renames::from([("alsa_output.absent".to_owned(), named("Absent"))])
    );
}

#[test]
fn an_unreadable_rules_file_disables_apply() {
    let mut app = app_with(Err("illisible".into()));
    type_name(&mut app, ARCTIS, "Casque");
    assert!(app.pending().is_none());
    let _ = app.view();
}

#[test]
fn apply_asks_for_confirmation_then_scans_again() {
    let mut app = app_with(Ok(Renames::new()));
    type_name(&mut app, ARCTIS, "Casque");
    assert_eq!(app.header_end().len(), 3);

    let _ = app.update(Message::Apply);
    assert!(app.dialog().is_some());
    let _ = app.update(Message::CancelApply);
    assert!(app.dialog().is_none());
    assert!(matches!(app.state, State::Done(..)));

    let _ = app.update(Message::Apply);
    let _ = app.update(Message::ConfirmApply);
    assert!(app.dialog().is_none());
    assert!(matches!(app.state, State::Applying));
    let _ = app.view();

    let _ = app.update(Message::Applied(Err("systemctl".into())));
    assert_eq!(app.apply_error.as_deref(), Some("systemctl"));
    assert!(matches!(app.state, State::Scanning));
    let _ = app.view();

    // The error stays shown in the list until the next "Apply".
    let _ = app.update(Message::Scanned(scan_with(Ok(Renames::new()))));
    let _ = app.view();
    assert!(app.apply_error.is_some());
}

#[test]
fn confirm_without_change_does_nothing() {
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::ConfirmApply);
    assert!(matches!(app.state, State::Done(..)));
}

#[test]
fn edits_are_ignored_while_scanning() {
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::Refresh);
    assert!(matches!(app.state, State::Scanning));
    type_name(&mut app, ARCTIS, "Casque");
    assert!(app.pending().is_none());
    let _ = app.view();
}

#[test]
fn shows_what_is_missing_or_unreadable() {
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let incompatible = Scan {
        report: Report {
            pipewire: Status::Missing,
            wireplumber: Status::TooOld(compat::Version(0, 4, 17)),
            bluez: Status::Unreadable,
            spa_json_dump: Status::Missing,
        },
        devices: Ok(Vec::new()),
        rules: Ok(Renames::new()),
        bluetooth_names: HashMap::new(),
        existing: Vec::new(),
        rules_file: None,
    };
    let _ = app.update(Message::Scanned(incompatible));
    let _ = app.view();
    assert!(app.pending().is_none());

    let unreadable = Scan {
        report: compatible(),
        devices: Err("pw-dump".into()),
        rules: Ok(Renames::new()),
        bluetooth_names: HashMap::new(),
        existing: Vec::new(),
        rules_file: None,
    };
    let _ = app.update(Message::Scanned(unreadable));
    let _ = app.view();

    let without_bluez = Scan {
        report: Report {
            bluez: Status::Missing,
            ..compatible()
        },
        devices: Ok(Vec::new()),
        rules: Ok(Renames::new()),
        bluetooth_names: HashMap::new(),
        existing: Vec::new(),
        rules_file: None,
    };
    let _ = app.update(Message::Scanned(without_bluez));
    let _ = app.view();
}

#[test]
fn the_original_name_is_shown_only_when_the_name_differs() {
    let mut scan = scan_with(Ok(Renames::new()));
    let Ok(devices) = &mut scan.devices else {
        panic!("no device");
    };
    // The Arctis output was renamed "Casque"; the speakers keep their alias.
    let arctis = devices
        .iter_mut()
        .flat_map(|d| d.endpoints.iter_mut())
        .find(|e| e.node_name == ARCTIS)
        .unwrap();
    arctis.description = "Casque".into();
    let devices = scan.devices.clone().unwrap();
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let _ = app.update(Message::Scanned(scan));
    let State::Done(_, edits) = &app.state else {
        panic!("scan not done");
    };
    let endpoint = |name: &str| {
        devices
            .iter()
            .flat_map(|d| d.endpoints.iter())
            .find(|e| e.node_name.starts_with(name))
            .unwrap()
            .clone()
    };

    assert_eq!(
        edits[ARCTIS].original_to_show(&endpoint(ARCTIS)),
        Some("Arctis Nova Pro Stéréo analogique")
    );
    // "Enceintes" (alias) differs from the announced name "SW-208".
    assert_eq!(
        edits[SPEAKERS].original_to_show(&endpoint("bluez_output")),
        Some("SW-208")
    );
    // Not renamed: nothing more to show.
    let mono = "alsa_input.usb-SteelSeries_Arctis_Nova_Pro_Wireless-00.mono-fallback";
    assert_eq!(
        edits[mono].original.as_deref(),
        Some("Arctis Nova Pro Mono")
    );
    assert_eq!(edits[mono].original_to_show(&endpoint(mono)), None);
    let _ = app.view();
}

#[test]
fn after_reset_the_field_is_empty_and_shows_the_original_name() {
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::Reset(SPEAKERS.into()));
    let State::Done(_, edits) = &app.state else {
        panic!("scan not done");
    };
    assert_eq!(edits[SPEAKERS].name, "");
    assert_eq!(edits[SPEAKERS].original.as_deref(), Some("SW-208"));
    let _ = app.view();
}

fn without_bluetooth(mut scan: Scan) -> Scan {
    if let Ok(devices) = &mut scan.devices {
        devices.retain(|d| d.kind != Kind::Bluetooth);
    }
    scan
}

fn select(app: &mut App, kind: Kind) {
    let id = app
        .nav
        .iter()
        .find(|id| app.nav.data::<Kind>(*id) == Some(&kind))
        .unwrap();
    let _ = app.on_nav_select(id);
}

#[test]
fn the_first_scan_opens_the_first_page_with_devices() {
    let app = app_with(Ok(Renames::new()));
    assert_eq!(app.page(), Kind::Bluetooth);

    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let _ = app.update(Message::Scanned(without_bluetooth(scan_with(Ok(
        Renames::new(),
    )))));
    assert_eq!(app.page(), Kind::Usb);
    let _ = app.view();
}

#[test]
fn the_page_is_kept_while_bluetooth_reconnects() {
    // Bluetooth page opened by the first scan, speakers away at the next one.
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::Scanned(without_bluetooth(scan_with(Ok(
        Renames::new(),
    )))));
    assert_eq!(app.page(), Kind::Bluetooth);
    assert_eq!(app.nav.iter().count(), KINDS.len());
    let _ = app.view();

    // A page chosen by the user stays chosen.
    select(&mut app, Kind::Hdmi);
    let _ = app.update(Message::Scanned(scan_with(Ok(Renames::new()))));
    assert_eq!(app.page(), Kind::Hdmi);
    let _ = app.view();
}

#[test]
fn a_page_chosen_before_the_first_scan_is_kept() {
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    select(&mut app, Kind::Internal);
    let _ = app.update(Message::Scanned(scan_with(Ok(Renames::new()))));
    assert_eq!(app.page(), Kind::Internal);
    let _ = app.view();
}

#[test]
fn edits_are_kept_when_changing_page() {
    let mut app = app_with(Ok(Renames::new()));
    select(&mut app, Kind::Usb);
    type_name(&mut app, ARCTIS, "Casque");
    select(&mut app, Kind::Hdmi);
    let _ = app.view();
    let (renames, _) = app.pending().unwrap();
    assert_eq!(
        renames,
        Renames::from([(ARCTIS.to_owned(), named("Casque"))])
    );
}

#[test]
fn no_menu_when_there_is_nothing_to_browse() {
    let mut app = app_with(Ok(Renames::new()));
    assert!(app.nav_model().is_some());
    let unreadable = Scan {
        devices: Err("pw-dump".into()),
        ..scan_with(Ok(Renames::new()))
    };
    let _ = app.update(Message::Scanned(unreadable));
    assert!(app.nav_model().is_none());
    let incompatible = Scan {
        report: Report {
            wireplumber: Status::Missing,
            ..compatible()
        },
        ..scan_with(Ok(Renames::new()))
    };
    let _ = app.update(Message::Scanned(incompatible));
    assert!(app.nav_model().is_none());
}

#[test]
fn every_page_has_its_empty_message() {
    let mut app = app_with(Ok(Renames::new()));
    let _ = app.update(Message::Scanned(Scan {
        devices: Ok(Vec::new()),
        ..scan_with(Ok(Renames::new()))
    }));
    let messages: std::collections::BTreeSet<String> = KINDS.into_iter().map(empty_page).collect();
    assert_eq!(messages.len(), KINDS.len());
    for kind in KINDS {
        select(&mut app, kind);
        let _ = app.view();
    }
}

const SPEAKERS_FILE: &str = "51-enceintes-sw208.conf";
const CARDS_FILE: &str = "52-SWG-rename-devices.conf";

fn existing(name: &str, json: &str) -> ExistingFile {
    ExistingFile {
        name: name.into(),
        json: Ok(serde_json::from_str(json).unwrap()),
    }
}

fn scan_with_files(files: Vec<ExistingFile>, saved: Renames) -> Scan {
    Scan {
        existing: files,
        ..scan_with(Ok(saved))
    }
}

fn app_with_files(files: Vec<ExistingFile>) -> App {
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let _ = app.update(Message::Scanned(scan_with_files(files, Renames::new())));
    app
}

fn cards_file() -> ExistingFile {
    existing(
        CARDS_FILE,
        include_str!("../../tests/fixtures/52-SWG-rename-devices.json"),
    )
}

fn open_files_page(app: &mut App) {
    let id = app
        .nav
        .iter()
        .find(|id| app.nav.data::<FilesPage>(*id).is_some())
        .expect("no entry for the existing files");
    let _ = app.on_nav_select(id);
}

#[test]
fn the_existing_files_page_comes_and_goes_with_the_files() {
    let mut app = app_with_files(vec![cards_file()]);
    assert_eq!(app.nav.iter().count(), KINDS.len() + 1);
    open_files_page(&mut app);
    assert!(app.files_page());
    let _ = app.view();

    // Files disabled: the entry goes, the first page is shown.
    let _ = app.update(Message::Scanned(scan_with(Ok(Renames::new()))));
    assert_eq!(app.nav.iter().count(), KINDS.len());
    assert!(!app.files_page());
    assert_eq!(app.page(), Kind::Bluetooth);
}

#[test]
fn import_keeps_the_current_names_of_a_card_rule() {
    let mut app = app_with_files(vec![cards_file()]);
    assert!(app.pending().is_none());
    let _ = app.update(Message::Import(CARDS_FILE.into()));
    let (renames, _) = app.pending().unwrap();
    // Same name as today, but saved: it must survive the file being disabled.
    assert_eq!(renames[ARCTIS], named("Arctis Nova Pro Stéréo analogique"));
    assert_eq!(renames.len(), 4);
    open_files_page(&mut app);
    let _ = app.view();
}

#[test]
fn import_sets_the_type_of_a_bluetooth_rule() {
    let speakers = existing(
        SPEAKERS_FILE,
        include_str!("../../tests/fixtures/51-enceintes-sw208.json"),
    );
    let mut app = app_with_files(vec![speakers]);
    let _ = app.update(Message::Import(SPEAKERS_FILE.into()));
    let (renames, bluetooth) = app.pending().unwrap();
    assert_eq!(
        renames[SPEAKERS],
        Rename {
            description: Some("Enceintes".into()),
            form_factor: Some(FormFactor::Speaker),
        }
    );
    assert_eq!(bluetooth.len(), 1);
}

#[test]
fn a_file_is_disabled_only_once_its_rules_are_imported() {
    let mut app = app_with_files(vec![cards_file()]);
    let _ = app.update(Message::DisableChanged(CARDS_FILE.into(), true));
    assert!(app.to_disable.is_empty());

    let _ = app.update(Message::Import(CARDS_FILE.into()));
    let _ = app.update(Message::DisableChanged(CARDS_FILE.into(), true));
    assert_eq!(app.changes().unwrap().disable, [CARDS_FILE.to_owned()]);
    let _ = app.update(Message::Apply);
    assert!(app.dialog().is_some());
    open_files_page(&mut app);
    let _ = app.view();

    let _ = app.update(Message::DisableChanged(CARDS_FILE.into(), false));
    assert!(app.to_disable.is_empty());
}

#[test]
fn a_file_with_nothing_to_import_can_be_disabled_alone() {
    let json = r#"{"monitor.alsa.rules": [{
        "matches": [{"node.name": "alsa_output.pci-0000_01_00.1.hdmi-stereo"}],
        "actions": {"update-props": {"node.nick": "Écran"}}}]}"#;
    let mut app = app_with_files(vec![existing("53-nick.conf", json)]);
    assert!(app.changes().is_none());
    let _ = app.update(Message::DisableChanged("53-nick.conf".into(), true));
    let changes = app.changes().unwrap();
    assert!(changes.renames.is_empty() && changes.aliases.is_empty());
    assert_eq!(changes.disable, ["53-nick.conf".to_owned()]);
    // The Bluetooth speakers present are connected again after the restart.
    assert_eq!(changes.reconnect, ["00:11:22:33:44:55".to_owned()]);
    assert!(changes.expected.contains(SPEAKERS));

    let _ = app.update(Message::ConfirmApply);
    assert!(matches!(app.state, State::Applying));
}

#[test]
fn a_file_with_an_unsupported_part_cannot_be_disabled() {
    let files = vec![
        existing(
            "54-settings.conf",
            r#"{"wireplumber.settings": {"bluetooth.autoswitch-to-headset-profile": false}}"#,
        ),
        ExistingFile {
            name: "55-illisible.conf".into(),
            json: Err("spa-json-dump".into()),
        },
    ];
    let mut app = app_with_files(files);
    let _ = app.update(Message::DisableChanged("54-settings.conf".into(), true));
    let _ = app.update(Message::DisableChanged("55-illisible.conf".into(), true));
    assert!(app.to_disable.is_empty());
    open_files_page(&mut app);
    let _ = app.view();
}

#[test]
fn the_files_page_shows_rules_already_renamed_and_unsupported_types() {
    let speakers = existing(
        SPEAKERS_FILE,
        include_str!("../../tests/fixtures/51-enceintes-sw208.json"),
    );
    let handset = existing(
        "56-handset.conf",
        r#"{"monitor.alsa.rules": [{"matches": [{"node.name": "x"}],
            "actions": {"update-props": {"device.form-factor": "handset"}}}]}"#,
    );
    let saved = Renames::from([(SPEAKERS.to_owned(), named("Salon"))]);
    let (mut app, _) = App::init(cosmic::Core::default(), ());
    let scan = scan_with_files(vec![speakers, cards_file(), handset], saved);
    let _ = app.update(Message::Scanned(scan));
    // The speakers file: its output is already renamed by the application,
    // nothing to import, no button.
    assert!(app.reports[0].can_disable());
    assert!(app.import_button(&app.reports[0]).is_none());
    assert!(app.import_button(&app.reports[1]).is_some());
    assert!(!app.reports[2].can_disable());
    open_files_page(&mut app);
    let _ = app.view();
}

#[test]
fn the_about_panel_opens_and_closes() {
    let mut app = app_with(Ok(Renames::new()));
    assert!(!app.about_shown);
    let _ = app.update(Message::ToggleAbout);
    assert!(app.about_shown);
    let _ = app.context_drawer();
    let _ = app.update(Message::ToggleAbout);
    assert!(!app.about_shown);

    let _ = app.update(Message::ToggleAbout);
    let _ = app.update(Message::CloseAbout);
    assert!(!app.about_shown);
    assert_eq!(app.header_end().len(), 3);
}

#[test]
fn the_about_panel_shows_what_cargo_toml_says() {
    let (app, _) = App::init(cosmic::Core::default(), ());
    let about = format!("{:?}", app.about);
    for value in [
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_LICENSE"),
        env!("CARGO_PKG_REPOSITORY"),
    ] {
        assert!(about.contains(value), "{value} missing from {about}");
    }
}

#[test]
fn opening_a_link_changes_nothing_in_the_window() {
    let mut app = app_with(Ok(Renames::new()));
    type_name(&mut app, ARCTIS, "Casque");
    let _ = app.update(Message::OpenUrl(env!("CARGO_PKG_REPOSITORY").into()));
    assert!(app.pending().is_some());
    assert!(matches!(app.state, State::Done(..)));
}

#[test]
fn every_type_has_its_own_name_in_the_list() {
    let (app, _) = App::init(cosmic::Core::default(), ());
    let names = &app.form_factor_names;
    assert_eq!(names.len(), FormFactor::ALL.len() + 1);
    let distinct: std::collections::BTreeSet<&String> = names.iter().collect();
    assert_eq!(distinct.len(), names.len());
}
