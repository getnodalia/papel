# Papel app icon

**Figure:** Aldus Manutius. He created the pocket book, the first portable document.

**Style:** the tile is the figure's face, in flat geometric shapes, and one feature is a piece of what
the app does: a page lifts at the corner. Pure vector: no raster, no gradients. Nodalia icon family: one historical
figure per app, one treatment per suite. This is the official icon; Preferences offers two more
drawings of the same idea, which come from the `nodalia-app-icon` crate.

**Tile:** 512 × 512 viewBox, rounded square `rx=112`, clipped; no border or roundel.

**Provenance:** an original drawing by Nodalia, written in code in
[nodalia-design](https://github.com/getnodalia/nodalia-design)'s `packages/app-icon`. No portrait or
other picture is traced or copied.

**Linux:** the hicolor icons (`hicolor/scalable` and every PNG size) put the tile on the Nodalix
app grid, like the Colloid icons around it: a 224 px tile inside a 256 px canvas (16 px margin),
a 51.5 px corner radius and a soft shadow. Every file is made by
`tools/app-icon` in [nodalia-design](https://github.com/getnodalia/nodalia-design). macOS, the Windows `.ico` and the
1024 px render keep the full-bleed tile. The window and taskbar icon on Windows is the 256 px
hicolor PNG, so it has the Linux margin and shadow.

## Files

| File | What it is |
|---|---|
| `papel.svg` | master: the vector drawing on the full-bleed tile (canonical) |
| `papel-small.svg` | lighter 512 px version; also the web favicon where there is one |
| `papel-1024.png` | 1024 px on Apple's grid; also the runtime Dock icon on macOS |
| `papel.icns` | macOS icon (16–1024 px) |
| `papel.ico` | Windows icon (16–256 px), embedded in `papel.exe` by `apps/papel/build.rs` |
| `papel-document.svg` | Windows PDF file icon master: a Lucide document outline, red badge and outlined PDF lettering; no font dependency |
| `papel-document.ico` | Windows PDF file icon (16–256 px), embedded as resource 2 in `papel.exe` |
| `hicolor/<n>x<n>/apps/dev.danielmiguelt.Papel.png` | Linux hicolor theme, 16–512 px; the 256 px one is the runtime icon on Windows and Linux |
| `hicolor/scalable/apps/dev.danielmiguelt.Papel.svg` | Linux scalable icon (Nodalix app grid) |

Where it shows: `apps/papel/src/main.rs` sets the window icon (Dock, taskbar, Alt-Tab, launcher) and the
Wayland app id `dev.danielmiguelt.Papel`; `packaging/linux/dev.danielmiguelt.Papel.desktop` names the
hicolor icon.

Windows PDF files use resource 2 (`"papel.exe",-2`) when Papel is chosen as the default
reader; the app keeps resource 1. The document outline is adapted from Lucide `file-text`
1.49.0 (ISC); its badge and outlined lettering are original (`MIT OR Apache-2.0`), covered by
[LICENSE-document.txt](LICENSE-document.txt). Both icons are embedded, requiring no runtime
sidecar. This provides a file type icon; first-page thumbnails still need a thumbnail provider.

## Regenerate

From a checkout of [nodalia-design](https://github.com/getnodalia/nodalia-design):

```bash
python3 tools/app-icon/apply.py papel PATH/TO/papel --old PATH/TO/papel/assets/app-icon/papel-1024.png
```

It writes every file here again, each in its own format, size and grid.
