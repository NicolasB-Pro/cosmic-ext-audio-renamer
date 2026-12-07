//! The COSMIC window: a scan at startup (and on "Refresh"), then either what is
//! missing on the system or the list of audio devices.

use crate::compat::{self, Report, Status};
use crate::devices::{Device, Direction, Kind};
use crate::fl;
use crate::system::{self, Scan};
use cosmic::iced::Length;
use cosmic::prelude::*;
use cosmic::widget::{self, settings};

pub struct App {
    core: cosmic::Core,
    state: State,
}

enum State {
    Scanning,
    Done(Scan),
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Scanned(Scan),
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
        let mut app = App {
            core,
            state: State::Scanning,
        };
        let title = match app.core.main_window_id() {
            Some(id) => app.set_window_title(fl!("app-title"), id),
            None => Task::none(),
        };
        (app, Task::batch([title, scan()]))
    }

    fn header_end(&self) -> Vec<Element<'_, Message>> {
        let refresh = widget::button::icon(widget::icon::from_name("view-refresh-symbolic"))
            .tooltip(fl!("refresh"))
            .on_press_maybe(matches!(self.state, State::Done(_)).then_some(Message::Refresh));
        vec![refresh.into()]
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        match message {
            Message::Refresh => {
                self.state = State::Scanning;
                scan()
            }
            Message::Scanned(scan) => {
                self.state = State::Done(scan);
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let content: Element<_> = match &self.state {
            State::Scanning => widget::text::body(fl!("scanning")).into(),
            State::Done(scan) if !scan.report.is_compatible() => incompatible(&scan.report),
            State::Done(Scan {
                devices: Err(error),
                ..
            }) => widget::text::body(fl!("scan-error", error = error.as_str())).into(),
            State::Done(Scan {
                report,
                devices: Ok(devices),
            }) => device_list(report, devices),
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

fn scan() -> Task<cosmic::Action<Message>> {
    Task::perform(system::scan(), |scan| {
        cosmic::Action::App(Message::Scanned(scan))
    })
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
                .add(check(fl!("check-bluez"), report.bluez)),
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

fn device_list<'a>(report: &Report, devices: &'a [Device]) -> Element<'a, Message> {
    let spacing = cosmic::theme::spacing();
    let mut column = widget::column::with_capacity(5).spacing(spacing.space_m);

    if report.bluez != Status::Ok {
        column = column.push(widget::text::body(fl!("bluez-missing")));
    }
    if devices.is_empty() {
        return column.push(widget::text::body(fl!("no-device"))).into();
    }

    for kind in [Kind::Bluetooth, Kind::Usb, Kind::Hdmi, Kind::Internal] {
        let of_kind: Vec<&Device> = devices.iter().filter(|d| d.kind == kind).collect();
        if of_kind.is_empty() {
            continue;
        }
        let mut group = widget::column::with_capacity(of_kind.len() + 1)
            .spacing(spacing.space_s)
            .push(widget::text::title4(kind_name(kind)));
        for device in of_kind {
            group = group.push(device_section(device));
        }
        column = column.push(group);
    }
    column.into()
}

fn device_section(device: &Device) -> Element<'_, Message> {
    let mut section = settings::section().title(device.description.as_str());
    if device.endpoints.is_empty() {
        section = section.add(
            settings::item::builder(fl!("no-endpoint"))
                .control(widget::text::caption(device.name.as_str())),
        );
    }
    for endpoint in &device.endpoints {
        let (icon, label) = match endpoint.direction {
            Direction::Output => ("audio-speakers-symbolic", fl!("output")),
            Direction::Input => ("audio-input-microphone-symbolic", fl!("input")),
        };
        section = section.add(
            settings::item::builder(endpoint.description.as_str())
                .description(endpoint.node_name.as_str())
                .icon(widget::icon::from_name(icon).size(24).icon())
                .control(widget::text::caption(label)),
        );
    }
    section.into()
}

fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Bluetooth => fl!("kind-bluetooth"),
        Kind::Usb => fl!("kind-usb"),
        Kind::Hdmi => fl!("kind-hdmi"),
        Kind::Internal => fl!("kind-internal"),
    }
}
