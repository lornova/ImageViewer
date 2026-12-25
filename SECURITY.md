# Reporting a security issue

Please keep potential vulnerabilities and files that trigger them out of public issues.
Use **Report a vulnerability** on the repository’s Security tab if private reporting is enabled.
If that option is unavailable, ask [the maintainer](https://github.com/lornova) for a private channel without sharing technical details.

Include the affected commit, the operating system and a minimal reproduction using data you can share. Remove personal metadata and paths.

## Decoder updates

ImageViewer uses Glycin’s external loaders and bubblewrap. The build pins Glycin and libheif in [build](build) and locks the Rust dependencies in [Cargo.lock](Cargo.lock). Ubuntu updates its shared codec libraries separately. A system libheif update does not update the private copy linked into the HEIF loader. See [the maintenance notes](docs/build.md) before changing these pins.
