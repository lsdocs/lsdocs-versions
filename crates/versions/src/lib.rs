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
use lsdocs_plugin_sdk::{FILES, PAGES, Plugin, config};

pub mod list;
pub mod outside;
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
        .hook(
            // The version folders are a website's.
            Hook::project("files", Stage::Index)
                .formats(&["html"])
                .reads(&PAGES)
                .writes(&FILES),
            outside::Files,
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
    fn declares_collect_first_and_files_after_render() {
        let plugin = plugin();
        let setup = plugin.setup(&params("hooks", "2.1", None)).unwrap();
        let hooks = serde_json::to_value(plugin.capabilities_for(&setup).hooks).unwrap();
        let ids: Vec<_> = hooks
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["id"].clone())
            .collect();
        assert_eq!(
            ids,
            [serde_json::json!("collect"), serde_json::json!("files")]
        );
        assert_eq!(hooks[0]["stage"], "generate");
        assert_eq!(hooks[0]["priority"], 100);
        assert_eq!(hooks[1]["stage"], "index");
        assert_eq!(hooks[1]["formats"], serde_json::json!(["html"]));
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
