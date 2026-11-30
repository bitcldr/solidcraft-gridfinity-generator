# Development

## Toolchain

The toolchain is pinned in `mise.toml` and `mise.lock`: Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python, `actionlint` and `shellcheck`. Install [mise](https://mise.jdx.dev), then run `mise install` in the repository. You also need `solidcraft-cli` 0.52.0, which comes with SolidCraft. The label cases need the Arial font.

## Build and test

```sh
mise run check      # everything CI runs, about 10 minutes
mise run package    # build, zip to dist/ and check the zip
mise run unit       # unit tests
mise run cases      # every plugin case on the real host
mise run scenarios  # runs that change parameters or run twice
mise tasks          # all the tasks
```

CI runs the same tasks on every push, with the toolchain from `mise.lock`.

The plugin cases in `gridfinity/tests/` come from the Fusion add-in's snapshots: `python3 tools/snapshot_cases.py --all` writes them again. The entry icons in `gridfinity/icons/` come from `tools/make_icons.py`.

## Release

1. Set `version` in `gridfinity/plugin.json`.
2. Commit, then tag the commit `v<version>`, for example `v0.2.0`.
3. Push the commit and the tag.

The tag starts the Release workflow, which publishes a release with `gridfinity-<version>.zip`. SolidCraft then offers the update to everyone who installed from the repository URL.

## The animations

The manual's GIFs are in `manual/assets/`, in a folder for each kind of part: `bin/` and `baseplate/`. Each GIF has a recipe at the same path in `manual/recipes/`, for example `manual/recipes/bin/lids.json` for `manual/assets/bin/lids.gif`. `tools/make_gifs.py` runs a recipe with `solidcraft-cli`, renders the frames with `solidcraft-cli snapshot` and joins them with `ffmpeg`. Its first lines describe the recipe format.

A script cannot open a plugin dialog, so the GIFs do not show the real one. Instead, `tools/settings_panel.py` draws a settings panel to the right of the model. The panel lists the fields that the recipe sets, under the dialog's sections and with the dialog's titles. In a GIF with one frame for each variant, the panel marks in orange the fields that changed since the frame before.

You need `ffmpeg` and ImageMagick (`magick`), and the Arial font for the labels and captions.

```sh
mise run gifs                                               # every GIF, about 2 minutes
python3 tools/make_gifs.py manual/recipes/bin/lids.json     # one GIF
```

If a change alters how the parts look, make the GIFs again. To add a GIF, add a recipe, make the GIF, and show it on a page with `![text](assets/<kind>/<name>.gif)`.
