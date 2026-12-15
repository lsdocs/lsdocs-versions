//! The `versions` plugin: versioned docs, in the manner of mike.
//!
//! Each version is built into its own folder of a shared output folder:
//! the plugin declares the project's version as its output prefix, so
//! `lsdocs build version 2.1` writes the site to `<output>/2.1/`. Next to
//! the version folders it keeps `versions.json` (mike's format), a folder
//! of redirect pages per alias (`latest/`), and, for the default version,
//! a root `index.html` redirecting to it. Other plugins (a theme's version
//! picker) read the `versions` collection.

use lsdocs_plugin_sdk::hooks::{Hook, Priority};
use lsdocs_plugin_sdk::protocol::Stage;
use lsdocs_plugin_sdk::{Plugin, config};

pub mod list;
pub mod settings;

/// The plugin.
pub fn plugin() -> Plugin {
    Plugin::new("versions", env!("CARGO_PKG_VERSION"))
        .cacheable()
        .settings(config::settings_toml_as::<settings::Settings>)
        .output_prefix(|setup| {
            let version = settings::version(setup)?;
            settings::check_aliases(&version, &settings::from_setup(setup)?.aliases)?;
            Ok(Some(version))
        })
        .hook(
            Hook::project("collect", Stage::Generate)
                .priority(Priority::FIRST)
                .writes(&list::VERSIONS),
            list::Collect,
        )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    use lsdocs_plugin_sdk::protocol::{ConfigInfo, InitializeParams, VersionRequest};

    /// A project at a fresh directory, version `version`, with
    /// `settings` (TOML) in `.config/lsdocs/versions/settings.toml`.
    fn params(tag: &str, version: &str, settings: Option<&str>) -> InitializeParams {
        let root =
            std::env::temp_dir().join(format!("lsdocs-versions-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join(".config");
        if let Some(settings) = settings {
            std::fs::create_dir_all(dir.join("lsdocs/versions")).unwrap();
            std::fs::write(dir.join("lsdocs/versions/settings.toml"), settings).unwrap();
        }
        let mut params = InitializeParams::default();
        params.project.version = Some(version.into());
        params.config = ConfigInfo {
            dir: dir.to_string_lossy().into_owned(),
            name: "versions".into(),
        };
        params
    }

    #[test]
    fn declares_the_version_as_its_prefix() {
        let plugin = plugin();
        let setup = plugin.setup(&params("prefix", "2.1", None)).unwrap();
        assert_eq!(
            plugin.capabilities_for(&setup).output_prefix.as_deref(),
            Some("2.1")
        );
    }

    #[test]
    fn unknown_settings_fail_naming_the_file() {
        let err = plugin()
            .setup(&params("unknown", "2.1", Some("alias = [\"x\"]\n")))
            .unwrap_err();
        assert!(err.contains("settings.toml"), "{err}");
    }

    #[test]
    fn checks_the_effective_aliases() {
        let mut p = params("aliases", "2.1", Some("aliases = [\"ok\"]\n"));
        assert!(plugin().setup(&p).is_ok());
        p.project.versioning = Some(VersionRequest {
            aliases: Some(vec!["2.1".into()]),
            ..VersionRequest::default()
        });
        let err = plugin().setup(&p).unwrap_err();
        assert!(err.contains("2.1"), "{err}");
    }
}
