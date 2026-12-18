# lsdocs-versions

First-party plugin for versioned docs: each version in its own folder, with a version list and aliases beside them. A plugin of [lsdocs](https://lsdocs.github.io), the documentation processor: what it does and its settings are in [Built-in plugins](https://lsdocs.github.io/plugins/#versions).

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

Source: https://github.com/lsdocs/lsdocs-versions. License: Apache-2.0 OR MIT.
