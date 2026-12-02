# Parts panel

The Parts button opens the Parts panel. It docks at the bottom of the window, or on the right. It lists the parts that the plugin made in the design, and it acts on them.

![The Parts panel below a bin on a baseplate: the table lists both parts, and the form beside it shows the picked bin's settings](assets/panel/panel.png)

## Parts

![The Parts panel: a new bin gets a row, a picked row shows its settings and selects the bin, Delete part removes it, and an undo brings back the bin and its row](assets/panel/parts.gif)

The Parts tab has a table with one row for each bin and baseplate in the design:

| Column | What it shows |
|---|---|
| Name | The part's component, for example `Bin 1x2x3 (41.5 x 83.5 x 24.8 mm)` |
| Part | The kind: `Bin`, `Shelled bin`, `Solid bin`, or the baseplate type, for example `Light baseplate` |
| Size | Bases or cells along X and Y, for example `2 x 1`, or the area of a fill in mm |
| Height | A bin's height in height units, for example `3 u` |
| Label | A bin's label texts, one per compartment |

Click a row, and the form beside the table shows the part's settings. The form shows its compartments, lip, holes, labels, layout and parameter prefix.

The buttons above the table act on the part that you clicked:

- Refresh reads the design again.
- Select in model selects the part's bodies.
- Edit Part opens the part's dialog with its values, the same as the Edit Part button in the ribbon. If SolidCraft cannot open a dialog from the panel, the panel says so. Then use Edit Part in the ribbon.
- Delete part removes the part with its component, history folder, parameters and record. One undo puts it back.

The table follows the design. A part that you make or edit, in the dialog or by an undo or a redo, shows in its row. The status line shows how many parts the design has.

SolidCraft lets this update add rows and change them, but not remove them. A part that an undo removes, or that you delete by hand, stays in the table until you click Refresh. Delete part and Leave out cells update the whole table.

SolidCraft also gives this update a small budget. In a design with more than about five parts, the update does not fit in it. Then the panel says "The design changed. Click Refresh to list its parts again", and Refresh shows the parts.

For example, make a 2x1x3 bin and a 3x2 baseplate, then click Parts. The table shows two rows. Click the bin's row, then Delete part. The bin goes, and the table shows only the baseplate.

## Leave out cells

![A 3x2 baseplate loses its back right cell, then its back middle cell, and the panel shows the shape #../###](assets/panel/cells.gif)

The Leave out cells tab changes the shape of a baseplate made in grid units:

1. Click the Leave out a cell field.
2. Click a socket of the plate in the model.
3. The plugin builds the plate again without that cell, in the same spot. One undo puts the cell back.

To get all the cells back, click Put back all cells, then click the plate. The Result field says what happened.

If the plate then falls into two pieces or has a hole, the plugin refuses the cell. A plate with padding cannot leave cells out. To leave cells out of a filled plate, pick a drawer floor that is not a rectangle, see [Baseplates](baseplates.md#pick-a-drawer-floor).

For example, in a 3x2 plate, leave out the back middle cell, then the back right cell. The plate is then an L, with the custom shape `#../###`. Edit Part shows the same shape in its Shape field.

## Scripts

Each button of the panel runs an entry of the plugin, which a script can run too:

| Entry | What it does |
|---|---|
| `panel` | Opens the panel and fills it |
| `panel-refresh` | Fills the table again |
| `panel-select` | Shows the settings of the part in `row` |
| `panel-show` | Selects the bodies of the part in `row` |
| `panel-edit` | Opens the dialog of the part in `row` |
| `panel-delete` | Deletes the part in `row` |
| `cells-remove` | Leaves out the cell under the pick in `value` |
| `cells-restore` | Puts back all cells of the plate under the pick in `value` |

`row` is the part's parameter prefix, for example `gf_bin_1`. Each entry replies with a `message`, the text that the panel shows.
