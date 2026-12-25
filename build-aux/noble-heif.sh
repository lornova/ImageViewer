#!/bin/bash
# Source inside the workspace rebuild script before configuring Glycin.
# Only the loader executable is exposed inside bubblewrap. Link libheif
# into that executable and use the distribution's shared codec runtimes.
build_private_heif() {
    local source="$W/libheif" build="$W/heif-build" prefix="$1"
    local arch dev pc lib codec target pkg
    arch=$(gcc -print-multiarch)
    dev="$W/heif-dev/usr"
    pc="$dev/lib/$arch/pkgconfig"
    lib="$W/heif-link"
    if [[ $(git -C "$source" rev-parse HEAD) != 12a259a5882dd99d45ec5fc77e296a3b620d1e2e ]]; then
        echo 'Expected libheif v1.23.7 in work/libheif' >&2
        return 1
    fi
    if [[ ! -d "$pc" ]]; then
        for pkg in "$W"/heif-debs/*.deb; do
            dpkg-deb -x "$pkg" "$W/heif-dev"
        done
    fi
    mkdir -p "$lib/pkgconfig"
    for codec in aom dav1d de265; do
        target=$(readlink "$dev/lib/$arch/lib$codec.so")
        test -f "/usr/lib/$arch/$target"
        ln -sfn "/usr/lib/$arch/$target" "$lib/lib$codec.so"
    done
    for pkg in aom dav1d libde265; do
        sed -e "s|^prefix=.*|prefix=$dev|" -e "s|^libdir=.*|libdir=$lib|" \
            "$pc/$pkg.pc" > "$lib/pkgconfig/$pkg.pc"
    done
    export PKG_CONFIG_PATH="$prefix/lib/pkgconfig:$lib/pkgconfig:$PKG_CONFIG_PATH"
    cmake -S "$source" -B "$build" -G Ninja \
        -DCMAKE_BUILD_TYPE=Release -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib \
        -DBUILD_SHARED_LIBS=OFF -DENABLE_PLUGIN_LOADING=OFF \
        -DBUILD_TESTING=OFF -DBUILD_DOCUMENTATION=OFF -DWITH_EXAMPLES=OFF \
        -DWITH_GDK_PIXBUF=OFF -DWITH_LIBSHARPYUV=OFF \
        -DWITH_DAV1D=ON -DWITH_DAV1D_PLUGIN=OFF \
        -DWITH_AOM_DECODER=ON -DWITH_AOM_ENCODER=ON -DWITH_LIBDE265=ON \
        -DWITH_X265=OFF -DWITH_X264=OFF -DWITH_OpenH264_DECODER=OFF
    cmake --build "$build" --parallel 16
    cmake --install "$build"
    install -Dm644 "$source/COPYING" "$prefix/share/doc/libheif/COPYING"
    test -f "$prefix/lib/libheif.a"
    test "$(pkg-config --modversion libheif)" = 1.23.7
    pkg-config --static --libs libheif
    export SYSTEM_DEPS_LIBHEIF_LINK=static
}

configure_private_heif() {
    local prefix="$1" loader conf
    loader="$prefix/libexec/glycin-loaders/2+/glycin-heif"
    conf="$prefix/share/glycin-loaders/2+/conf.d/glycin-heif.conf"
    test -x "$loader"
    if readelf -d "$loader" | grep 'NEEDED.*libheif\.so'; then
        echo 'The sandboxed loader must embed the private libheif archive.' >&2
        return 1
    fi
    # Glycin 2.2.6 labels HEIF files as AVIF and advertises a HEVC encoder.
    # This private build only decodes HEVC. Keep AV1 encoding available.
    sed -i -e '/^\[editor:image\/heif\]$/,$d' \
        -e 's/^Identifiers=4:ftypavif;$/Identifiers=4:ftypavif;4:ftypavis;ext:avif;/' \
        -e 's/^Identifiers=4:ftypheic;$/Identifiers=4:ftypheic;ext:heic;ext:heif;/' \
        -e '/^\[loader:image\/heif\]$/,$s/^Extension=avif$/Extension=heic/' "$conf"
    grep -q '^\[loader:image/avif\]$' "$conf"
}
