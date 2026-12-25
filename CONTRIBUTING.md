# Contributing to ImageViewer

Use [this fork’s issues](https://github.com/lornova/ImageViewer/issues) for build problems, format support and feature requests. See [SECURITY.md](SECURITY.md) for private reports.

## Reproduce a problem

Include the commands or gestures that led to the issue and the expected result. The following commands collect useful version information without reading your images.

```sh
git rev-parse --short HEAD
. /etc/os-release && echo "$PRETTY_NAME"
uname -m
echo "$XDG_SESSION_TYPE"
pkg-config --modversion gtk4 libadwaita-1
rustc --version
```

For file-specific issues, include a small example you can share publicly. Check for embedded location data and personal details first.

## Submit changes

Work on a branch based on `main`. Keep unrelated changes separate and explain how you tested them. Preserve existing copyright notices and translations. For a change to the English help pages, update [the Ducktype sources](help/C/duck/) and their generated pages together.

```sh
./build
./tests/smoke
git diff --check
```

The [build notes](docs/build.md) cover the optional test packages, decoder pins and UI source files. For appearance changes, check both Yaru themes, a narrow window and keyboard navigation.

## Relationship to GNOME

This repository is maintained independently. Its initial backport was developed with AI assistance. [GNOME Loupe’s contribution guidelines](https://gitlab.gnome.org/GNOME/loupe/-/blob/gnome-51/CONTRIBUTING.md) prohibit AI-generated contributions to upstream, including code, documentation and issue reports. Keep this fork’s AI-generated changes here. For independent upstream work, follow GNOME’s own guidance.
