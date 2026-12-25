// SPDX-License-Identifier: GPL-3.0-or-later

//! Export the editor's full-resolution frame without modifying its source.

use std::path::Path;
use std::sync::Arc;

use glycin::{Creator, Error, MemoryFormat, Operations};
use glycin_utils::editing::{EditingFrame, apply_operations};
use glycin_utils::{ByteData, FungibleMemory, LocalMemory};
use gtk::prelude::*;

use crate::deps::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
        }
    }

    pub fn matches(self, path: &Path) -> bool {
        path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case(self.extension())
                || (self == Self::Jpeg && ext.eq_ignore_ascii_case("jpeg"))
        })
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
        }
    }

    pub async fn encode(
        self,
        texture: gdk::Texture,
        operations: Arc<Operations>,
        cancellable: gio::Cancellable,
    ) -> Result<Vec<u8>, Error> {
        let mut creator = Creator::new(self.mime_type().into()).await?;
        creator.cancellable(cancellable);

        // Work from the decoded texture, independent of zoom, display scale and
        // the preview background. libheif has already applied AVIF orientation.
        let creator = gio::spawn_blocking(move || -> Result<Creator, Error> {
            use gdk::MemoryFormat as Gdk;
            let (gdk_format, format) = match (self, texture.format()) {
                (Self::Png, Gdk::R16g16b16) => (Gdk::R16g16b16, MemoryFormat::R16g16b16),
                (Self::Png, Gdk::R16g16b16a16 | Gdk::R16g16b16a16Premultiplied) => {
                    (Gdk::R16g16b16a16, MemoryFormat::R16g16b16a16)
                }
                (_, Gdk::R8g8b8 | Gdk::R16g16b16) => (Gdk::R8g8b8, MemoryFormat::R8g8b8),
                _ => (Gdk::R8g8b8a8, MemoryFormat::R8g8b8a8),
            };
            let mut downloader = gdk::TextureDownloader::new(&texture);
            downloader.set_format(gdk_format);
            let (bytes, stride) = downloader.download_bytes();
            let frame = self.edit_frame(
                texture.width() as u32,
                texture.height() as u32,
                stride,
                format,
                bytes.to_vec(),
                &operations,
            )?;
            creator.add_frame_with_stride(
                frame.width,
                frame.height,
                frame.stride,
                frame.format,
                frame.pixels,
            )?;
            Ok(creator)
        })
        .await
        .map_err(|_| Error::other("Image export worker failed"))??;

        Ok(creator.create().await?.data_full())
    }

    fn edit_frame(
        self,
        width: u32,
        height: u32,
        stride: usize,
        format: MemoryFormat,
        pixels: Vec<u8>,
        operations: &Operations,
    ) -> Result<OutputFrame, Error> {
        let frame = EditingFrame {
            width,
            height,
            stride: stride
                .try_into()
                .map_err(|_| Error::other("Image stride too large"))?,
            memory_format: format.into(),
            texture: FungibleMemory::from_vec(pixels),
        };
        let frame =
            apply_operations(frame, operations).map_err(|e| Error::other(&e.to_string()))?;
        if frame.width == 0 || frame.height == 0 {
            return Err(Error::other("Empty crop"));
        }
        let mut pixels = frame
            .texture
            .into_other::<LocalMemory>()
            .map_err(|e| Error::other(&e.to_string()))?
            .into_inner();
        let (stride, format) = if self == Self::Jpeg && format == MemoryFormat::R8g8b8a8 {
            flatten_white(&mut pixels, frame.width as usize, frame.stride as usize);
            (frame.width * 3, MemoryFormat::R8g8b8)
        } else {
            (frame.stride, format)
        };
        Ok(OutputFrame {
            width: frame.width,
            height: frame.height,
            stride,
            format,
            pixels,
        })
    }
}

struct OutputFrame {
    width: u32,
    height: u32,
    stride: u32,
    format: MemoryFormat,
    pixels: Vec<u8>,
}

// JPEG has no alpha channel. Composite straight RGBA over white and pack RGB
// in place, skipping any padding at the end of each source row.
fn flatten_white(pixels: &mut Vec<u8>, width: usize, stride: usize) {
    let mut dst = 0;
    for row in (0..pixels.len()).step_by(stride) {
        for src in (row..row + width * 4).step_by(4) {
            let alpha = u16::from(pixels[src + 3]);
            for channel in src..src + 3 {
                pixels[dst] =
                    255 - (((255 - u16::from(pixels[channel])) * alpha + 127) / 255) as u8;
                dst += 1;
            }
        }
    }
    pixels.truncate(dst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_composites_alpha_and_skips_padding() {
        let mut pixels = vec![3, 5, 7, 255, 0, 0, 0, 0, 1, 2, 0, 0, 0, 128, 255, 0, 0, 255];
        flatten_white(&mut pixels, 2, 10);
        assert_eq!(pixels, [3, 5, 7, 255, 255, 255, 127, 127, 127, 255, 0, 0]);
    }

    #[test]
    fn export_uses_preview_order_and_keeps_png_alpha() {
        use glycin::Operation;
        use gufo::common::orientation::Rotation;

        let operations = Operations::new(vec![
            Operation::MirrorHorizontally,
            Operation::Clip((0, 0, 2, 1)),
            Operation::Rotate(Rotation::_270),
        ]);
        let pixels = vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 0];
        let edit = |format: Format| {
            format
                .edit_frame(
                    3,
                    1,
                    12,
                    MemoryFormat::R8g8b8a8,
                    pixels.clone(),
                    &operations,
                )
                .unwrap()
        };
        let png = edit(Format::Png);
        assert_eq!((png.width, png.height, png.stride), (1, 2, 4));
        assert_eq!(png.pixels, [7, 8, 9, 0, 4, 5, 6, 255]);
        let jpeg = edit(Format::Jpeg);
        assert_eq!((jpeg.width, jpeg.height, jpeg.stride), (1, 2, 3));
        assert_eq!(jpeg.pixels, [255, 255, 255, 4, 5, 6]);
    }

    #[test]
    fn output_extension_must_match_format() {
        assert!(Format::Jpeg.matches(Path::new("edited.JpG")));
        assert!(Format::Jpeg.matches(Path::new("edited.jpeg")));
        assert!(Format::Png.matches(Path::new("edited.PNG")));
        assert!(!Format::Jpeg.matches(Path::new("edited.png")));
        assert!(!Format::Png.matches(Path::new("edited.avif")));
        assert!(!Format::Png.matches(Path::new("edited")));
    }
}
