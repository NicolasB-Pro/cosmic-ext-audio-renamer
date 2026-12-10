// SPDX-License-Identifier: GPL-3.0-only

//! The page "Existing files": the rules files written by hand, what can be
//! imported from them, and whether they can be disabled.

use super::{App, Message, labelled};
use crate::fl;
use crate::import::{FileReport, RuleReport, RuleStatus, Unsupported};
use cosmic::iced::Length;
use cosmic::prelude::*;
use cosmic::widget::{self, settings};

impl App {
    pub(super) fn files_view(&self) -> Element<'_, Message> {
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

    /// "Import", only when the file has something new to import; "Imported" once done.
    pub(super) fn import_button<'a>(&self, report: &FileReport) -> Option<Element<'a, Message>> {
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
