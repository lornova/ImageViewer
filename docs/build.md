# Building and testing ImageViewer

Start with the [Ubuntu instructions](../README.md#build-on-ubuntu-2404). The scripts use the current CPU architecture. To reduce memory use, run `JOBS=2 ./build`. The usual rebuild is simply `./build`.

## Verify an installation

The build runs the desktop, settings schema, AppStream and Cargo checks. To run the display test as well, install these extra packages.

```sh
sudo apt-get install --no-install-recommends dbus-daemon python3-pil xauth xvfb
./tests/smoke
```

The test starts a separate X11 display and D-Bus session, checks the installed settings and launcher metadata, and opens [a synthetic test image](../tests/fixtures/three-colors.avif). It looks for three large color regions on the display. An empty window or a decoder error fails the check. It does not open files from your photo library.

For a manual check, try opening a folder of photos, toggling properties with F9, resizing to a narrow window and switching themes. Test edits on copies. The automated test does not exercise saving, printing, Wayland or desktop portals.

## Build layout

| Path | Contents |
| --- | --- |
| `_build/libheif`, `_build/glycin` | Git checkouts of pinned upstream dependencies |
| `_build/heif-build`, `_build/loaders`, `_build/viewer` | CMake, Meson and Cargo output |
| `local/bin/imageviewer` | Native executable. Use [run](../run) to set the local schema and loader paths. |
| `local/libexec/glycin-loaders/2+/` | Image, SVG and HEIF loader executables |
| `local/it.lornova.ImageViewer.desktop` | Launcher for this checkout, with absolute paths generated at build time |

A fresh checkout downloads sources from GitHub, GNOME GitLab and crates.io. The build uses a shared Cargo cache in `_build/cargo` unless `CARGO_HOME` is set. To move the checkout, start with fresh `_build/` and `local/` directories, rebuild, and reinstall the menu entry if you use it.

If your desktop opens the previous build, close ImageViewer with **Ctrl+Q** and run `./run` again. For decoder errors, try `RUST_LOG=info ./run tests/fixtures/three-colors.avif` and check that bubblewrap is installed. Remove private paths from logs before posting.

## Maintaining the decoder stack

[build](../build) fetches [Glycin 2.2.6](https://gitlab.gnome.org/GNOME/glycin/-/tree/2.2.6) and [libheif 1.23.7](https://github.com/strukturag/libheif/tree/v1.23.7) and checks each Git revision before building. Ubuntu’s Glycin 1.x loaders use an earlier protocol. [The libheif helper](../build-aux/noble-heif.sh) links a private static archive into the HEIF loader. Bubblewrap can expose that executable without mounting a private shared-library tree. The AV1 and HEVC codecs come from Ubuntu’s AOM, dav1d and libde265 packages.

When updating a dependency, review its release notes, update the tag and commit together and check the version assertion in the helper. Start with fresh build directories to force a relink. Recheck JPEG, SVG, AVIF and HEIC files and run the smoke test. Keep generated binaries and downloaded sources out of Git. The project distributes source. For binary packaging, review the dependency licenses, including [libheif’s license](https://github.com/strukturag/libheif/blob/v1.23.7/COPYING) and [Glycin’s license](https://gitlab.gnome.org/GNOME/glycin/-/blob/2.2.6/LICENSE).

## Source guide

- [Application startup and Yaru integration](../src/application.rs)
- [Window layout](../src/widgets/image_window.ui) and [actions](../src/widgets/image_window.rs)
- [GTK 4.14 texture conversion](../src/decoder/formats.rs)
- [Desktop metadata and MIME types](../data/meson.build)
- [Stylesheets](../data/resources/style.css)

To compare against the original GNOME base from a GitHub clone, run the following commands.

```sh
git remote add upstream https://gitlab.gnome.org/GNOME/loupe.git
git fetch upstream gnome-51
git diff --stat 26a7e257291779247129a2bebead64773aeac7cc HEAD
```
