# Working on ImageViewer

ImageViewer (`it.lornova.ImageViewer`) is an independent fork of GNOME Loupe 51.2.
This guide applies to the whole repository. See [README.md](README.md) for setup
and [CONTRIBUTING.md](CONTRIBUTING.md) for the fork’s contribution guidelines.

## Compatibility

- Target stock Ubuntu 24.04 LTS with GNOME 46, GTK 4.14, libadwaita 1.5 and
  GLib 2.80. Check new APIs and Cargo features against these versions.
- Keep the application ID consistent across Meson, D-Bus, GSettings, desktop
  entries, icons and AppStream. Keep Loupe’s preferences separate.
- Preserve AVIF and HEIC viewing through sandboxed Glycin loaders. Keep libheif
  private to the build and leave Ubuntu’s system libraries unchanged.
- When updating Glycin or libheif, update the tag and commit together in
  `build`. Check the version assertion in `build-aux/noble-heif.sh` and follow
  the [decoder rebuild instructions](docs/build.md#maintaining-the-decoder-stack).

## Where to make changes

- Start with `src/application.rs` for startup and Yaru integration.
- Edit window behavior in `src/widgets/image_window.rs`, layout in
  `src/widgets/image_window.ui` and styles in `data/resources/style.css`.
- Look in `src/decoder/` for image loading and `src/editing/` for edits.
  Check `data/meson.build` when changing advertised MIME types.
- Follow `.editorconfig` and `.rustfmt.toml`. Use the existing gettext patterns
  for visible strings and update `po/POTFILES.in` for new translatable files.
- Preserve upstream notices and credits. Keep AI-assisted changes in this fork
  in accordance with [the upstream contribution policy](CONTRIBUTING.md#relationship-to-gnome).

## Build and verify

Run commands from the repository root with Rust and Cargo 1.93 or later.
Use the project wrappers so Meson supplies the build configuration and the
viewer finds its local schemas and loaders.

| Command | Purpose |
| --- | --- |
| `./build` | Build and run the Cargo, desktop, schema and AppStream checks. Use `JOBS=2 ./build` on memory-constrained machines. |
| `./tests/smoke` | Check the installed identity and verify AVIF rendering on a virtual X11 display. See [test dependencies](docs/build.md#verify-an-installation). |
| `./run tests/fixtures/three-colors.avif` | Inspect the bundled test image interactively. |
| `git diff --check` | Check the patch for whitespace errors. |

For UI changes, check light and dark Yaru themes, a narrow window and keyboard
navigation. For decoder changes, also open JPEG, SVG and HEIC samples. Test
saving on disposable copies. Report which checks ran and any gaps.

Keep generated files in `_build/` and `local/` out of Git. Exclude private
photos, metadata and local paths from shared logs and screenshots.
