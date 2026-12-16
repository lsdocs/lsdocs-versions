//! The plugin's settings, the version request that replaces them, and the
//! checks on the version and its aliases (each becomes a folder).

use lsdocs_plugin_sdk::Setup;
use lsdocs_plugin_sdk::config;
use lsdocs_plugin_sdk::protocol::{ProjectInfo, VersionRequest};
use serde::Deserialize;

/// `.config/lsdocs/<name>/settings.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Names that point at this version (`latest`): a folder of redirect
    /// pages each.
    pub aliases: Vec<String>,
    /// Whether the site root leads to this version.
    pub default: bool,
    /// The version's label for readers (default: the version).
    pub title: Option<String>,
}

/// `settings`, with each value the version request carries in its place.
pub fn effective(settings: Settings, request: Option<&VersionRequest>) -> Settings {
    let Some(request) = request else {
        return settings;
    };
    Settings {
        aliases: request.aliases.clone().unwrap_or(settings.aliases),
        default: request.default.unwrap_or(settings.default),
        title: request.title.clone().or(settings.title),
    }
}

/// The settings in effect for the session: those read, under the
/// version request.
pub fn from_setup(setup: &Setup) -> Result<Settings, String> {
    let file = config::recommended(&setup.params.config, "settings.toml");
    resolve(&setup.settings, &setup.params.project, &file)
}

/// The settings `settings` (as read from `file`) under the project's
/// version request.
pub fn resolve(
    settings: &serde_json::Value,
    project: &ProjectInfo,
    file: &str,
) -> Result<Settings, String> {
    let settings = config::parse::<Settings>(settings, file)?;
    Ok(effective(settings, project.versioning.as_ref()))
}

/// Why `value` cannot be one folder name, if it cannot.
fn segment_problem(value: &str) -> Option<&'static str> {
    if value.is_empty() {
        Some("is empty")
    } else if value == "." || value == ".." {
        Some("is `.` or `..`")
    } else if value.contains(['/', '\\', ':']) {
        Some("contains `/`, `\\` or `:`")
    } else if value.chars().any(char::is_control) {
        Some("contains a control character")
    } else if value.contains(['#', '?', '%']) || value.chars().any(char::is_whitespace) {
        // They would break the URLs of the redirect pages and the picker.
        Some("contains `#`, `?`, `%` or whitespace, which URLs would need encoded")
    } else {
        None
    }
}

/// The project's version (`[project] version`), checked as one folder
/// name: it is this plugin's output prefix.
pub fn version(setup: &Setup) -> Result<String, String> {
    version_of(&setup.params.project)
}

/// [`version`], from the project info.
pub fn version_of(project: &ProjectInfo) -> Result<String, String> {
    let Some(version) = &project.version else {
        return Err(
            "the versions plugin needs `[project] version` (or `lsdocs build version VERSION`)"
                .into(),
        );
    };
    match segment_problem(version) {
        Some(problem) => Err(format!(
            "`[project] version` (`{version}`) {problem}: it must be one folder name"
        )),
        None => Ok(version.clone()),
    }
}

/// Checks that each alias is one folder name, and none is the version.
pub fn check_aliases(version: &str, aliases: &[String]) -> Result<(), String> {
    for alias in aliases {
        if let Some(problem) = segment_problem(alias) {
            return Err(format!(
                "the alias `{alias}` {problem}: it must be one folder name"
            ));
        }
        if alias == version {
            return Err(format!("the alias `{alias}` is the version itself"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lsdocs_plugin_sdk::Setup;
    use lsdocs_plugin_sdk::protocol::{InitializeParams, VersionRequest};
    use serde_json::json;

    use super::*;

    fn setup(version: Option<&str>) -> Setup {
        let mut params = InitializeParams::default();
        params.project.version = version.map(Into::into);
        Setup::with_settings(params, serde_json::Value::Null)
    }

    #[test]
    fn bad_versions_are_rejected_naming_the_setting() {
        for bad in [
            None,
            Some(""),
            Some("."),
            Some(".."),
            Some("1/2"),
            Some("a\\b"),
            Some("c:"),
            Some("2.1 beta"),
            Some("rc#1"),
            Some("a?b"),
            Some("50%"),
        ] {
            let err = version(&setup(bad)).unwrap_err();
            assert!(err.contains("[project] version"), "{bad:?}: {err}");
        }
    }

    #[test]
    fn good_versions_are_accepted() {
        for good in ["2.1", "v2.1.0-rc.1"] {
            assert_eq!(version(&setup(Some(good))).unwrap(), good);
        }
    }

    #[test]
    fn aliases_are_single_segments_other_than_the_version() {
        assert!(check_aliases("2.1", &["latest".into()]).is_ok());
        assert!(check_aliases("2.1", &["2.1".into()]).is_err());
        assert!(check_aliases("2.1", &["a/b".into()]).is_err());
        assert!(check_aliases("2.1", &["..".into()]).is_err());
        assert!(check_aliases("2.1", &["rc#1".into()]).is_err());
        assert!(check_aliases("2.1", &["next beta".into()]).is_err());
    }

    #[test]
    fn a_request_replaces_what_it_carries() {
        let settings = Settings {
            aliases: vec!["old".into()],
            default: false,
            title: Some("T".into()),
        };
        let request = VersionRequest {
            aliases: Some(vec!["latest".into()]),
            ..VersionRequest::default()
        };
        let got = effective(settings.clone(), Some(&request));
        assert_eq!(got.aliases, ["latest"]);
        assert_eq!(got.title.as_deref(), Some("T"));
        assert!(!got.default);
        assert_eq!(effective(settings.clone(), None), settings);
        let request = VersionRequest {
            default: Some(true),
            title: Some("Two".into()),
            ..VersionRequest::default()
        };
        let got = effective(settings, Some(&request));
        assert_eq!(got.aliases, ["old"]);
        assert!(got.default);
        assert_eq!(got.title.as_deref(), Some("Two"));
    }

    #[test]
    fn from_setup_reads_settings_and_the_request() {
        let mut s = setup(Some("2.1"));
        s.settings = json!({"aliases": ["old"], "title": "T"});
        s.params.project.versioning = Some(VersionRequest {
            aliases: Some(vec!["latest".into()]),
            ..VersionRequest::default()
        });
        let got = from_setup(&s).unwrap();
        assert_eq!(got.aliases, ["latest"]);
        assert_eq!(got.title.as_deref(), Some("T"));
    }
}
