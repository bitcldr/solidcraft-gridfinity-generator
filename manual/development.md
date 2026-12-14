# Development

## Toolchain

The toolchain is pinned in `mise.toml` and `mise.lock`: Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python, `actionlint` and `shellcheck`. Install [mise](https://mise.jdx.dev), then run `mise install` in the repository. Without mise, `rust-toolchain.toml` gives rustup the same Rust, with clippy and rustfmt. You also need `solidcraft-cli` 0.53.0, which comes with SolidCraft. The label cases need the Arial font.

## Build and test

```sh
mise run check      # everything CI runs, about 10 minutes
mise run clippy     # clippy on both targets, every warning an error
mise run package    # build, zip to dist/ and check the zip
mise run unit       # unit tests
mise run cases      # every plugin case on the real host
mise run scenarios  # runs that change parameters or run twice
mise tasks          # all the tasks
```

CI runs the same tasks on every push and pull request, with the toolchain from `mise.lock`. A pull request into `main` can merge only when the `clippy` and `test` jobs pass.

The plugin cases in `gridfinity-generator/tests/` come from the Fusion add-in's snapshots: `python3 tools/testing/snapshot_cases.py --all` writes them again. The entry icons in `gridfinity-generator/icons/` come from `tools/build/make_icons.py`.

A scenario's plugin step can give `fuel`, the limit on the plugin's work. The step then runs a copy of the package that asks for only that much. SolidCraft gives a design-changed listener 1,000,000 fuel. The `panel-listener-budget` scenario checks that the panel's refresh fits in it.

The scripts in `tools/` are grouped by use. `tools/build/` builds and packages the plugin. `tools/testing/` holds the case generator, the scenario runner with its scenarios, and a step-by-step debug runner. `tools/gifs/` makes the manual's GIFs.

## Release

1. Set `version` in `gridfinity-generator/plugin.json`.
2. Commit, then tag the commit `v<version>`, for example `v0.2.0`.
3. Push the commit and the tag.

The tag starts the Release workflow, which publishes a release with `gridfinity-<version>.zip`. SolidCraft then offers the update to everyone who installed from the repository URL.

## The animations

The manual's GIFs are in `manual/assets/`, in a folder for each kind of part: `bin/` and `baseplate/`. Each GIF has a recipe at the same path in `manual/recipes/`, for example `manual/recipes/bin/lids.json` for `manual/assets/bin/lids.gif`. `tools/gifs/make_gifs.py` runs a recipe with `solidcraft-cli`, renders the frames with `solidcraft-cli snapshot` and joins them with `ffmpeg`. Its first lines describe the recipe format. A `sheet` recipe makes a PNG instead: it exports the first sheet of the drawing that its steps make, such as a fill's layout sheet.

The frames render at two pixels a point, so text and edges stay sharp on high-density screens. A recipe's `size` is in points.

A script cannot open a plugin dialog, so the GIFs show a copy of it, to the right of the model. `tools/gifs/dialog/` draws the copy from the entry's schema in `plugin.json`, in SolidCraft's dark theme and IBM Plex fonts. `tools/gifs/dialog_frames.py` opens it in headless Google Chrome through Playwright. A drawn pointer then clicks, types and picks as the recipe's actions say. After each change, the model shows what the values build, as the live preview does. A recipe can also click Run, and the build then plays feature by feature. The copy can differ from the app in small details. A dialog recipe can also cut the part after each run with `after`, to show it in section. With `parameters`, the copy is the Parameters table instead of a dialog. Each value typed in then changes that parameter of the part that `before` makes.

You need `ffmpeg`, ImageMagick (`magick`), Google Chrome, and the Arial font for the labels. `mise run gifs` brings Playwright through `uv`.

```sh
mise run gifs                                                # every GIF, about 5 minutes
uv run --no-project --with playwright==1.65.2 \
  python tools/gifs/make_gifs.py manual/recipes/bin/lids.json  # one GIF
```

The Parts panel's pictures in `manual/assets/panel/` are screenshots of the app, taken through its MCP server, because a script cannot show a panel. They have no recipe, so take them again by hand after a change to the panel.

If a change alters how the parts look, make the GIFs again. To add a GIF, add a recipe, make the GIF, and show it on a page with `![text](assets/<kind>/<name>.gif)`.
