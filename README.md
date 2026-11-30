# Gridfinity Generator for SolidCraft

A [SolidCraft](https://solidcraft.io) plugin that makes parametric Gridfinity bins and baseplates. It is a port of the
[Fusion 360 Gridfinity Generator](https://github.com/Le0Michine/FusionGridfinityGenerator) add-in. Every test case of the Fusion add-in has a matching plugin case. The plugin builds the same bodies to within 1e-5. Shelled bins are the exception, see [Limits](#limits).

![Two bins on a baseplate](manual/images/overview.gif)

The [wiki](https://github.com/bitcldr/solidcraft-gridfinity-generator/wiki) is the manual, with an animation for each feature. Its source is in [`manual/`](manual).

## Install

You need SolidCraft 0.52 or later.

1. In SolidCraft, open Preferences › Plugins and choose Install from URL….
2. Paste `https://github.com/bitcldr/solidcraft-gridfinity-generator`.
3. Click Install.

You can also download `gridfinity-<version>.zip` from a [release](https://github.com/bitcldr/solidcraft-gridfinity-generator/releases), or build it (see [Build and test](#build-and-test)), and choose Install plugin….

The Model tab then has a Gridfinity Generator group with three buttons: Bin, Baseplate and Edit part. The Plugins menu also has Gridfinity large baseplate. SolidCraft checks the repository for new releases and offers the updates.

## Bins

The Bin dialog makes one bin in a component of its own. It covers the options of the Fusion add-in's bin dialog:

- The size in bases, whole or half, on a whole or a half grid, and the height in height units.
- A custom shape, such as an L or a T.
- A hollow, shelled or solid body, and a light or full lip with an optional trim and notches.
- Creases that fold long walls in, to stiffen them.
- Magnet sockets, with optional pull tabs, and screw holes in the feet.
- A scoop.
- Compartments in a grid, and merged compartments with their own depth, label and icon.
- A label tab with a text label, an icon, or both, outlined, engraved or embossed. For a second filament, the label can also be a body of its own, raised on the tab or inlaid flush. All of a bin's labels then make one body, `Bin label`.
- Joint origins under every foot.
- An overhang: the body reaches past the feet on chosen sides, up to 42 mm, over a baseplate's padding. The feet stay on the grid. An overhanging bin has no creases and no pockets between its feet, and it cannot have a custom shape, lip notches, a lid or a shelled body.
- A lid, built beside the bin. A flat lid is a hollow plug that sits in the lip, under a 2 mm plate. A stackable lid also has a light baseplate's sockets on top, so bins stand on it. A lid needs the lip and a rectangular bin, and a stackable lid needs whole bases.

A custom shape is a row of `#` (a cell) and `.` (no cell) for each row of feet, from the back row to the front. Slashes separate the rows. An L is `#../#../###`.

Merged compartments are a list with a semicolon between the items. Each item is `x,y,width,length` in cells of the compartment grid. An optional depth in mm from the top follows after a comma. An optional label and icon follow after a colon each, for example `0,0,2,1: M3 screws: Hex nut; 2,0,1,2,10`. A compartment without a label shows the bin's label text and icon. The icon `None` leaves the icon out.

The Label text field labels the compartments without a label of their own from Merged compartments. One text labels all of them. Labels separated by `;` label them one each, in reading order: the back row first, left to right. A merged compartment counts in the row of its back edge. An empty entry, or a compartment past the last label, gets no text. For 3 by 2 compartments, `M3; M4; M5; Nuts; Washers; Springs` puts M3, M4 and M5 on the back row and Nuts, Washers and Springs on the front row.

Both fields together: with 2 by 3 compartments, Merged compartments `0,0,1,2: L1; 0,2,1,1: L2; 1,2,1,1: L3` and Label text `M3; M1` label the left column L2 and L1, the back right compartment L3, and the two compartments in front of it M3 and M1.

## Baseplates

The Baseplate dialog makes a light, skeletonized or full plate. A plate is sized in one of two ways:

- Grid units: the cells along X and Y, with optional padding on each side. A custom shape leaves cells out, for example an L or a T around something in the drawer. It uses the same text as a bin's shape, such as `#../#../###`. A shaped plate takes no padding.
- Fill area: the plate fills an area, such as a drawer. The plugin finds the cells, then fills the rest with padding or a row of half cells. It cuts the plate into pieces that fit your print bed. Pick the printer from the list, or choose Custom and enter the bed size. A preview spreads the pieces 5 mm apart, so you can tell them apart. If the drawer is in the design, you can pick its floor instead of typing the area. The plate takes the floor's size, less the clearance on every side, and sits on the floor. The floor must be flat, face up, and a rectangle along X and Y. Dovetails can lock the pieces together: one at the middle of each cell edge along a seam, low in the wall, with a clearance you set (0.15 mm by default). The pieces lock sideways, and you join them by dropping one in from above.

Gridfinity large baseplate, in the Plugins menu, opens the same dialog as a long job, for a plate too large for one ordinary run (see [Limits](#limits)). It has no preview. A progress bar in the operations panel shows each step, and you can cancel it there. It shares its remembered values with Baseplate.

A full or skeletonized plate can have magnet sockets and countersunk screw holes. A skeletonized plate can have connection holes along the edges without padding, for screws that hold plates together. Joint origins under every socket are optional.

## Parameters

Each bin and each baseplate has its own user parameters, for example `gfBin1_baseWidth`, `gfBin1_heightU` and `gfPlate1_paddingLeft`. Change a parameter, and the part follows. Each label has a text parameter, for example `gfBin1_label`, or `gfBin1_label2` for the second compartment.

A new bin goes on the free grid spot nearest the origin, clear of the other bins. You can also center it on the origin. A new baseplate avoids the other baseplates.

## Edit a part

Each part gets a component named for its size, for example `Bin 3x2x5 (125.5 x 83.5 x 38.8 mm)` or `Baseplate 2x3 (83.9 x 125.9 mm)`. Its features are in one history folder with the same name.

To change a part, click Edit part and pick one of the part's bodies. The plugin opens the part's dialog with the values it was made with. The greyed field Builds again shows which part the run replaces. Change the values and click Run. The plugin removes the old part, with its component, history folder and parameters, and builds the new one in the same spot. One undo puts the old part back.

The plugin keeps each part's values in the design, so editing works after you save and open the design again. It can edit only the parts it made with version 0.2.0 or later.

A script cannot open a dialog. Instead, it reads the stored values with `storage.get {"plugin": "gridfinity"}`, then runs `bin` or `baseplate` with the changed values and `"replace"` set to the part's prefix, for example `"gfBin2"`.

## Remembered values

Each dialog opens with the values of your last new part of that kind. The plugin keeps them in your SolidCraft settings for plugins, not in the design. A preview saves nothing.

SolidCraft also runs this step before a script or an MCP call. If such a call leaves a field out, it gets the last used value, not the schema default. To get the same result every time, a script gives every field it depends on.

## Limits

- The plugin builds the shell of a shelled bin from pieces, because SolidCraft cannot shell a bin with feet. It is always the sharp shell, and it can differ from Fusion's by up to 1 percent.
- SolidCraft lets one ordinary plugin run make 256 commands. The plugin counts a part's commands before it builds anything. If a part needs more, the plugin refuses it at once and names the options that save the most, for example joint origins, which take one command per cell. A plate that needs more can be built with Gridfinity large baseplate from the Plugins menu, a long job with no such limit.
- Plugin dialogs have no tabs, and their sections always open expanded.
- The plugin does not export files, take screenshots, or load and save settings as JSON.

## Build and test

The toolchain is pinned in `mise.toml` and `mise.lock`: Rust with the `wasm32-unknown-unknown` target, `wasm-tools`, Python, `actionlint` and `shellcheck`. Install [mise](https://mise.jdx.dev), then run `mise install` in this folder. You also need `solidcraft-cli` 0.52.0, which comes with SolidCraft. The label cases need the Arial font.

```sh
mise run check      # everything CI runs, about 10 minutes
mise run package    # build, zip to dist/ and check the zip
mise run unit       # unit tests
mise run cases      # every plugin case on the real host
mise run scenarios  # runs that change parameters or run twice
mise tasks          # all the tasks
```

CI runs the same tasks on every push, with the toolchain from `mise.lock`. A tag `v<version>` that matches `version` in `gridfinity/plugin.json` publishes a release with the zip.

The plugin cases in `gridfinity/tests/` come from the Fusion add-in's snapshots: `python3 tools/snapshot_cases.py --all` writes them again. The entry icons in `gridfinity/icons/` come from `tools/make_icons.py`. The manual's GIFs come from `mise run gifs`, see [`manual/README.md`](manual/README.md).
