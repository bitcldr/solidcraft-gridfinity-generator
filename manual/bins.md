# Bins

The Bin button opens the Bin dialog. Click Run, and the plugin makes one bin in a component of its own.

![The Bin dialog filled in, then Run building the bin feature by feature](assets/bin/build.gif)

## Size

The size is in bases along X and Y, and the height is in height units of 7 mm. A base is 42 mm by default. Turn on Half grid for sizes in half bases, such as 1.5 by 2.5.

A new bin goes on the free grid spot nearest the origin, clear of the other bins. You can also center it on the origin.

## Shape

![The Bin dialog making a custom L shape, half bases and an overhang, beside the bin](assets/bin/shapes.gif)

A custom shape leaves cells out, for example for an L or a T. Type one row of `#` (a cell) and `.` (no cell) for each row of feet. Start with the back row. Slashes separate the rows. An L is `#../#../###`.

An overhang makes the body reach past the feet on the sides you choose, up to 42 mm, over a baseplate's padding. The feet stay on the grid. An overhanging bin has no creases and no pockets between its feet. It cannot have a custom shape, lip notches, a lid or a shelled body.

## Body and lip

A bin is hollow, shelled or solid. The lip on top is light or full, with an optional trim and notches. Creases fold long walls in, to stiffen them. The feet can have magnet sockets, with optional pull tabs, and screw holes. Joint origins under every foot are optional.

## Solid bins

![The Bin dialog switching to a solid bin, setting a fill height of 20 mm, then three holes cut into the fill](assets/bin/solid.gif)

A solid bin is a start for a holder of your own tools. You sketch on its flat top and cut out the shapes of the tools.

Fill height sets how high the bin is filled, in mm from the bottom of its feet. Above the fill, the bin is hollow, with its walls and lip. A bin stacked on top then clears the tools that stand in your cutouts. The default, 0, fills the bin to the top of its walls. Wall thickness sets the walls above the fill.

The fill height must be at least 6 mm, the floor of a hollow bin. It must also stay below the top of the walls. The walls are as high as the bin's height in height units times 7 mm. A custom shape keeps the fill under its whole outline.

For example, a 2x1x5 bin with a fill height of 20 mm has walls 35 mm high. Its fill is 20 mm high, with a 15 mm deep space above it. Three 14 mm holes, 12 mm deep, cut into the fill hold three screwdriver bits.

The fill height is a fixed number. If you change the bin's height in Parameters, the fill keeps its depth from the top of the walls. Use Edit Part to change it.

## Compartments, scoop and labels

![The Bin dialog adding compartments, a scoop and label tabs, beside the bin](assets/bin/options.gif)

Compartments divide the bin in a grid. A scoop rounds the front wall of each compartment, so you can slide small parts out.

A label tab can carry a text label, an icon, or both. The label is outlined, engraved or embossed. For a second filament, the label can also be a body of its own, raised on the tab or inlaid flush. All of a bin's labels then make one body, `Bin label`.

The Label text field labels the compartments. One text labels all of them. Labels separated by `;` label them one each, in reading order: the back row first, left to right. For example, a bin has 3 by 2 compartments and the labels `M3; M4; M5; Nuts; Washers; Springs`. M3, M4 and M5 go on the back row. Nuts, Washers and Springs go on the front row.

## Merged compartments

Merged compartments join cells of the compartment grid. They are a list with a semicolon between the items. Each item is `x,y,width,length` in cells of the compartment grid. An optional depth in mm from the top follows after a comma. An optional label and icon follow after a colon each, for example `0,0,2,1: M3 screws: Hex nut; 2,0,1,2,10`.

A compartment without a label of its own takes the next label from Label text. The icon `None` leaves the icon out. A merged compartment counts in the row of its back edge.

For example, a bin has 2 by 3 compartments. Merged compartments is `0,0,1,2: L1; 0,2,1,1: L2; 1,2,1,1: L3` and Label text is `M3; M1`. The left column then gets L2 and L1, and the back right compartment gets L3. The two compartments in front of it get M3 and M1.

## Lids

![The Bin dialog switching the lid to flat and stackable, beside the bin](assets/bin/lids.gif)

The plugin builds the lid beside the bin. A flat lid is a hollow plug that sits in the lip, under a 2 mm plate. A stackable lid also has a light baseplate's sockets on top, so bins stand on it. A lid needs the lip and a rectangular bin. A stackable lid needs whole bases.
