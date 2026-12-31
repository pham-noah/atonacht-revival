# Atonacht as a RustyFiles add-on

Atonacht is set up to be installed by [RustyFiles](https://github.com/gelenmedya/rustyfiles) as
an add-on: RustyFiles puts `atonacht.exe` in `<add-ons folder>\atonacht\<version>\`, starts it
with the flags below, and removes it the same way. The list and its rules are `docs/addons.md`
in the `gelenmedya/rustyfiles` repository.

## The look

While Atonacht runs in a RustyFiles setup it reads `look.json` from the add-ons folder (the
path in `RUSTYFILES_LOOK` when RustyFiles started it, otherwise `look.json` two folders above
`atonacht.exe`) and follows it:

- the theme: `light`, `dark` or `black`, taking the place of the Appearance page's own theme;
- the colours in `colors`, accent and accent text included, and from the accent every accent
  wash: selections, comments, hover rings, pinned notes;
- `font` as the interface face and `text_percent` as the text size (percent of 13pt);
- the window material: `solid`, `acrylic`, `mica`, `mica_alt` or `glass`. HyperGlass (`glass`)
  is drawn by rustyfiles' own `rf-glass` crate with the file's `frost`, `tint`, `refraction`
  and `saturation`, and its `surface` is the strength of Atonacht's own window and content
  wash over the glass; until the engine has drawn the window waits on Mica (Acrylic where Mica
  does not exist), and if the glass cannot start the window stays on Acrylic. Mica and Mica
  Alt need Windows 11 22H2; older Windows gets a solid window, which is what RustyFiles writes
  for them anyway;
- `language` is applied to the interface: `en`, `ko`, `ar`, `es`, `fr`, `ja`, `tr`, `vi`, `ru`, or
  `zh-TW` (also `zh-Hant`, `zh-TW`, `zh-HK`, `zh-MO`; Simplified Chinese has no table and falls
  back to English, as does any other language). `system` or `auto` follows the operating system.
  The launcher's `--lang <code>` does the same when there is no look file, and Settings ›
  General › Basics offers the same list in a menu.

`look.json` is read once at start and watched while running: a rewrite is taken on within a
second, and a file that is removed returns Atonacht to its own settings. A file that is not
JSON is ignored and the last look stays.

Without a `look.json` (Atonacht run on its own) the program keeps its own settings, and the
launcher's `--theme <system|light|dark|black>` and `--lang <code>` are the only look passed on.
Unknown arguments are accepted and ignored.

## What it writes outside its folder

Only its own settings, notes and logs (in the library folder and `%APPDATA%\Atonacht`), and an
optional Start with Windows entry behind General › Open Atonacht at login, which is off unless turned on.
`atonacht.exe --uninstall` clears that entry and leaves everything else alone; it is the
`uninstall` argument of the list entry.

An add-on does not update itself: when started by RustyFiles the built-in updater stays off
and Update says the copy cannot update itself, because RustyFiles updates it.

## Packaging

`tools/package_addon.py` zips `atonacht.exe` at the root as `atonacht-<version>-x64.zip` and
prints the list entry with the zip's SHA-256 and size. The `Add-on package` workflow builds
the tagged commit with the `dist` profile on a `vX.Y.Z` tag and attaches the zip to that
release. There is no `portable.txt` in the zip: settings stay out of the add-on's folder.

To try it locally, build the program and point RustyFiles at a small manifest of its own:

    RUSTYFILES_ADDONS_MANIFEST=path\to\manifest.json RUSTYFILES_CONFIG_DIR=C:\temp\rf-config RUSTYFILES_MULTI_INSTANCE=1 rustyfiles.exe
