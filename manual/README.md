# Gridfinity Generator manual

![Two bins on a baseplate](images/overview.gif)

Every test case of the Fusion add-in has a matching plugin case, and the plugin builds the same bodies to within 1e-5. Shelled bins are the exception, see [Limits](#limits).

- [Bins](bins.md): sizes, shapes, compartments, labels, lids and the other bin options.
- [Baseplates](baseplates.md): plate types, shaped plates, plates that fill a drawer, and dovetails.
- [Edit and parameters](edit-and-parameters.md): change a part after you make it, its user parameters, and the values the dialogs remember.
- [Development](development.md): build, test, release, and make the animations again.

## Limits

- The plugin builds the shell of a shelled bin from pieces, because SolidCraft cannot shell a bin with feet. It is always the sharp shell, and it can differ from Fusion's by up to 1 percent.
- One ordinary plugin run can make 256 commands. The plugin counts a part's commands before it builds anything. If a part needs more, the plugin refuses it at once and names the options that save the most. A plate that needs more can be built with Gridfinity large baseplate, a long job with no such limit.
- Plugin dialogs have no tabs, and their sections always open expanded.
- The plugin does not export files, take screenshots, or load and save settings as JSON.
