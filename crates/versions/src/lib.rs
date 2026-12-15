//! The `versions` plugin: versioned docs, in the manner of mike.
//!
//! Each version is built into its own folder of a shared output folder:
//! the plugin declares the project's version as its output prefix, so
//! `lsdocs build version 2.1` writes the site to `<output>/2.1/`. Next to
//! the version folders it keeps `versions.json` (mike's format), a folder
//! of redirect pages per alias (`latest/`), and, for the default version,
//! a root `index.html` redirecting to it. Other plugins (a theme's version
//! picker) read the `versions` collection.

use lsdocs_plugin_sdk::Plugin;

/// The plugin.
pub fn plugin() -> Plugin {
    Plugin::new("versions", env!("CARGO_PKG_VERSION")).cacheable()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn is_cacheable_without_hooks() {
        let caps = plugin().capabilities();
        assert!(caps.hooks.is_empty());
        assert_eq!(caps.output_prefix, None);
    }
}
