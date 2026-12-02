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

Each bin and each baseplate has its own user parameters. Their names start with the part's prefix, for example `gfBin1_` or `gfPlate2_`. You find them in the Parameters table.

| Parameter | What it sets | How the part follows |
|---|---|---|
| `gfBin1_baseWidth`, `gfBin1_baseLength` | The size of one base, 42 mm by default | At once |
| `gfBin1_widthU`, `gfBin1_lengthU` | The bin's size in bases along X and Y | With Edit Part |
| `gfBin1_heightU` | The bin's height in height units | At once |
| `gfBin1_heightUnit` | The size of one height unit, 7 mm by default | At once |
| `gfBin1_label`, `gfBin1_label2`... | The label texts, one per compartment | At once |
| `gfPlate1_baseWidth`, `gfPlate1_baseLength` | The size of one cell | At once |
| `gfPlate1_widthU`, `gfPlate1_lengthU` | A plate's size in cells, in grid units without a custom shape | With Edit Part |
| `gfPlate1_paddingLeft`, `gfPlate1_paddingTop`... | The padding on that side. A side without padding has none. | At once |

At once means that the part changes as soon as you change the parameter. With Edit Part means that the new value shows in the part's dialog, and Run builds the part again with it.

To change a bin's size in bases:

1. In the Parameters table, set `gfBin1_widthU` to the new width, for example 4.
2. Click Edit Part and pick the bin. The dialog shows the new width.
3. Click Run.

Edit Part takes the sizes, the height and the paddings from the Parameters table, and everything else from the values the part was made with. Until you build the part again, the component's name and the Parts panel show the size that it was made with.

## Remembered values

Each dialog opens with the values of your last new part of that kind. The plugin keeps them in your SolidCraft settings for plugins, not in the design. A preview saves nothing.

Label text, Compartment layout and Shape start empty every time. A part's labels and layout seldom suit the next part. Also, SolidCraft sends no value for an empty text field. A remembered text then comes back after you clear it. Edit Part still shows a part's own labels, layout and shape.

## Scripts

A script cannot open a dialog. To edit a part, a script reads the stored values with `storage.get {"plugin": "gridfinity"}`. Then it runs `bin` or `baseplate` with the changed values and `"replace"` set to the part's prefix, for example `"gfBin2"`.

SolidCraft fills remembered values into scripts and MCP calls too. If a call leaves a field out, it gets the last used value, not the schema default. To get the same result every time, a script gives every field it depends on.
