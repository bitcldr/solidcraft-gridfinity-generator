# The manual

This folder is the source of the project's [wiki](https://github.com/bitcldr/solidcraft-gridfinity-generator/wiki). Edit the pages here, not on the wiki. On each push to `main` that changes this folder, the Wiki workflow copies it to the wiki. It removes what the wiki has and this folder does not. It leaves out this file and `recipes/`.

- `*.md` are the wiki pages. The file name is the page name, `Home.md` is the start page and `_Sidebar.md` is the sidebar. Link to a page by its name without `.md`, for example `[Bins](Bins)`.
- `images/` holds the GIFs. A page shows one with `![text](images/bin-build.gif)`.
- `recipes/` holds one recipe for each GIF. `tools/make_gifs.py` describes the format.

## Make the GIFs again

You need `solidcraft-cli`, `ffmpeg` and ImageMagick (`magick`), and the Arial font for the labels and captions.

```sh
mise run gifs                                               # every GIF, about 2 minutes
python3 tools/make_gifs.py manual/recipes/bin-lids.json     # one GIF
```

If a change alters how the parts look, make the GIFs again. Each GIF goes to `images/` with its recipe's name. To add a GIF, add a recipe and show the GIF on a page.

## The first publish

GitHub makes the wiki's repository when the wiki gets its first page. Before the first publish, open the wiki on GitHub and save any page, for example the suggested Home page. The workflow then replaces it.
