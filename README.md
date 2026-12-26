# ImageViewer

A native GTK 4 image viewer for Ubuntu 24.04 LTS. ImageViewer brings [GNOME Loupe 51.2](https://gitlab.gnome.org/GNOME/loupe/-/tree/gnome-51) to the GTK 4.14 and libadwaita 1.5 libraries shipped with Ubuntu’s GNOME 46 desktop.

Open AVIF and HEIC photos, browse a folder with the arrow keys, press **F9** to inspect metadata, or press **E** to crop, rotate and flip an AVIF, JPEG or PNG. The app follows the desktop’s light and dark preferences and supports Yaru’s NVIDIA accent.

![ImageViewer displaying the bundled AVIF test pattern and its properties in Ubuntu’s dark theme](docs/imageviewer.png)

## Build on Ubuntu 24.04

Use Rust and Cargo 1.93 or later. Check `rustc --version` and `cargo --version` first. If you need a newer toolchain, see [rustup](https://rustup.rs/).

```sh
git clone https://github.com/lornova/ImageViewer.git
cd ImageViewer
sudo apt-get update
xargs sudo apt-get install -y --no-install-recommends < build-aux/ubuntu-packages.txt
./build
./run tests/fixtures/three-colors.avif
```

Only the Ubuntu package commands need administrator privileges. The first build downloads the pinned decoder sources and Rust crates, then compiles and tests the app. It writes to `_build/` and `local/` inside the checkout. The private libheif build leaves Ubuntu’s libheif in place.

Run `./run` for an empty window or pass one or more files. To add the app to your own Applications menu, run the following command and keep the checkout in place.

```sh
install -Dm644 local/it.lornova.ImageViewer.desktop \
    "${XDG_DATA_HOME:-$HOME/.local/share}/applications/it.lornova.ImageViewer.desktop"
```

ImageViewer uses its own application ID and preferences under `it.lornova.ImageViewer`. It can run alongside Loupe and Eye of GNOME. The launcher does not set a default image viewer.

## Format support

| Task | Support in this build |
| --- | --- |
| View photos | AVIF, HEIC, JPEG, PNG, WebP, TIFF and more |
| View animations and vectors | GIF, APNG and SVG |
| Crop, rotate and flip | JPEG and PNG, plus AVIF with export to JPEG or PNG |
| Resize a copy | JPEG, PNG, TIFF or BMP output |
| Color handling | ICC conversion to sRGB. GTK 4.14 limits HDR and wide-gamut display. |

To save a copy without editing, choose **Save As…** from the main menu or press **Ctrl+Shift+S**. Choose JPEG or PNG and a destination. Saving an unchanged JPEG or PNG in its original format preserves the file contents, including metadata.

Choose **Resize…** from the main menu to set dimensions in pixels or as percentages of the original. The chain button keeps the aspect ratio fixed until you turn it off. JPEG quality starts at 80%. PNG, TIFF and BMP use lossless encoding and show a fixed 100%. The **New** row shows the dimensions and encoded file size of the copy before you save it.

After editing an AVIF, press **Ctrl+S** and choose **Save as JPEG** or **Save as PNG**. The original AVIF stays unchanged. Format conversions save a single frame without the original photo metadata. PNG preserves transparency and JPEG uses a white background.

Editing HEIC files and viewing JPEG XL are currently unsupported. The native build has been tested on Ubuntu 24.04.5 LTS on ARM64 with X11. See [build and test notes](docs/build.md) for the automated AVIF check and troubleshooting.

## Project and license

ImageViewer is an independent fork maintained at [lornova/ImageViewer](https://github.com/lornova/ImageViewer). The repository retains Loupe’s Git history, original credits, icon artwork and translations. Thanks to Christopher Davis, Sophie Herold and the GNOME Loupe contributors.

[Changes from upstream](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Report a bug](https://github.com/lornova/ImageViewer/issues) · [GPL-3.0-or-later](COPYING.md)
