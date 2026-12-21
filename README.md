# Gridfinity Generator for SolidCraft

A [SolidCraft](https://solidcraft.io) plugin that makes parametric Gridfinity bins and baseplates. 
It is a port of the [Fusion 360 Gridfinity Generator](https://github.com/Le0Michine/FusionGridfinityGenerator).

![Two bins on a baseplate](manual/assets/overview.png)

## Install

You need SolidCraft 0.53 or later.

1. In SolidCraft, open Preferences › Plugins and choose Install from URL….
2. Paste `https://github.com/bitcldr/solidcraft-gridfinity-generator`.
3. Click Install.

The Model tab then has the buttons Bin, Baseplate, Edit Part and Parts in its Plugins group. The Baseplate button opens a menu with Baseplate and Large Baseplate. Parts opens a panel with the parts in the design. SolidCraft offers each new release as an update.

## Known issues

SolidCraft 0.62 cannot read an installed font in a plugin run. A label in an installed font, such as Arial, then fails with "unknown font". SolidCraft 0.55 and 0.68 do not have this problem. The Font field of a bin starts at Liberation Sans, the font built into SolidCraft, which works in every version. If the dialog remembers another font from an earlier bin, set Font to Liberation Sans. Liberation Sans has no bold face. When Bold is on, the plugin still draws it regular.

## More

- [Manual](manual/README.md): every option of bins and baseplates, with animations.
- [Development](manual/development.md): build, test, release, and make the animations again.
- [Releases](https://github.com/bitcldr/solidcraft-gridfinity-generator/releases): the plugin zip of each version, for Install plugin….

## Credits

- [Gridfinity](https://www.youtube.com/watch?v=ra_9zU-mnl8) by [Zack Freedman](https://www.youtube.com/c/ZackFreedman/about)
- [Fusion 360 Gridfinity Generator](https://github.com/Le0Michine/FusionGridfinityGenerator) by [Le0Michine](https://github.com/Le0Michine)
