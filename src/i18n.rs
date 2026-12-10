// SPDX-License-Identifier: GPL-3.0-only

//! Translations: the `fl!()` macro reads the strings in `i18n/<language>/`.

use i18n_embed::{
    DefaultLocalizer, LanguageLoader, Localizer,
    fluent::{FluentLanguageLoader, fluent_language_loader},
    unic_langid::LanguageIdentifier,
};
use rust_embed::RustEmbed;
use std::sync::LazyLock;

/// Selects the translations matching the requested languages.
pub fn init(requested_languages: &[LanguageIdentifier]) {
    if let Err(why) = localizer().select(requested_languages) {
        eprintln!("error while loading fluent localizations: {why}");
    }
}

#[must_use]
pub fn localizer() -> Box<dyn Localizer> {
    Box::from(DefaultLocalizer::new(&*LANGUAGE_LOADER, &Localizations))
}

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();
    loader
        .load_fallback_language(&Localizations)
        .expect("Error while loading fallback language");
    loader
});

/// Returns the translated string for a message id of `i18n/`.
#[macro_export]
macro_rules! fl {
    ($message_id:literal) => {{
        i18n_embed_fl::fl!($crate::i18n::LANGUAGE_LOADER, $message_id)
    }};

    ($message_id:literal, $($args:expr),*) => {{
        i18n_embed_fl::fl!($crate::i18n::LANGUAGE_LOADER, $message_id, $($args), *)
    }};
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    const EN: &str = include_str!("../i18n/en/cosmic_ext_audio_renamer.ftl");
    const FR: &str = include_str!("../i18n/fr/cosmic_ext_audio_renamer.ftl");

    /// Message id → its variables (`{ $name }`).
    fn messages(ftl: &str) -> BTreeMap<&str, BTreeSet<&str>> {
        ftl.lines()
            .filter_map(|line| line.split_once(" = "))
            .map(|(id, text)| {
                let variables = text
                    .split("{ $")
                    .skip(1)
                    .filter_map(|rest| rest.split_once(" }").map(|(name, _)| name))
                    .collect();
                (id, variables)
            })
            .collect()
    }

    #[test]
    fn every_text_exists_in_english_and_french_with_the_same_variables() {
        let (en, fr) = (messages(EN), messages(FR));
        let only_en: Vec<_> = en.keys().filter(|id| !fr.contains_key(*id)).collect();
        let only_fr: Vec<_> = fr.keys().filter(|id| !en.contains_key(*id)).collect();
        assert!(only_en.is_empty(), "missing in French: {only_en:?}");
        assert!(only_fr.is_empty(), "missing in English: {only_fr:?}");
        for (id, variables) in &en {
            assert_eq!(variables, &fr[id], "variables of {id}");
        }
        assert!(en.len() > 80);
    }
}
