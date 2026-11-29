# Gridfinity Generator for SolidCraft

A SolidCraft plugin that makes parametric Gridfinity bins and baseplates. It is a port of the
[Fusion 360 Gridfinity Generator](https://github.com/Le0Michine/FusionGridfinityGenerator) add-in.

The work follows the plan in `docs/plans/20261128-solidcraft-gridfinity-plugin.md`.

## Build and test

You need Rust with the `wasm32-unknown-unknown` target, `wasm-tools` and `solidcraft-cli`.

```sh
tools/build.sh
solidcraft-cli plugin check gridfinity
solidcraft-cli plugin test gridfinity
```

## Install

Build the package, then install it in SolidCraft.

```sh
tools/package.sh
```

1. In SolidCraft, open Preferences › Plugins and choose Install plugin….
2. Pick `gridfinity.zip`.
3. Click Install.

The Model tab then has a Gridfinity Generator group with two buttons, Bin and Baseplate. To update the plugin, run `tools/package.sh` again and install the new zip.

The entry icons in `gridfinity/icons/` come from `tools/make_icons.py`. After you change the script, run `python3 tools/make_icons.py`.
