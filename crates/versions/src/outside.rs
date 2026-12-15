//! The files next to the version folders: `versions.json`, a folder of
//! redirect pages per alias, and the default version's `index.html`.

use std::path::Path;

use lsdocs_plugin_sdk::hooks::{ProjectOutput, RunProject};
use lsdocs_plugin_sdk::protocol::{Diagnostic, FileContent, FileEntry, Severity};
use lsdocs_plugin_sdk::{Context, FILES, PAGES, PluginError, PluginResult};

use crate::list::{Built, LIST, built, to_json};

/// `text` escaped for an HTML attribute or text.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A page that sends the reader to `target` (a URL relative to it).
pub fn redirect_page(target: &str) -> String {
    let target = escape(target);
    format!(
        "<!DOCTYPE html>\n\
         <html>\n\
         <head>\n\
         <meta charset=\"utf-8\">\n\
         <title>Redirecting</title>\n\
         <link rel=\"canonical\" href=\"{target}\">\n\
         <meta http-equiv=\"refresh\" content=\"0; url={target}\">\n\
         </head>\n\
         <body>\n\
         <p>Redirecting to <a href=\"{target}\">{target}</a>.</p>\n\
         </body>\n\
         </html>\n"
    )
}

/// The URL from `alias_path` (`<alias>/<path>`) to the same page of
/// `version` (`<version>/<path>`).
pub fn alias_target(alias_path: &str, version: &str) -> String {
    let rest = alias_path.split_once('/').map_or("", |(_, rest)| rest);
    let up = "../".repeat(alias_path.matches('/').count());
    format!("{up}{version}/{rest}")
}

/// Removes what is at `dir`, an alias folder this plugin writes again: a
/// symlink (mike's alias) is unlinked, never followed; a folder is
/// deleted; nothing there is fine.
pub fn remove_alias_dir(dir: &Path) -> std::io::Result<()> {
    let meta = match std::fs::symlink_metadata(dir) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if meta.is_dir() {
        std::fs::remove_dir_all(dir)
    } else {
        // A symlink (to a folder or not) or a file. A symlink to a folder
        // on Windows is removed as a directory.
        std::fs::remove_file(dir).or_else(|_| std::fs::remove_dir(dir))
    }
}

/// The files `built` writes next to the version folders, for a build of
/// `pages` (paths relative to the version folder), and a note when some
/// pages get no alias page.
pub fn files_for(
    built: &Built,
    pages: &[String],
) -> Result<(Vec<FileEntry>, Vec<Diagnostic>), String> {
    let aliases = &built.settings.aliases;
    for alias in aliases {
        if built.list.iter().any(|e| e.version == *alias) {
            return Err(format!(
                "the alias `{alias}` is the folder of another version"
            ));
        }
    }
    let mut files = vec![FileEntry::outside(
        LIST,
        FileContent::Bytes(to_json(&built.list).into_bytes()),
    )];
    let mut diagnostics = Vec::new();
    for alias in aliases {
        for page in pages.iter().filter(|p| p.ends_with(".html")) {
            let path = format!("{alias}/{page}");
            let page = redirect_page(&alias_target(&path, &built.version));
            files.push(FileEntry::outside(
                path,
                FileContent::Bytes(page.into_bytes()),
            ));
        }
    }
    if !aliases.is_empty() && pages.iter().any(|p| !p.ends_with(".html")) {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            message: "aliases only get redirect pages for HTML pages; other pages are only \
                      in the version's folder"
                .into(),
            code: Some("alias-html-only".into()),
            ..Diagnostic::default()
        });
    }
    if built.settings.default {
        let target = format!("{}/index.html", built.version);
        files.push(FileEntry::outside(
            "index.html",
            FileContent::Bytes(redirect_page(&target).into_bytes()),
        ));
    }
    Ok((files, diagnostics))
}

/// The `files` hook: writes the files next to the version folders, after
/// removing the alias folders it writes again.
pub(crate) struct Files;

impl RunProject for Files {
    async fn run(&self, out: &mut ProjectOutput, ctx: &Context) -> PluginResult<()> {
        let mut dependency = None;
        let built = built(ctx, |path| dependency = Some(path))?;
        if let Some(path) = dependency {
            out.depends_on(path);
        }
        let pages: Vec<String> = ctx
            .entries(&PAGES)?
            .iter()
            .map(|e| e.value.path.clone())
            .collect();
        let (files, diagnostics) = files_for(&built, &pages).map_err(PluginError::new)?;
        for alias in &built.settings.aliases {
            let dir = built.outer.join(alias);
            remove_alias_dir(&dir).map_err(|e| {
                PluginError::new(format!(
                    "cannot remove the alias folder {}: {e}",
                    dir.display()
                ))
            })?;
        }
        for diagnostic in diagnostics {
            out.diagnostic(diagnostic);
        }
        for file in files {
            out.add(&FILES, file)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use lsdocs_plugin_sdk::protocol::{FileBase, FileContent, Severity};

    use super::*;
    use crate::list::{Built, VersionEntry};
    use crate::settings::Settings;

    fn built(aliases: &[&str], default: bool, others: &[&str]) -> Built {
        let aliases: Vec<String> = aliases.iter().map(|a| (*a).to_owned()).collect();
        let mut list: Vec<VersionEntry> = others
            .iter()
            .map(|v| VersionEntry {
                version: (*v).into(),
                title: (*v).into(),
                aliases: Vec::new(),
                rest: Default::default(),
            })
            .collect();
        list = crate::list::update(list, "2.1", "2.1", &aliases);
        Built {
            version: "2.1".into(),
            settings: Settings {
                aliases,
                default,
                title: None,
            },
            title: "2.1".into(),
            outer: std::path::PathBuf::new(),
            list,
        }
    }

    fn text(content: &FileContent) -> String {
        match content {
            FileContent::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
            FileContent::Stash(p) => panic!("stash {p}"),
        }
    }

    #[test]
    fn alias_targets_climb_to_the_version() {
        assert_eq!(
            alias_target("latest/index.html", "2.1"),
            "../2.1/index.html"
        );
        assert_eq!(
            alias_target("latest/guide/a.html", "2.1"),
            "../../2.1/guide/a.html"
        );
    }

    #[test]
    fn redirect_pages_escape_the_target() {
        let page = redirect_page("a\"b<c>.html");
        assert!(page.contains("a&quot;b&lt;c&gt;.html"), "{page}");
        assert!(!page.contains("a\"b"), "{page}");
        assert!(page.contains("http-equiv=\"refresh\""), "{page}");
        assert!(page.contains("rel=\"canonical\""), "{page}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_alias_is_unlinked_not_followed() {
        let root =
            std::env::temp_dir().join(format!("lsdocs-versions-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("2.1")).unwrap();
        std::fs::write(root.join("2.1/index.html"), "kept").unwrap();
        std::os::unix::fs::symlink(root.join("2.1"), root.join("latest")).unwrap();
        remove_alias_dir(&root.join("latest")).unwrap();
        assert!(std::fs::symlink_metadata(root.join("latest")).is_err());
        assert_eq!(
            std::fs::read_to_string(root.join("2.1/index.html")).unwrap(),
            "kept"
        );
        std::fs::create_dir_all(root.join("stable/x")).unwrap();
        std::fs::write(root.join("stable/x/a.html"), "old").unwrap();
        remove_alias_dir(&root.join("stable")).unwrap();
        assert!(!root.join("stable").exists());
        remove_alias_dir(&root.join("nothing")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn writes_the_list_aliases_and_default() {
        let pages = ["index.html", "guide/a.html", "x.pdf"].map(String::from);
        let (files, diagnostics) = files_for(&built(&["latest"], true, &["2.0"]), &pages).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "versions.json",
                "latest/index.html",
                "latest/guide/a.html",
                "index.html"
            ]
        );
        assert!(files.iter().all(|f| f.base == Some(FileBase::Outside)));
        let list: serde_json::Value = serde_json::from_str(&text(&files[0].content)).unwrap();
        assert_eq!(list[0]["version"], "2.1");
        assert_eq!(list[1]["version"], "2.0");
        assert!(text(&files[2].content).contains("../../2.1/guide/a.html"));
        assert!(text(&files[3].content).contains("2.1/index.html"));
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].severity, Severity::Info);
        assert_eq!(diagnostics[0].code.as_deref(), Some("alias-html-only"));
    }

    #[test]
    fn without_aliases_or_default_only_the_list() {
        let pages = ["index.html", "x.pdf"].map(String::from);
        let (files, diagnostics) = files_for(&built(&[], false, &[]), &pages).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["versions.json"]);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn an_alias_naming_another_version_is_an_error() {
        let err = files_for(&built(&["2.0"], false, &["2.0"]), &[]).unwrap_err();
        assert!(err.contains("2.0"), "{err}");
    }
}
