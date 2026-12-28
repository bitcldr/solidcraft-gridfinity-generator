# Bins

The Bin button opens the Bin dialog. Click Run, and the plugin makes one bin in a component of its own.

![The Bin dialog filled in, the bin following each change in the preview, then Run building it feature by feature](assets/bin/build.gif)

## Size

The size is in bases along X and Y, and the height is in height units of 7 mm. A base is 42 mm by default. Turn on Half grid for sizes in half bases, such as 1.5 by 2.5.

A new bin goes on the free grid spot nearest the origin, clear of the other bins. You can also center it on the origin.

To change the size later, set `gf_bin_1_width_u`, `gf_bin_1_length_u` or `gf_bin_1_height_u` in the Parameters table. Most bins follow at once. See [Change a bin's size in bases](edit-and-parameters.md#change-a-bins-size-in-bases).

## Shape

![The Bin dialog making a custom L shape, half bases and an overhang, beside the bin](assets/bin/shapes.gif)

A custom shape leaves cells out, for example for an L or a T. Type one row of `#` (a cell) and `.` (no cell) for each row of feet. Start with the back row. Slashes separate the rows. An L is `#../#../###`.

An overhang makes the body reach past the feet on the sides you choose, up to 42 mm, over a baseplate's padding. The feet stay on the grid. An overhanging bin has no creases and no pockets between its feet. It cannot have a custom shape, lip notches, a lid or a shelled body.

## Body and lip

A bin is hollow, shelled or solid. The lip on top is light or full, with an optional trim and notches. Creases fold long walls in, to stiffen them. The feet can have magnet sockets, with optional pull tabs, and screw holes. Joint origins under every foot are optional.

### Lip types

![The Bin dialog switching Lip type from Light to Full, then turning on Trim lip top, beside a section through the top of a bin's left wall, the inside on the right](assets/bin/lip-types.gif)

The lip is the socket that the feet of a bin stacked on top sit in. Both types take the same feet, so bins with either lip stack on each other.

- Light, the default: the socket stops 1.9 mm in from the outside of the bin. Below it, a 45° chamfer takes the inside of the lip back to the wall. The light lip uses less filament and leaves more room in the bin. Other Gridfinity generators call it a thin or reduced lip.
- Full: the original Gridfinity profile. The socket narrows on to an inner tip 2.6 mm in from the outside. A 45° support under the tip carries it. The full lip holds a stacked bin a little more firmly.

Trim lip top cuts the sharp top edge of the lip flat, so it does not break off. Lip notches leave the lip standing where the feet of a stacked bin meet. Then stacked bins do not slide.

### Printable holes

![The Bin dialog turning on Screw holes beside the corner of a foot seen from below: the magnet socket gets a slot and a square under the screw hole](assets/bin/printable-holes.gif)

A bin prints with its feet on the bed, so the ceiling of a magnet socket hangs in the air. A screw hole above the socket puts a hole in that ceiling. The printer cannot bridge a ceiling with a hole in it. So the plugin adds two printable layers, each 0.3 mm thick, between the socket and the screw hole:

1. The first layer is a slot as wide as the screw hole, across the whole socket. The printer bridges it from one side of the socket to the other.
2. The second layer is a square as wide as the screw hole. The printer bridges it across the slot.
3. The round screw hole starts above the square.

You need no supports, and nothing to clean out after the print. The plugin adds the layers by itself whenever a foot has both magnet sockets and screw holes. It leaves them out when the socket is so deep that less than 0.6 mm stays above it. Other Gridfinity generators call this a printable or bridged hole.

## Solid bins

![The Bin dialog switching to a solid bin, setting a fill height of 20 mm, then three holes cut into the fill](assets/bin/solid.gif)

A solid bin is a start for a holder of your own tools. You sketch on its flat top and cut out the shapes of the tools. For batteries, cards and bits, the plugin cuts the pockets for you, see [Holders](#holders).

Fill height sets how high the bin is filled, in mm from the bottom of its feet. Above the fill, the bin is hollow, with its walls and lip. A bin stacked on top then clears the tools that stand in your cutouts. The default, 0, fills the bin to the top of its walls. Wall thickness sets the walls above the fill.

The fill height must be at least 6 mm, the floor of a hollow bin. It must also stay below the top of the walls. The walls are as high as the bin's height in height units times 7 mm. A custom shape keeps the fill under its whole outline.

For example, a 2x1x5 bin with a fill height of 20 mm has walls 35 mm high. Its fill is 20 mm high, with a 15 mm deep space above it. Three 14 mm holes, 12 mm deep, cut into the fill hold three screwdriver bits.

### Holders

Holder fills a solid bin with pockets for AA, AAA, C or D batteries, 18650 cells, CR2032 coin cells, SD or microSD cards, or 1/4 in hex bits. Round pocket and Rectangular pocket take a size of your own. The plugin makes as many pockets as fit, spread evenly.

Pocket depth is how deep the pockets go from the top of the fill. At 0, each holder takes a depth that leaves enough of the item to grip. The pockets always stay above the floor, so they never reach the magnet sockets or screw holes. Pocket wall is the least wall between two pockets.

A bin with a custom shape keeps only the pockets that lie wholly inside the shape. For example, a 2x2 bin holds 16 AA batteries, and an L of three cells holds 12. If no pocket fits, the plugin says so.

Batteries, cards and bits stand out of their pockets. Before you stack a bin on a holder or give it a lid, set a fill height that leaves room above the fill.

The plugin chooses the pockets when it builds the bin. If you change the bin's size in Parameters, the pockets stay as they are. Use Edit Part to fill the new size.

The pocket sizes are not test printed yet. Print one small holder first, to check the fit.

### Fill height and Parameters

The fill height is a fixed number. If you change the bin's height in Parameters, the fill keeps its depth from the top of the walls. Use Edit Part to change it.

## Compartments, scoop and labels

![The Bin dialog adding compartments, a scoop and label tabs, beside the bin](assets/bin/options.gif)

Compartments divide the bin in a grid. A scoop rounds the front wall of each compartment, so you can slide small parts out.

A label tab can carry a text label, an icon, or both. The label is outlined, engraved or embossed. For a second filament, the label can also be a body of its own, raised on the tab or inlaid flush. All of a bin's labels then make one body, `Bin label`.

The icons are the Fusion add-in's screws, nuts and washer, and two more: Hex bolt and Heat-set insert. Each icon shows the part from the side and from above.

The Font field sets the font of the text. It starts at Liberation Sans, the font built into SolidCraft. An installed font, such as Arial, works in SolidCraft 0.55 and 0.68, but SolidCraft 0.62 refuses it (see Known issues in the [README](../README.md#known-issues)). Bold needs an installed font: Liberation Sans has no bold face, so the plugin draws it regular.

The Text size field sets the size of the letters in mm. At 0, the default, the letters are as big as the tab takes, so a narrow bin gets smaller letters than a wide one. Set a size to give the labels of all your bins the same letters. If a text is too long for the tab at that size, the plugin makes it smaller until it fits.

The Label text field labels the compartments. One text labels all of them. Labels separated by `;` label them one each, in reading order: the back row first, left to right. For example, a bin has 3 by 2 compartments and the labels `M3; M4; M5; Nuts; Washers; Springs`. M3, M4 and M5 go on the back row. Nuts, Washers and Springs go on the front row.

## Compartment layout

![The Bin dialog drawing the compartments AAB/CDB with letters, then making C 15 mm deep with the label Washers, then labelling D Hex, beside the bin](assets/bin/layout.gif)

The Compartment layout field joins cells into bigger compartments. You can draw the layout with letters or list the compartments with numbers.

### Drawn with letters

Type one letter for each cell, a row at a time. Start with the back row, and put a `/` between the rows. The cells of one letter make one compartment, and they must make a rectangle. Upper case and lower case letters are different letters.

For example, `AAB/CDB` makes four compartments in a grid of 3 by 2 cells:

```
back    A A B
front   C D B
```

A is two cells wide at the back left. B is two cells long on the right. C and D are in front of A.

The drawing sets the compartment grid, so the plugin does not use Compartments along X and Y. Each compartment gets its own scoop along its front. It also gets its own label tab along its back, as wide as the compartment.

After the drawing, a letter can get a depth, a label and an icon. Put them in an item of their own after a `;`. The depth in mm from the top follows the letter after a comma. The label and the icon follow after a colon each. For example:

```
AAB/CDB; C,15: Washers; D: M3: Hex nut
```

C is then 15 mm deep, on a raised floor, and its label is Washers. D has the label M3 with a hex nut icon.

### Listed with numbers

You can also list the compartments, with a `;` between them. Each compartment is `x,y,width,length` in cells of the compartment grid. The cell `0,0` is at the front left. A depth in mm from the top can follow after a comma. A label and an icon can follow after a colon each, for example `0,0,2,1: M3 screws: Hex nut; 2,0,1,2,10`. Cells that no compartment covers become compartments of one cell.

### Labels

A compartment without a label of its own takes the next label from Label text. The labels go in reading order: the back row first, left to right. A compartment counts in the row of its back edge. The icon `None` leaves the icon out.

For example, a bin has the layout `AAB/CDB; D: Nuts` and the Label text `M3; M4; M5`. A gets M3 and B gets M4, on the back row. C gets M5, and D keeps its own label, Nuts.

Another example: a bin has 2 by 3 compartments. The layout is `0,0,1,2: L1; 0,2,1,1: L2; 1,2,1,1: L3` and Label text is `M3; M1`. The left column then gets L2 and L1, and the back right compartment gets L3. The two compartments in front of it get M3 and M1.

## Lids

![The Bin dialog switching the lid to flat and stackable, beside the bin](assets/bin/lids.gif)

The plugin builds the lid beside the bin. A flat lid is a hollow plug that sits in the lip, under a 2 mm plate. A stackable lid also has a light baseplate's sockets on top, so bins stand on it. A lid needs the lip and a rectangular bin. A stackable lid needs whole bases.

Lid fit sets the extra room around the plug on each side, from -0.15 to 0.5 mm. At 0, the default, the plug fits the lip as the feet of a stacked bin do. If your lid is too tight, set a larger fit, for example 0.2 mm. If it is too loose, set a fit below 0. The plate then grows with the plug, so it still covers it.
