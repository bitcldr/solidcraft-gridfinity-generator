# Baseplates

The Baseplate button opens the Baseplate dialog. A new baseplate avoids the other baseplates.

## Plate types

![The Baseplate dialog switching the plate type to skeletonized and full, beside the plate](assets/baseplate/types.gif)

A plate is light, skeletonized or full. A full or skeletonized plate can have magnet sockets and countersunk screw holes. A skeletonized plate can have connection holes along the edges without padding, for screws that hold plates together. Joint origins under every socket are optional.

## Grid units

In Grid units, you give the cells along X and Y, with optional padding on each side.

![The Baseplate dialog set to a T shape, then Run building the plate feature by feature](assets/baseplate/shape.gif)

A custom shape leaves cells out, for example an L or a T around something in the drawer. It uses the same text as a bin's shape: `###/.#./.#.` is a T. A shaped plate takes no padding.

## Fill an area

![The Baseplate dialog filling a 300 x 200 mm drawer and cutting it for a 180 mm bed, beside the plate](assets/baseplate/fill.gif)

In Fill area, the plate fills an area, such as a drawer. The plugin finds the cells, then fills the rest with padding or a row of half cells. It cuts the plate into pieces that fit your print bed. Only the outer corners of the plate are round. The pieces meet square at the seams and leave no gap. Pick the printer from the list, or choose Custom and enter the bed size. A preview spreads the pieces 5 mm apart, so you can tell them apart.

## Pick a drawer floor

![The Baseplate dialog filling a drawer: the typed area of its inside runs under the block in its back right corner, then the picked L-shaped floor leaves the block free](assets/baseplate/floor.gif)

If the drawer is in the design, you can pick its floor instead of typing the area. The plate takes the floor's size, less the clearance on every side, and sits on the floor. The floor must be flat and face up.

The drawer must be a body in the design, for example one that you modelled or imported. Drawer floor is not a list to choose from. You fill it by a click in the model:

1. Set Sizing to Fill area.
2. Click the Drawer floor field. It shows Select until you pick a face.
3. Click the floor of the drawer in the model. The field then shows the face.
4. Click Run.

If you change the design while the dialog is open, for example with an undo, SolidCraft clears the pick. Then pick the floor again.

A floor does not have to be a rectangle. It can be an L or a U. It can also have a cut corner or a hole for a pipe. The plate then fills the rectangle around the floor, and the plugin tests each cell against the floor:

1. A cell that lies wholly on the floor, the clearance in from its edges, keeps its socket.
2. The plugin fills the sockets of the other cells.
3. It trims the plate to the floor's outline, the clearance short of the floor's edges.

A piece with no whole cell on the floor is not made. Such a floor gets no half cells, and solid filler takes their place. Dovetails go only between cells that are both on the floor. The edges of a trimmed plate have no bottom chamfer.

For example, a drawer is 300 by 200 mm outside. A block of 100 by 80 mm stands in its back right corner. Pick its L-shaped floor and use a bed of 180 by 180 mm. The plate then has three pieces, `1-1`, `2-1` and `1-2`. Piece `2-2` falls on the block, so the plugin does not make it.

## Layout sheet

![The layout sheet of a 300 x 200 mm fill in four pieces, each with its column, row and size](assets/baseplate/layout-sheet.png)

A filled plate also comes with a drawing of its pieces, the layout sheet. It is an A3 sheet that shows the design from above. Each piece shows its column and row, the same as at the end of its body's name. It also shows its size in mm, without the dovetails. Piece `1-1` is at the front left, and `2-1` is to its right. Use the sheet to lay the printed pieces in the drawer in order.

The drawing is named after the plate, for example `Baseplate fill 200x300 mm layout`. Open the drawing in SolidCraft to print it, or export it as a PDF, SVG or PNG. A preview makes no sheet. To make the plate without the sheet, turn off Layout sheet.

For example, fill an area of 300 by 200 mm for a bed of 180 by 180 mm. The plugin cuts the plate into four pieces, and the sheet names them `1-1`, `2-1`, `1-2` and `2-2`. The two left pieces are about 168 mm wide, and the two right pieces are about 132 mm wide.

## Dovetails

![The Baseplate dialog turning on dovetails, then the two pieces moved apart and lifted](assets/baseplate/dovetails.gif)

Dovetails lock the pieces of a filled plate together. One dovetail sits at the middle of each cell edge along a seam, low in the wall. The piece on the left or in front carries the tabs, and the other piece has the sockets. The clearance is 0.15 mm by default. The pieces lock sideways, and you join them by dropping one in from above.

## Large plates

One ordinary run can make 256 commands. If a plate needs more, the Baseplate dialog refuses it and names the options that save the most. Large Baseplate is under the Baseplate button and in the Plugins menu. It opens the same dialog as a long job, with no such limit. It has no preview. A progress bar in the operations panel shows each step, and you can cancel it there. It shares its remembered values with Baseplate.
