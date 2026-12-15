//! `versions.json` (mike's format) and the `versions` collection.

use std::path::{Path, PathBuf};

use lsdocs_plugin_sdk::hooks::{Collection, ProjectOutput, RunProject};
use lsdocs_plugin_sdk::{Context, PluginError, PluginResult, Shape};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::settings;

/// The list's file name, next to the version folders.
pub const LIST: &str = "versions.json";

/// One version in `versions.json`, mike's format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionEntry {
    /// The version, its folder's name.
    pub version: String,
    /// Its label for readers.
    #[serde(default)]
    pub title: String,
    /// Names that point at it.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Anything else the entry holds (mike's `properties`), kept as found.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

/// Reads the list at `path`: none if the file is missing. A file that
/// cannot be read, or is not a list of objects with a string `version`,
/// is an error naming it.
pub fn read_list(path: &Path) -> Result<Vec<VersionEntry>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "{} is not a list of versions (`[{{\"version\": ...}}]`): {e}",
            path.display()
        )
    })
}

/// `list` as written to `versions.json`: pretty JSON, ending in a newline.
pub fn to_json(list: &[VersionEntry]) -> String {
    let mut text = serde_json::to_string_pretty(list).unwrap_or_else(|_| "[]".into());
    text.push('\n');
    text
}

/// `list` after building `version`: its entry updated in place (title,
/// aliases), or inserted first; each of `aliases` taken off every other
/// entry.
pub fn update(
    mut list: Vec<VersionEntry>,
    version: &str,
    title: &str,
    aliases: &[String],
) -> Vec<VersionEntry> {
    for entry in &mut list {
        if entry.version != version {
            entry.aliases.retain(|a| !aliases.contains(a));
        }
    }
    match list.iter_mut().find(|e| e.version == version) {
        Some(entry) => {
            entry.title = title.to_owned();
            entry.aliases = aliases.to_vec();
        }
        None => list.insert(
            0,
            VersionEntry {
                version: version.to_owned(),
                title: title.to_owned(),
                aliases: aliases.to_vec(),
                rest: Map::new(),
            },
        ),
    }
    list
}

/// Checks that no alias of `version` is the folder of another version in
/// `list`.
pub fn check_alias_folders(
    list: &[VersionEntry],
    version: &str,
    aliases: &[String],
) -> Result<(), String> {
    for alias in aliases {
        if list
            .iter()
            .any(|e| e.version == *alias && e.version != version)
        {
            return Err(format!(
                "the alias `{alias}` is the folder of another version"
            ));
        }
    }
    Ok(())
}

/// The folder (absolute) that the version folders sit in: the output
/// directory, under the segments of the output prefix before this
/// plugin's own (`version`).
pub fn outer_dir(ctx: &Context, version: &str) -> PathBuf {
    let project = ctx.project();
    let output_dir = PathBuf::from(project.output_dir.as_deref().unwrap_or("."));
    outer_of(&output_dir, ctx.output_prefix().as_deref(), version)
}

/// [`outer_dir`] for an output directory and a whole output prefix.
pub fn outer_of(output_dir: &Path, prefix: Option<&str>, version: &str) -> PathBuf {
    let segments: Vec<&str> = prefix.unwrap_or_default().split('/').collect();
    let mut dir = output_dir.to_path_buf();
    if let Some(at) = segments.iter().rposition(|s| *s == version) {
        for segment in &segments[..at] {
            dir.push(segment);
        }
    }
    dir
}

/// The `versions` collection: one entry, for the version being built.
pub const VERSIONS: Collection<VersionsInfo> = Collection::new("versions");

/// The `versions` entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct VersionsInfo {
    /// The version being built.
    pub version: String,
    /// Its label for readers.
    pub title: String,
    /// Names that point at it.
    pub aliases: Vec<String>,
    /// The URL of `versions.json`, relative to the build's root folder.
    pub list: String,
    /// Every version, as the list will be after this build.
    pub versions: Vec<ListedVersion>,
}

/// A version in [`VersionsInfo::versions`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Shape)]
pub struct ListedVersion {
    /// The version, its folder's name.
    pub version: String,
    /// Its label for readers.
    pub title: String,
    /// Names that point at it.
    pub aliases: Vec<String>,
}

/// What this build makes of the list: the version, the settings in
/// effect, and the list after it. Notes the list file as a dependency.
pub struct Built {
    /// The version being built.
    pub version: String,
    /// The settings in effect (under the version request).
    pub settings: settings::Settings,
    /// The version's label (its title setting, or the version).
    pub title: String,
    /// The folder the version folders sit in.
    pub outer: PathBuf,
    /// The list after this build.
    pub list: Vec<VersionEntry>,
}

/// Reads the list next to this build's folder and applies this build.
pub fn built(ctx: &Context, depends_on: impl FnOnce(String)) -> PluginResult<Built> {
    let version = settings::version_of(ctx.project()).map_err(PluginError::new)?;
    let settings = settings::resolve(ctx.settings(), ctx.project(), "settings.toml")
        .map_err(PluginError::new)?;
    let outer = outer_dir(ctx, &version);
    let path = outer.join(LIST);
    depends_on(path.to_string_lossy().replace('\\', "/"));
    let title = settings.title.clone().unwrap_or_else(|| version.clone());
    let list = update(
        read_list(&path).map_err(PluginError::new)?,
        &version,
        &title,
        &settings.aliases,
    );
    check_alias_folders(&list, &version, &settings.aliases).map_err(PluginError::new)?;
    Ok(Built {
        version,
        settings,
        title,
        outer,
        list,
    })
}

/// The `collect` hook: writes the `versions` collection.
pub(crate) struct Collect;

impl RunProject for Collect {
    async fn run(&self, out: &mut ProjectOutput, ctx: &Context) -> PluginResult<()> {
        let mut dependency = None;
        let built = built(ctx, |path| dependency = Some(path))?;
        if let Some(path) = dependency {
            out.depends_on(path);
        }
        out.add(
            &VERSIONS,
            VersionsInfo {
                version: built.version,
                title: built.title,
                aliases: built.settings.aliases,
                list: format!("../{LIST}"),
                versions: built
                    .list
                    .into_iter()
                    .map(|e| ListedVersion {
                        version: e.version,
                        title: e.title,
                        aliases: e.aliases,
                    })
                    .collect(),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::PathBuf;

    use lsdocs_plugin_sdk::protocol::{ConfigInfo, InitializeParams};
    use lsdocs_plugin_sdk::testing;
    use serde_json::json;

    use super::*;

    fn entry(version: &str, aliases: &[&str]) -> VersionEntry {
        VersionEntry {
            version: version.into(),
            title: version.into(),
            aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
            rest: serde_json::Map::new(),
        }
    }

    fn versions(list: &[VersionEntry]) -> Vec<(&str, Vec<&str>)> {
        list.iter()
            .map(|e| {
                (
                    e.version.as_str(),
                    e.aliases.iter().map(String::as_str).collect(),
                )
            })
            .collect()
    }

    fn dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lsdocs-versions-list-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_version_goes_first() {
        let list = update(vec![entry("2.0", &[])], "2.1", "2.1", &[]);
        assert_eq!(versions(&list), [("2.1", vec![]), ("2.0", vec![])]);
    }

    #[test]
    fn a_rebuilt_version_keeps_its_place() {
        let list = vec![entry("2.1", &[]), entry("2.0", &[])];
        let list = update(list, "2.0", "Two", &["old".into()]);
        assert_eq!(versions(&list), [("2.1", vec![]), ("2.0", vec!["old"])]);
        assert_eq!(list[1].title, "Two");
    }

    #[test]
    fn an_alias_moves() {
        let list = vec![entry("2.1", &["latest", "stable"]), entry("2.0", &[])];
        let list = update(list, "2.2", "2.2", &["latest".into()]);
        assert_eq!(
            versions(&list),
            [
                ("2.2", vec!["latest"]),
                ("2.1", vec!["stable"]),
                ("2.0", vec![])
            ]
        );
    }

    #[test]
    fn a_missing_list_is_empty() {
        assert!(
            read_list(&dir("missing").join("versions.json"))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_bad_list_is_an_error_naming_the_file() {
        let path = dir("bad").join("versions.json");
        for bad in [
            "{",
            r#"{"a":1}"#,
            r#"[{"title":"x"}]"#,
            r#"[{"version":1}]"#,
        ] {
            std::fs::write(&path, bad).unwrap();
            let err = read_list(&path).unwrap_err();
            assert!(err.contains("versions.json"), "{bad}: {err}");
        }
    }

    #[test]
    fn extra_fields_survive() {
        let path = dir("extra").join("versions.json");
        let text = r#"[{"version":"1","title":"1","aliases":[],"properties":{"x":1}}]"#;
        std::fs::write(&path, text).unwrap();
        let list = read_list(&path).unwrap();
        assert_eq!(list[0].rest.get("properties"), Some(&json!({"x": 1})));
        let list = update(list, "2", "2", &[]);
        let written: serde_json::Value = serde_json::from_str(&to_json(&list)).unwrap();
        assert_eq!(
            written,
            json!([
                {"version": "2", "title": "2", "aliases": []},
                {"version": "1", "title": "1", "aliases": [], "properties": {"x": 1}},
            ])
        );
    }

    #[test]
    fn the_outer_dir_is_where_this_plugins_folder_sits() {
        let out = PathBuf::from("/site");
        assert_eq!(outer_of(&out, Some("fr/2.1"), "2.1"), out.join("fr"));
        assert_eq!(outer_of(&out, Some("2.1/fr"), "2.1"), out);
        assert_eq!(outer_of(&out, Some("2.1"), "2.1"), out);
        assert_eq!(outer_of(&out, None, "2.1"), out);
    }

    #[test]
    fn an_alias_may_not_name_another_version() {
        let list = vec![entry("2.1", &[]), entry("2.0", &[])];
        assert!(check_alias_folders(&list, "2.1", &["2.0".into()]).is_err());
        assert!(check_alias_folders(&list, "2.1", &["latest".into()]).is_ok());
    }

    #[tokio::test]
    async fn the_collection_lists_this_version_first() {
        let out = dir("collect");
        std::fs::write(
            out.join("versions.json"),
            r#"[{"version":"2.0","title":"Two","aliases":["latest"]}]"#,
        )
        .unwrap();
        let plugin = crate::plugin();
        let mut params = InitializeParams::default();
        params.project.version = Some("2.1".into());
        params.project.output_dir = Some(out.to_string_lossy().into_owned());
        params.project.versioning = Some(lsdocs_plugin_sdk::protocol::VersionRequest {
            aliases: Some(vec!["latest".into()]),
            ..Default::default()
        });
        params.config = ConfigInfo {
            dir: out.join(".config").to_string_lossy().into_owned(),
            name: "versions".into(),
        };
        let setup = testing::setup(&plugin, params);
        let run = testing::run(&plugin, &testing::context(&setup), Vec::new())
            .await
            .unwrap();
        let entries = run.entries("versions");
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(
            entries[0].value,
            json!({
                "version": "2.1",
                "title": "2.1",
                "aliases": ["latest"],
                "list": "../versions.json",
                "versions": [
                    {"version": "2.1", "title": "2.1", "aliases": ["latest"]},
                    {"version": "2.0", "title": "Two", "aliases": []},
                ],
            })
        );
    }
}
