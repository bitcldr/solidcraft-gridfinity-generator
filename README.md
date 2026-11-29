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
