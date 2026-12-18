# lsdocs-versions

The `versions` plugin for [lsdocs](https://github.com/lsdocs/lsdocs):
versioned docs, in the manner of mkdocs' mike plugin.

Each version is built into its own folder of a shared output folder
(`site/2.1/`, `site/2.0/`). Next to them the plugin keeps
`versions.json` (mike's format, so mike-aware themes and tools read it),
a folder of redirect pages per alias (`site/latest/`), and, for the
default version, `site/index.html` redirecting to it.

## Usage

Add the plugin to `lsdocs.toml`:

```toml
[[plugins]]
name = "versions"
builtin = "versions"
```

Then build each version into the shared output folder:

```sh
lsdocs build version 2.1 --alias latest --default
lsdocs build version 2.0
```

`lsdocs build version VERSION` sets `[project] version` and sends a
version request (`--alias`, `--default`, `--title`) to every plugin; this
one reads it. A plain `lsdocs build` with `[project] version` set works
too, using the settings in `.config/lsdocs/versions/settings.toml`:

```toml
aliases = ["latest"]   # a folder of redirect pages each
default = true         # the site root redirects to this version
title = "2.1 (stable)" # the label in version pickers (default: the version)
```

A value given on the command line replaces the setting's.

The build of `2.1` writes:

| Path | What |
|---|---|
| `2.1/` | The site. |
| `versions.json` | Every version built into this output folder, a new version first (mike's format; a rebuilt version keeps its place, extra fields such as mike's `properties` are kept). |
| `latest/` | For each alias, a redirect page per HTML page, to the same page of `2.1/`. Rewritten on every build that has the alias: an earlier folder (or mike's symlink) there is removed first. A rebuild keeps the version's aliases; taking one away is a hand edit to `versions.json`. |
| `index.html` | With `default`, a redirect to `2.1/index.html`. A rebuild of the version this file redirects to keeps it. |

Other plugins read the `versions` collection: one entry
`{version, title, aliases, list, versions}`, where `list` is the URL of
`versions.json` relative to the version folder (`../versions.json`) and
`versions` the list after this build.

The version and each alias must be one folder name (not empty, `.` or
`..`, without `/`, `\` or `:`); an alias may not name a version, a
version may not be another version's alias, and a version's folder may
not be a symlink (mike's alias).

## The executable

lsdocs has the plugin built in. The `lsdocs-versions` executable is the
same plugin on its own, for a version other than the one built into
lsdocs: install it with `cargo binstall lsdocs-versions`,
`pip install lsdocs-versions` or `npm install -g @lsdocs/versions`, then
use it in place of the built-in with

```toml
[[plugins]]
name = "versions"
command = ["lsdocs-versions", "run-plugin"]
```

It has no commands of its own; `--version` prints the plugin's version
and protocol version.

## Known limitations

- Aliases only get redirect pages for HTML pages: other files (a PDF
  build, say) are only in the version's folder (an info diagnostic says
  so). The files are not on disk yet when the plugin's `index` hook runs,
  so it cannot copy them.
- Versions are built one at a time, from whatever is checked out: the
  plugin does not read git (see TODO).
- No version is ever removed from `versions.json` or the output folder:
  edit the file and delete the folder by hand.

## TODO

- A git-aware command that builds versions from tags or branches and
  publishes them, as mike does.
