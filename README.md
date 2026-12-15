# lsdocs-versions

The `versions` plugin for [lsdocs](https://github.com/lsdocs/lsdocs):
versioned docs, in the manner of mkdocs' mike plugin.

Each version is built into its own folder of a shared output folder
(`site/2.1/`, `site/2.0/`). Next to them the plugin keeps
`versions.json` (mike's format, so mike-aware themes and tools read it),
a folder of redirect pages per alias (`site/latest/`), and, for the
default version, `site/index.html` redirecting to it.

## Known limitations

## TODO
