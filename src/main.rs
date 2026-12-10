// SPDX-License-Identifier: GPL-3.0-only

mod app;
mod compat;
mod devices;
mod i18n;
mod import;
mod rules;
mod system;

fn main() -> cosmic::iced::Result {
    let requested_languages = i18n_embed::DesktopLanguageRequester::requested_languages();
    i18n::init(&requested_languages);

    let settings = cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(1000.0, 600.0))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(360.0)
                .min_height(240.0),
        );

    cosmic::app::run::<app::App>(settings, ())
}

#[cfg(test)]
mod tests {
    use cosmic::Application;

    const DESKTOP: &str = include_str!("../res/co.scopa.AudioRenamer.desktop");
    const METAINFO: &str = include_str!("../res/co.scopa.AudioRenamer.metainfo.xml");

    fn desktop_value(key: &str) -> Option<&'static str> {
        DESKTOP
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
    }

    #[test]
    fn the_desktop_file_launches_the_binary_with_the_app_icon() {
        assert_eq!(desktop_value("Exec"), Some(env!("CARGO_PKG_NAME")));
        assert_eq!(desktop_value("Icon"), Some(crate::app::App::APP_ID));
    }

    #[test]
    fn the_debian_package_ships_the_binary_and_every_install_file() {
        let manifest = include_str!("../Cargo.toml");
        let app_id = crate::app::App::APP_ID;
        let expected = [
            format!("target/release/{}", env!("CARGO_PKG_NAME")),
            format!("res/{app_id}.desktop"),
            format!("res/icons/hicolor/scalable/apps/{app_id}.svg"),
            format!("res/{app_id}.metainfo.xml"),
        ];
        for source in &expected {
            assert!(
                manifest.contains(&format!("[\"{source}\"")),
                "{source} missing from [package.metadata.deb] assets"
            );
        }
        for source in expected.iter().skip(1) {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(source);
            assert!(path.exists(), "{}", path.display());
        }
    }

    #[test]
    fn the_metadata_describe_this_app_and_its_binary() {
        let app_id = crate::app::App::APP_ID;
        assert!(METAINFO.contains(&format!("<id>{app_id}</id>")));
        assert!(METAINFO.contains(&format!("{app_id}.desktop</launchable>")));
        assert!(METAINFO.contains(&format!("<binary>{}</binary>", env!("CARGO_PKG_NAME"))));
        assert!(METAINFO.contains(&format!(
            "<project_license>{}</project_license>",
            env!("CARGO_PKG_LICENSE")
        )));
        let icon = format!(
            "{}/res/icons/hicolor/scalable/apps/{app_id}.svg",
            env!("CARGO_MANIFEST_DIR")
        );
        assert!(std::path::Path::new(&icon).exists(), "{icon}");
    }
}
