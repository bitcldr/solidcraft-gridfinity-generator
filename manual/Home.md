![Two bins on a baseplate](images/overview.gif)

Gridfinity Generator is a [SolidCraft](https://solidcraft.io) plugin that makes parametric Gridfinity bins and baseplates. It is a port of the [Fusion 360 Gridfinity Generator](https://github.com/Le0Michine/FusionGridfinityGenerator) add-in.

## Pages

- [Bins](Bins): sizes, shapes, compartments, labels, lids and the other bin options.
- [Baseplates](Baseplates): plate types, shaped plates, plates that fill a drawer, and dovetails.
- [Edit and parameters](Edit-and-parameters): change a part after you make it, its user parameters, and the values the dialogs remember.

## Install

You need SolidCraft 0.52 or later.

1. In SolidCraft, open Preferences › Plugins and choose Install from URL….
2. Paste `https://github.com/bitcldr/solidcraft-gridfinity-generator`.
3. Click Install.

You can also download `gridfinity-<version>.zip` from a [release](https://github.com/bitcldr/solidcraft-gridfinity-generator/releases) and choose Install plugin….

The Model tab then has a Gridfinity Generator group with three buttons: Bin, Baseplate and Edit part. The Plugins menu also has Gridfinity large baseplate. SolidCraft checks the repository for new releases and offers the updates.

## Limits

- The plugin builds the shell of a shelled bin from pieces, because SolidCraft cannot shell a bin with feet. It is always the sharp shell, and it can differ from Fusion's by up to 1 percent.
- One ordinary plugin run can make 256 commands. The plugin counts a part's commands before it builds anything. If a part needs more, the plugin refuses it at once and names the options that save the most. A plate that needs more can be built with Gridfinity large baseplate, a long job with no such limit.
- Plugin dialogs have no tabs, and their sections always open expanded.
