// SPDX-License-Identifier: GPL-3.0-only

//! The page of one kind of device: its outputs and inputs, with their name, type
//! and "Reset".

use super::{App, Edit, Edits, Message, kind_name, labelled};
use crate::compat::{Report, Status};
use crate::devices::{Device, Direction, Endpoint, Kind};
use crate::fl;
use crate::rules::{self, FormFactor, Renames};
use cosmic::iced::{Alignment, Length};
use cosmic::prelude::*;
use cosmic::widget::{self, settings};

impl App {
    pub(super) fn device_list<'a>(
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

pub(super) fn empty_page(kind: Kind) -> String {
    match kind {
        Kind::Bluetooth => fl!("empty-bluetooth"),
        Kind::Usb => fl!("empty-usb"),
        Kind::Hdmi => fl!("empty-hdmi"),
        Kind::Internal => fl!("empty-internal"),
    }
}
