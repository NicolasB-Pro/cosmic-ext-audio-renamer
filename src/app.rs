//! The COSMIC window: a scan at startup (and on "Refresh"), then either what is
//! missing on the system or the audio devices, one page per kind in the menu on the
//! left. Their outputs and inputs can be renamed; "Apply" writes the rules and
//! restarts WirePlumber. When rules files written by hand exist, a fifth page shows
//! them, imports their rules and disables them.

use crate::compat::{self, Report, Status};
use crate::devices::{self, Device, Direction, Endpoint, Kind};
use crate::fl;
use crate::import::{self, FileReport, RuleReport, RuleStatus, Unsupported};
use crate::rules::{self, AliasChange, FormFactor, Renames};
use crate::system::{self, Scan};
use cosmic::iced::{Alignment, Length};
use cosmic::prelude::*;
use cosmic::widget::{self, nav_bar, settings};
use std::collections::{BTreeMap, BTreeSet};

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
        vec![refresh.into(), apply.into()]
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
                let Some((renames, bluetooth, disable)) = self.changes() else {
                    return Task::none();
                };
                let (expected, reconnect, rules_at_scan) = match &self.state {
                    State::Done(scan, _) => match &scan.devices {
                        Ok(devices) => (
                            rules::targets(devices),
                            rules::bluetooth_addresses(devices),
                            scan.rules_file.clone(),
                        ),
                        Err(_) => (Default::default(), Vec::new(), scan.rules_file.clone()),
                    },
                    _ => Default::default(),
                };
                self.apply_error = None;
                self.state = State::Applying;
                let apply = system::apply(
                    rules::render(&renames),
                    bluetooth,
                    reconnect,
                    expected,
                    disable,
                    rules_at_scan,
                );
                return Task::perform(apply, |r| cosmic::Action::App(Message::Applied(r)));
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

    /// "Import", only when the file has something new to import; "Imported" once done.
    fn import_button<'a>(&self, report: &FileReport) -> Option<Element<'a, Message>> {
        report.imports().next()?;
        let imported = self.imported.contains(&report.name);
        let label = if imported {
            fl!("imported")
        } else {
            fl!("import")
        };
        Some(
            widget::button::standard(label)
                .on_press_maybe((!imported).then(|| Message::Import(report.name.clone())))
                .into(),
        )
    }

    /// A file can be disabled when nothing would be lost unnoticed, and once its
    /// rules are imported (if it has any to import).
    fn can_disable(&self, report: &FileReport) -> bool {
        report.can_disable()
            && (report.imports().next().is_none() || self.imported.contains(&report.name))
    }

    /// What "Apply" would do: renames, Bluetooth changes, files to disable.
    fn changes(&self) -> Option<(Renames, Vec<AliasChange>, Vec<String>)> {
        let State::Done(scan, _) = &self.state else {
            return None;
        };
        let Ok(saved) = &scan.rules else {
            return None;
        };
        let disable: Vec<String> = self.to_disable.iter().cloned().collect();
        let (renames, bluetooth) = match self.pending() {
            Some(pending) => pending,
            None if !disable.is_empty() => (saved.clone(), Vec::new()),
            None => return None,
        };
        Some((renames, bluetooth, disable))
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

    fn device_list<'a>(
        &'a self,
        report: &Report,
        devices: &'a [Device],
        rules: &'a Result<Renames, String>,
        edits: &'a Edits,
    ) -> Element<'a, Message> {
        let spacing = cosmic::theme::spacing();
        let mut column = widget::column::with_capacity(7).spacing(spacing.space_m);

        if let Some(error) = &self.apply_error {
            column = column.push(widget::text::body(fl!(
                "apply-error",
                error = error.as_str()
            )));
        }
        if let Err(error) = rules {
            column = column.push(widget::text::body(fl!(
                "rules-error",
                error = error.as_str()
            )));
        }
        if self.files_page() {
            return column.push(self.files_view()).into();
        }
        let page = self.page();
        column = column.push(widget::text::title3(kind_name(page)));
        if page == Kind::Bluetooth && report.bluez != Status::Ok {
            column = column.push(widget::text::body(fl!("bluez-missing")));
        }

        let of_page: Vec<&Device> = devices.iter().filter(|d| d.kind == page).collect();
        if of_page.is_empty() {
            return column.push(widget::text::body(empty_page(page))).into();
        }
        for device in of_page {
            column = column.push(self.device_section(device, edits));
        }
        column.into()
    }

    fn files_view(&self) -> Element<'_, Message> {
        let spacing = cosmic::theme::spacing();
        let mut column = widget::column::with_capacity(self.reports.len() + 2)
            .spacing(spacing.space_m)
            .push(widget::text::title3(fl!("files-title")))
            .push(widget::text::body(fl!("files-help")));
        for report in &self.reports {
            column = column.push(self.file_section(report));
        }
        column.into()
    }

    fn file_section<'a>(&'a self, report: &'a FileReport) -> Element<'a, Message> {
        let mut section = settings::section().title(report.name.as_str());
        if let Some(error) = &report.error {
            section = section.add(widget::text::body(fl!(
                "file-error",
                error = error.as_str()
            )));
        }
        for rule in &report.rules {
            section = section.add(rule_row(rule));
        }

        if let Some(import) = self.import_button(report) {
            section = section.add(settings::item::builder(fl!("import-help")).control(import));
        }

        let name = report.name.clone();
        section = if self.can_disable(report) {
            section.add(
                settings::item::builder(fl!("disable-file"))
                    .toggler(self.to_disable.contains(&report.name), move |disable| {
                        Message::DisableChanged(name.clone(), disable)
                    }),
            )
        } else {
            let why = if report.can_disable() {
                fl!("disable-import-first")
            } else {
                fl!("disable-impossible")
            };
            section.add(
                settings::item::builder(fl!("disable-file")).control(widget::text::caption(why)),
            )
        };
        section.into()
    }

    fn device_section<'a>(&'a self, device: &'a Device, edits: &'a Edits) -> Element<'a, Message> {
        let mut section = settings::section().title(device.description.as_str());
        if device.endpoints.is_empty() {
            section = section.add(
                settings::item::builder(fl!("no-endpoint"))
                    .control(widget::text::caption(device.name.as_str())),
            );
        }
        for endpoint in &device.endpoints {
            let target = rules::target(device, endpoint);
            if let Some(edit) = edits.get(&target) {
                section = section.add(self.endpoint_row(endpoint, target, edit));
            }
        }
        section.into()
    }

    fn endpoint_row<'a>(
        &'a self,
        endpoint: &'a Endpoint,
        target: String,
        edit: &'a Edit,
    ) -> Element<'a, Message> {
        let form_factor = edit.form_factor.or_else(|| {
            endpoint
                .form_factor
                .as_deref()
                .and_then(FormFactor::from_value)
        });
        let (default_icon, direction) = match endpoint.direction {
            Direction::Output => ("audio-speakers-symbolic", fl!("output")),
            Direction::Input => ("audio-input-microphone-symbolic", fl!("input")),
        };
        let icon = match form_factor {
            Some(f) => format!("{}-symbolic", f.icon()),
            None => default_icon.to_owned(),
        };

        let placeholder = edit
            .original
            .clone()
            .unwrap_or_else(|| fl!("original-name"));
        let name = {
            let target = target.clone();
            widget::text_input(placeholder, edit.name.as_str())
                .on_input(move |name| Message::NameChanged(target.clone(), name))
        };
        let selected = edit
            .form_factor
            .and_then(|f| FormFactor::ALL.iter().position(|&g| g == f))
            .map_or(0, |i| i + 1);
        let form_factor_list = {
            let target = target.clone();
            widget::dropdown(&self.form_factor_names, Some(selected), move |i| {
                Message::FormFactorChanged(
                    target.clone(),
                    i.checked_sub(1).map(|i| FormFactor::ALL[i]),
                )
            })
        };
        let reset = widget::button::icon(widget::icon::from_name("edit-undo-symbolic"))
            .tooltip(fl!("reset"))
            .on_press(Message::Reset(target));

        let original = edit
            .original_to_show(endpoint)
            .map(|original| labelled(fl!("original-name-label"), original.to_owned()));

        settings::item_row(vec![
            widget::icon::from_name(icon).size(24).icon().into(),
            widget::column::with_capacity(3)
                .spacing(cosmic::theme::spacing().space_xxxs)
                .width(Length::Fill)
                .push(name)
                .push_maybe(original)
                .push(labelled(direction, format!("· {}", endpoint.node_name)))
                .into(),
            form_factor_list.into(),
            reset.into(),
        ])
        .align_y(Alignment::Center)
        .into()
    }
}

fn rule_row(rule: &RuleReport) -> Element<'_, Message> {
    let matches = if rule.matches.is_empty() {
        fl!("rule-whole-file")
    } else {
        rule.matches.clone()
    };
    let status = match &rule.status {
        RuleStatus::Imported(imports) => {
            let names: Vec<&str> = imports
                .iter()
                .map(|(target, rename)| rename.description.as_deref().unwrap_or(target))
                .collect();
            fl!("rule-imported", names = names.join(", "))
        }
        RuleStatus::AlreadyRenamed => fl!("rule-already"),
        RuleStatus::Orphan => fl!("rule-orphan"),
        RuleStatus::NothingToImport => fl!("rule-nothing"),
        RuleStatus::Unsupported(why) => fl!("rule-unsupported", why = unsupported_text(why)),
    };
    let mut column = widget::column::with_capacity(3)
        .spacing(cosmic::theme::spacing().space_xxxs)
        .width(Length::Fill)
        .push(widget::text::body(matches))
        .push(widget::text::caption(status));
    if !rule.lost.is_empty() {
        column = column.push(labelled(fl!("rule-lost"), rule.lost.join(", ")));
    }
    settings::item_row(vec![column.into()]).into()
}

fn unsupported_text(why: &Unsupported) -> String {
    match why {
        Unsupported::Section(name) => fl!("why-section", name = name.as_str()),
        Unsupported::Shape => fl!("why-shape"),
        Unsupported::Condition(name) => fl!("why-condition", name = name.as_str()),
        Unsupported::Property(name) => fl!("why-property", name = name.as_str()),
        Unsupported::FormFactor(name) => fl!("why-form-factor", name = name.as_str()),
        Unsupported::Regex(name) => fl!("why-regex", name = name.as_str()),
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

fn empty_page(kind: Kind) -> String {
    match kind {
        Kind::Bluetooth => fl!("empty-bluetooth"),
        Kind::Usb => fl!("empty-usb"),
        Kind::Hdmi => fl!("empty-hdmi"),
        Kind::Internal => fl!("empty-internal"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::ExistingFile;
    use crate::rules::Rename;
    use cosmic::Application;
    use std::collections::HashMap;

    const FIXTURE: &str = include_str!("../tests/fixtures/pw-dump.json");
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
        assert_eq!(app.header_end().len(), 2);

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
        let messages: std::collections::BTreeSet<String> =
            KINDS.into_iter().map(empty_page).collect();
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
            include_str!("../tests/fixtures/52-SWG-rename-devices.json"),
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
            include_str!("../tests/fixtures/51-enceintes-sw208.json"),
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
        let (_, _, disable) = app.changes().unwrap();
        assert_eq!(disable, [CARDS_FILE.to_owned()]);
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
        let (renames, bluetooth, disable) = app.changes().unwrap();
        assert!(renames.is_empty() && bluetooth.is_empty());
        assert_eq!(disable, ["53-nick.conf".to_owned()]);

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
            include_str!("../tests/fixtures/51-enceintes-sw208.json"),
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
    fn every_type_has_its_own_name_in_the_list() {
        let (app, _) = App::init(cosmic::Core::default(), ());
        let names = &app.form_factor_names;
        assert_eq!(names.len(), FormFactor::ALL.len() + 1);
        let distinct: std::collections::BTreeSet<&String> = names.iter().collect();
        assert_eq!(distinct.len(), names.len());
    }
}
