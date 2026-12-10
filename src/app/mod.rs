// SPDX-License-Identifier: GPL-3.0-only

//! The COSMIC window: a scan at startup (and on "Refresh"), then either what is
//! missing on the system or the audio devices, one page per kind in the menu on the
//! left. Their outputs and inputs can be renamed; "Apply" writes the rules and
//! restarts WirePlumber. When rules files written by hand exist, a fifth page shows
//! them, imports their rules and disables them.

use crate::compat::{self, Report, Status};
use crate::devices::{self, Endpoint, Kind};
use crate::fl;
use crate::import::{self, FileReport};
use crate::rules::{self, AliasChange, FormFactor, Renames};
use crate::system::{self, Changes, Scan};
use cosmic::iced::Length;
use cosmic::prelude::*;
use cosmic::widget::{self, nav_bar, settings};
use std::collections::{BTreeMap, BTreeSet};

mod devices_page;
mod files_page;
#[cfg(test)]
mod tests;

/// The pages of the menu, always all shown: a Bluetooth device can be away for a
/// few seconds while it reconnects.
const KINDS: [Kind; 4] = [Kind::Bluetooth, Kind::Usb, Kind::Hdmi, Kind::Internal];

/// Data of the menu entry "Existing files", shown only when there are some.
struct FilesPage;

pub struct App {
    core: cosmic::Core,
    state: State,
    /// The menu on the left; each entry holds its `Kind`. Kept across scans.
    nav: nav_bar::Model,
    /// A page was chosen (by the first scan with devices, or by the user).
    page_chosen: bool,
    /// "Unchanged", then the name of each form factor, in the order of `FormFactor::ALL`.
    form_factor_names: Vec<String>,
    /// The confirmation dialog of "Apply" is open.
    confirming: bool,
    /// Error of the last "Apply".
    apply_error: Option<String>,
    /// The rules files written by hand, analysed at each scan.
    reports: Vec<FileReport>,
    /// The files whose rules were imported into the edits (until the next scan).
    imported: BTreeSet<String>,
    /// The files to disable (`.conf.bak`) at the next "Apply".
    to_disable: BTreeSet<String>,
    /// Name, icon, version, license and repository, from `Cargo.toml`.
    about: widget::about::About,
    /// The "About" panel is open.
    about_shown: bool,
}

enum State {
    Scanning,
    Applying,
    /// Boxed: a scan is much larger than the other states.
    Done(Box<Scan>, Edits),
}

/// What is typed for each output and input, by target (see `rules::target`).
type Edits = BTreeMap<String, Edit>;

#[derive(Debug, Clone)]
struct Edit {
    /// As typed: trimmed only when saved. Empty: the original name.
    name: String,
    form_factor: Option<FormFactor>,
    /// The name without any rule of the application (not edited), when known.
    original: Option<String>,
    /// The name comes from a file written by hand: saved even if it is the current one.
    imported: bool,
}

impl Edit {
    /// The original name, shown only when the current name differs from it.
    fn original_to_show<'a>(&'a self, endpoint: &Endpoint) -> Option<&'a str> {
        self.original
            .as_deref()
            .filter(|original| *original != endpoint.description)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Scanned(Scan),
    NameChanged(String, String),
    FormFactorChanged(String, Option<FormFactor>),
    Reset(String),
    Apply,
    ConfirmApply,
    CancelApply,
    Applied(Result<(), String>),
    Import(String),
    DisableChanged(String, bool),
    ToggleAbout,
    CloseAbout,
    OpenUrl(String),
}

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "co.scopa.AudioRenamer";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(core: cosmic::Core, _flags: ()) -> (Self, Task<cosmic::Action<Message>>) {
        let form_factor_names = std::iter::once(fl!("form-factor-unchanged"))
            .chain(FormFactor::ALL.into_iter().map(form_factor_name))
            .collect();
        let mut nav = nav_bar::Model::default();
        for kind in KINDS {
            nav.insert()
                .text(kind_name(kind))
                .icon(widget::icon::from_name(kind_icon(kind)))
                .data(kind);
        }
        nav.activate_position(0);
        let mut app = App {
            core,
            state: State::Scanning,
            nav,
            page_chosen: false,
            form_factor_names,
            confirming: false,
            apply_error: None,
            reports: Vec::new(),
            imported: BTreeSet::new(),
            to_disable: BTreeSet::new(),
            about: about(),
            about_shown: false,
        };
        let title = match app.core.main_window_id() {
            Some(id) => app.set_window_title(fl!("app-title"), id),
            None => Task::none(),
        };
        (app, Task::batch([title, scan()]))
    }

    /// No menu on the "incompatible" or "unreadable" screens: nothing to browse.
    fn nav_model(&self) -> Option<&nav_bar::Model> {
        match &self.state {
            State::Done(scan, _) if !scan.report.is_compatible() || scan.devices.is_err() => None,
            _ => Some(&self.nav),
        }
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<cosmic::Action<Message>> {
        self.nav.activate(id);
        self.page_chosen = true;
        Task::none()
    }

    fn header_end(&self) -> Vec<Element<'_, Message>> {
        let refresh = widget::button::icon(widget::icon::from_name("view-refresh-symbolic"))
            .tooltip(fl!("refresh"))
            .on_press_maybe(matches!(self.state, State::Done(..)).then_some(Message::Refresh));
        let apply = widget::button::suggested(fl!("apply"))
            .on_press_maybe(self.changes().is_some().then_some(Message::Apply));
        let about = widget::button::icon(widget::icon::from_name("help-about-symbolic"))
            .tooltip(fl!("about"))
            .on_press(Message::ToggleAbout);
        vec![refresh.into(), about.into(), apply.into()]
    }

    /// The "About" panel, opened from the header.
    fn context_drawer(&self) -> widget::ContextDrawer<'_, Message> {
        widget::context_drawer(
            widget::about(&self.about, |url| Message::OpenUrl(url.to_owned())),
            Message::CloseAbout,
        )
        .title(fl!("about"))
    }

    fn dialog(&self) -> Option<Element<'_, Message>> {
        self.confirming.then(|| {
            let mut body = fl!("apply-body");
            if !self.to_disable.is_empty() {
                let files = self
                    .to_disable
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                body = format!("{body}\n\n{}", fl!("apply-disable", files = files));
            }
            widget::dialog()
                .title(fl!("apply-title"))
                .body(body)
                .primary_action(
                    widget::button::suggested(fl!("apply")).on_press(Message::ConfirmApply),
                )
                .secondary_action(
                    widget::button::standard(fl!("cancel")).on_press(Message::CancelApply),
                )
                .into()
        })
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        match message {
            Message::Refresh => {
                self.state = State::Scanning;
                return scan();
            }
            Message::Scanned(scan) => {
                if !self.page_chosen
                    && let Ok(devices) = &scan.devices
                    && let Some(kind) = KINDS
                        .into_iter()
                        .find(|k| devices.iter().any(|d| d.kind == *k))
                {
                    self.show_page(kind);
                    self.page_chosen = true;
                }
                self.reports = match (&scan.devices, &scan.rules) {
                    (Ok(devices), Ok(saved)) => import::analyse(&scan.existing, devices, saved),
                    _ => Vec::new(),
                };
                self.imported.clear();
                self.to_disable.clear();
                self.sync_files_entry();
                let edits = initial_edits(&scan);
                self.state = State::Done(Box::new(scan), edits);
            }
            Message::NameChanged(target, name) => {
                if let Some(edit) = self.edit_mut(&target) {
                    edit.name = name;
                }
            }
            Message::FormFactorChanged(target, form_factor) => {
                if let Some(edit) = self.edit_mut(&target) {
                    edit.form_factor = form_factor;
                }
            }
            Message::Reset(target) => {
                if let Some(edit) = self.edit_mut(&target) {
                    edit.name.clear();
                    edit.form_factor = None;
                }
            }
            Message::Apply => self.confirming = true,
            Message::CancelApply => self.confirming = false,
            Message::ConfirmApply => {
                self.confirming = false;
                let Some(changes) = self.changes() else {
                    return Task::none();
                };
                self.apply_error = None;
                self.state = State::Applying;
                return Task::perform(system::apply(changes), |r| {
                    cosmic::Action::App(Message::Applied(r))
                });
            }
            Message::Applied(result) => {
                self.apply_error = result.err();
                self.state = State::Scanning;
                return scan();
            }
            Message::Import(name) => {
                let imports: Vec<_> = self
                    .reports
                    .iter()
                    .filter(|r| r.name == name)
                    .flat_map(|r| r.imports().cloned())
                    .collect();
                for (target, rename) in imports {
                    if let Some(edit) = self.edit_mut(&target) {
                        if let Some(description) = rename.description {
                            edit.name = description;
                            edit.imported = true;
                        }
                        if rename.form_factor.is_some() {
                            edit.form_factor = rename.form_factor;
                        }
                    }
                }
                self.imported.insert(name);
            }
            Message::ToggleAbout => {
                self.about_shown = !self.about_shown;
                self.core.set_show_context(self.about_shown);
            }
            Message::CloseAbout => {
                self.about_shown = false;
                self.core.set_show_context(false);
            }
            Message::OpenUrl(url) => {
                return Task::perform(system::open_url(url), |_| cosmic::Action::None);
            }
            Message::DisableChanged(name, disable) => {
                let allowed = self
                    .reports
                    .iter()
                    .any(|r| r.name == name && self.can_disable(r));
                if disable && allowed {
                    self.to_disable.insert(name);
                } else {
                    self.to_disable.remove(&name);
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let content: Element<_> = match &self.state {
            State::Scanning => widget::text::body(fl!("scanning")).into(),
            State::Applying => widget::text::body(fl!("applying")).into(),
            State::Done(scan, _) if !scan.report.is_compatible() => incompatible(&scan.report),
            State::Done(scan, edits) => match &scan.devices {
                Err(error) => widget::text::body(fl!("scan-error", error = error.as_str())).into(),
                Ok(devices) => self.device_list(&scan.report, devices, &scan.rules, edits),
            },
        };

        widget::scrollable(
            widget::container(content)
                .max_width(800)
                .padding(cosmic::theme::spacing().space_m),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

impl App {
    /// The kind of the page shown.
    fn page(&self) -> Kind {
        self.nav
            .active_data::<Kind>()
            .copied()
            .unwrap_or(Kind::Bluetooth)
    }

    fn files_page(&self) -> bool {
        self.nav.active_data::<FilesPage>().is_some()
    }

    /// The entry "Existing files" is in the menu only when there are some.
    fn sync_files_entry(&mut self) {
        let entry = self
            .nav
            .iter()
            .find(|id| self.nav.data::<FilesPage>(*id).is_some());
        match (entry, self.reports.is_empty()) {
            (None, false) => {
                self.nav
                    .insert()
                    .text(fl!("files-title"))
                    .icon(widget::icon::from_name("document-open-symbolic"))
                    .data(FilesPage);
            }
            (Some(id), true) => {
                let shown = self.files_page();
                self.nav.remove(id);
                if shown {
                    self.nav.activate_position(0);
                }
            }
            _ => {}
        }
    }

    /// A file can be disabled when nothing would be lost unnoticed, and once its
    /// rules are imported (if it has any to import).
    fn can_disable(&self, report: &FileReport) -> bool {
        report.can_disable()
            && (report.imports().next().is_none() || self.imported.contains(&report.name))
    }

    /// What "Apply" would do: renames, Bluetooth changes, files to disable.
    fn changes(&self) -> Option<Changes> {
        let State::Done(scan, _) = &self.state else {
            return None;
        };
        let (Ok(devices), Ok(saved)) = (&scan.devices, &scan.rules) else {
            return None;
        };
        let disable: Vec<String> = self.to_disable.iter().cloned().collect();
        let (renames, aliases) = match self.pending() {
            Some(pending) => pending,
            None if !disable.is_empty() => (saved.clone(), Vec::new()),
            None => return None,
        };
        Some(Changes {
            renames,
            aliases,
            reconnect: rules::bluetooth_addresses(devices),
            expected: rules::targets(devices),
            disable,
            rules_at_scan: scan.rules_file.clone(),
        })
    }

    fn show_page(&mut self, kind: Kind) {
        let id = self
            .nav
            .iter()
            .find(|id| self.nav.data::<Kind>(*id) == Some(&kind));
        if let Some(id) = id {
            self.nav.activate(id);
        }
    }

    fn edit_mut(&mut self, target: &str) -> Option<&mut Edit> {
        match &mut self.state {
            State::Done(_, edits) => edits.get_mut(target),
            _ => None,
        }
    }

    /// The renames to write and the Bluetooth devices to update, when something
    /// changed and the rules file could be read.
    fn pending(&self) -> Option<(Renames, Vec<AliasChange>)> {
        let State::Done(scan, edits) = &self.state else {
            return None;
        };
        let (Ok(devices), Ok(saved)) = (&scan.devices, &scan.rules) else {
            return None;
        };
        let present = devices.iter().flat_map(|device| {
            device.endpoints.iter().filter_map(move |endpoint| {
                let target = rules::target(device, endpoint);
                let edit = edits.get(&target)?;
                let was_renamed =
                    edit.imported || saved.get(&target).is_some_and(|r| r.description.is_some());
                let rename = rules::rename(
                    &edit.name,
                    &endpoint.description,
                    was_renamed,
                    edit.form_factor,
                );
                Some((target, rename))
            })
        });
        let renames = rules::updated(saved, present);
        (renames != *saved).then(|| {
            let bluetooth = rules::alias_changes(devices, saved, &renames);
            (renames, bluetooth)
        })
    }
}

/// A small line: the label in bold, then the value.
fn labelled<'a>(label: String, value: String) -> Element<'a, Message> {
    widget::row::with_capacity(2)
        .spacing(cosmic::theme::spacing().space_xxxs)
        .push(widget::text::caption(label).font(cosmic::font::bold()))
        .push(widget::text::caption(value))
        .into()
}

/// The "About" panel: everything comes from `Cargo.toml`, nothing to keep up to date.
fn about() -> widget::about::About {
    const ICON: &[u8] =
        include_bytes!("../../res/icons/hicolor/scalable/apps/co.scopa.AudioRenamer.svg");
    widget::about::About::default()
        .name(fl!("app-title"))
        .icon(widget::icon::from_svg_bytes(ICON))
        .version(env!("CARGO_PKG_VERSION"))
        .license(env!("CARGO_PKG_LICENSE"))
        .links([(fl!("repository"), env!("CARGO_PKG_REPOSITORY"))])
}

fn scan() -> Task<cosmic::Action<Message>> {
    Task::perform(system::scan(), |scan| {
        cosmic::Action::App(Message::Scanned(scan))
    })
}

/// Each output and input starts with its current name, its saved form factor and
/// its original name.
fn initial_edits(scan: &Scan) -> Edits {
    let Ok(devices) = &scan.devices else {
        return Edits::new();
    };
    devices
        .iter()
        .flat_map(|device| {
            device.endpoints.iter().map(move |endpoint| {
                let target = rules::target(device, endpoint);
                let form_factor = scan
                    .rules
                    .as_ref()
                    .ok()
                    .and_then(|saved| saved.get(&target)?.form_factor);
                let edit = Edit {
                    name: endpoint.description.clone(),
                    form_factor,
                    original: devices::original_description(
                        device,
                        endpoint,
                        &scan.bluetooth_names,
                    ),
                    imported: false,
                };
                (target, edit)
            })
        })
        .collect()
}

fn incompatible(report: &Report) -> Element<'_, Message> {
    let check = |name: String, status: Status| {
        settings::item::builder(name).control(widget::text::body(status_text(status)))
    };
    widget::column::with_capacity(3)
        .spacing(cosmic::theme::spacing().space_s)
        .push(widget::text::title3(fl!("incompatible-title")))
        .push(widget::text::body(fl!("incompatible-help")))
        .push(
            settings::section()
                .add(check(fl!("check-pipewire"), report.pipewire))
                .add(check(fl!("check-wireplumber"), report.wireplumber))
                .add(check(fl!("check-bluez"), report.bluez))
                .add(check(fl!("check-spa-json-dump"), report.spa_json_dump)),
        )
        .into()
}

fn status_text(status: Status) -> String {
    match status {
        Status::Ok => fl!("status-ok"),
        Status::Missing => fl!("status-missing"),
        Status::TooOld(found) => fl!(
            "status-too-old",
            found = found.to_string(),
            required = compat::MIN_WIREPLUMBER.to_string()
        ),
        Status::Unreadable => fl!("status-unreadable"),
    }
}

fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Bluetooth => fl!("kind-bluetooth"),
        Kind::Usb => fl!("kind-usb"),
        Kind::Hdmi => fl!("kind-hdmi"),
        Kind::Internal => fl!("kind-internal"),
    }
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Bluetooth => "bluetooth-symbolic",
        Kind::Usb => "drive-harddisk-usb-symbolic",
        Kind::Hdmi => "video-display-symbolic",
        Kind::Internal => "audio-card-symbolic",
    }
}

fn form_factor_name(form_factor: FormFactor) -> String {
    match form_factor {
        FormFactor::Speaker => fl!("form-factor-speaker"),
        FormFactor::Portable => fl!("form-factor-portable"),
        FormFactor::Hifi => fl!("form-factor-hifi"),
        FormFactor::HandsFree => fl!("form-factor-hands-free"),
        FormFactor::Car => fl!("form-factor-car"),
        FormFactor::Headphone => fl!("form-factor-headphone"),
        FormFactor::Headset => fl!("form-factor-headset"),
        FormFactor::Tv => fl!("form-factor-tv"),
        FormFactor::Microphone => fl!("form-factor-microphone"),
        FormFactor::Webcam => fl!("form-factor-webcam"),
        FormFactor::Internal => fl!("form-factor-internal"),
    }
}
