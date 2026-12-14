# Edit and parameters

## Names and history folders

Each part gets a component named for its size, for example `Bin 3x2x5 (125.5 x 83.5 x 38.8 mm)` or `Baseplate 2x3 (83.9 x 125.9 mm)`. Its features are in one history folder with the same name.

## Edit a part

1. Click Edit Part.
2. Pick one of the part's bodies. The plugin opens the part's dialog with the values it was made with. The greyed field Builds again shows which part the run replaces.
3. Change the values and click Run.

The plugin removes the old part, with its component, history folder and parameters, and builds the new one in the same spot. One undo puts the old part back.

The plugin keeps each part's values in the design, so editing works after you save and open the design again. It can edit only the parts it made with version 0.2.0 or later.

## Parameters

Each bin and each baseplate has its own user parameters. Their names start with the part's prefix, for example `gf_bin_1_` or `gf_plate_2_`. You find them in the Parameters table.

The names are in lower case, with underscores between the words. Parts made with version 0.4.1 or earlier keep their names in the Fusion style, for example `gfBin1_heightU` for `gf_bin_1_height_u`. Edit Part reads both. These older parts have no size parameters. Build one again with Edit Part to get the new names and the size parameters.

| Parameter | What it sets | How the part follows |
|---|---|---|
| `gf_bin_1_base_width`, `gf_bin_1_base_length` | The size of one base, 42 mm by default | At once |
| `gf_bin_1_width_u`, `gf_bin_1_length_u` | The bin's size in bases along X and Y | At once for most bins, see below; else with Edit Part |
| `gf_bin_1_height_u` | The bin's height in height units | At once |
| `gf_bin_1_height_unit` | The size of one height unit, 7 mm by default | At once |
| `gf_bin_1_label`, `gf_bin_1_label_2`... | The label texts, one per compartment | At once |
| `gf_plate_1_base_width`, `gf_plate_1_base_length` | The size of one cell | At once |
| `gf_plate_1_width_u`, `gf_plate_1_length_u` | A plate's size in cells, in grid units without a custom shape | At once for most plates, see below; else with Edit Part |
| `gf_plate_1_padding_left`, `gf_plate_1_padding_top`... | The padding on that side. A side without padding has none. | At once |

At once means that the part changes as soon as you change the parameter. With Edit Part means that the new value shows in the part's dialog, and Run builds the part again with it.

### Change a bin's size in bases

![The Parameters table beside a 2x2 bin with two labelled compartments: gf_bin_1_width_u set to 3 and 4, then gf_bin_1_length_u set to 3, and the bin following each change with no plugin run](assets/bin/resize.gif)

Most bins follow `gf_bin_1_width_u` and `gf_bin_1_length_u` at once. Set `gf_bin_1_width_u` to 4, and the bin grows to 4 bases wide. Its feet, walls, lip and compartments grow with it. You do not run the plugin again.

A bin follows its size when all of these are true:

- Its size is in whole bases, and Half grid is off.
- It has no custom shape and no overhang.
- It is hollow or solid, not shelled.
- It has feet and a body.
- It has no lid, no lip notches and no joint origins.

These options are laid out for one size, so a bin with any of them keeps its size. To resize such a bin:

1. In the Parameters table, set `gf_bin_1_width_u` to the new width, for example 4.
2. Click Edit Part and pick the bin. The dialog shows the new width.
3. Click Run.

Edit Part takes the sizes, the height and the paddings from the Parameters table, and everything else from the values the part was made with.

When a bin follows its size, these parts follow too:

- The compartments keep their number and layout, and grow with the bin. A label tab keeps its length in bases.
- The wall creases stretch. A wall that gets longer than Crease panel max length gets another panel. Only the walls that had creases when the bin was made keep them. A wall that becomes long enough for creases gets none.
- The pockets between the feet follow along the walls. A side that the bin was made one base long has none.

Give whole numbers of at least 1. A side that the bin was made two or more bases long needs at least 2. With 1, the design shows the error "pattern count must be 1…10000" on the pocket row. Set the value back, or use Edit Part.

The bin keeps its place, so a bin that grows can run into the one beside it. The component's name and the Parts panel show the size that the bin was made with. Edit Part and Run update them.

### Change a plate's size in cells

A plate in grid units without a custom shape has `gf_plate_1_width_u` and `gf_plate_1_length_u`. Most such plates follow them at once, with their sockets, holes, padding and bottom chamfer. A plate with connection holes or joint origins keeps its size, because these are laid out for one size. To resize such a plate:

1. In the Parameters table, set `gf_plate_1_width_u` to the new width.
2. Click Edit Part and pick the plate.
3. Click Run.

Give whole numbers of at least 1. The plate keeps its place, so a plate that grows can run into the one beside it.

## Remembered values

Each dialog opens with the values of your last new part of that kind. The plugin keeps them in your SolidCraft settings for plugins, not in the design. A preview saves nothing.

Label text, Compartment layout and Shape start empty every time. A part's labels and layout seldom suit the next part. Also, SolidCraft sends no value for an empty text field. A remembered text then comes back after you clear it. Edit Part still shows a part's own labels, layout and shape.

## Scripts

A script cannot open a dialog. To edit a part, a script reads the stored values with `storage.get {"plugin": "gridfinity-generator"}`. Then it runs `bin` or `baseplate` with the changed values and `"replace"` set to the part's prefix, for example `"gf_bin_2"`.

SolidCraft fills remembered values into scripts and MCP calls too. If a call leaves a field out, it gets the last used value, not the schema default. To get the same result every time, a script gives every field it depends on.
