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

If the drawer is in the design, you can pick its floor instead of typing the area. The plate takes the floor's size, less the clearance on every side, and sits on the floor. The floor must be flat, face up, and a rectangle along X and Y.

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
