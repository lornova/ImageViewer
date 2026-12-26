# ImageViewer changes

## Unreleased

The first fork builds on [Loupe’s gnome-51 branch at 26a7e25](https://gitlab.gnome.org/GNOME/loupe/-/commit/26a7e257291779247129a2bebead64773aeac7cc), seven commits after the 51.2 release. [NEWS](NEWS) contains the original project’s release history.

- Build against GTK 4.14, libadwaita 1.5 and GLib 2.80 on Ubuntu 24.04.
- Use GTK memory textures, spinners and a shortcuts window compatible with GNOME 46. Overlay the properties panel in narrow windows.
- Follow light and dark preferences and supply accent colors for the Yaru-nvidia theme.
- Build private Glycin loaders with AVIF and HEIC support and keep the operating system’s libheif intact.
- Crop, rotate and flip AVIF images and save the result as a JPEG or PNG copy.
- Save a JPEG or PNG copy directly from the main menu with **Save As…** or **Ctrl+Shift+S**.
- Resize images by pixels or percentage and preview the file size before saving a JPEG, PNG, TIFF or BMP copy.
- Use `it.lornova.ImageViewer` for desktop integration, D-Bus activation, icons and settings. Existing Loupe preferences remain separate.
- Include a local build script, a desktop launcher and a test that checks the colors displayed from a real AVIF file.
