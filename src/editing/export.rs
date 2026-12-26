// SPDX-License-Identifier: GPL-3.0-or-later

//! Export a full-resolution frame without modifying its source.

use std::path::Path;
use std::sync::Arc;

use glycin::{Creator, Error, MemoryFormat, Operations};
use glycin_utils::editing::{EditingFrame, apply_operations};
use glycin_utils::{ByteData, FungibleMemory, LocalMemory, MemoryFormatInfo};
use gtk::prelude::*;

use crate::deps::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    Tiff,
    Bmp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resize {
    pub width: u32,
    pub height: u32,
    pub quality: u8,
}

impl Resize {
    // Limit both the output and the resampler's intermediate buffer, which
    // has the source width and the output height.
    pub fn fits(self, source_width: u32) -> bool {
        (1..=65535).contains(&self.width)
            && (1..=65535).contains(&self.height)
            && u64::from(self.width.max(source_width)) * u64::from(self.height) <= 64 * 1024 * 1024
    }
}

impl Format {
    pub const ALL: [Self; 4] = [Self::Jpeg, Self::Png, Self::Tiff, Self::Bmp];

    pub fn lossless(self) -> bool {
        self != Self::Jpeg
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
        }
    }

    pub fn matches(self, path: &Path) -> bool {
        path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case(self.extension())
                || (self == Self::Jpeg && ext.eq_ignore_ascii_case("jpeg"))
                || (self == Self::Tiff && ext.eq_ignore_ascii_case("tif"))
        })
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Tiff => "image/tiff",
            Self::Bmp => "image/bmp",
        }
    }

    pub async fn encode(
        self,
        texture: gdk::Texture,
        operations: Arc<Operations>,
        cancellable: gio::Cancellable,
    ) -> Result<Vec<u8>, Error> {
        self.encode_with_size(texture, operations, cancellable, None)
            .await
    }

    pub async fn encode_with_size(
        self,
        texture: gdk::Texture,
        operations: Arc<Operations>,
        cancellable: gio::Cancellable,
        resize: Option<Resize>,
    ) -> Result<Vec<u8>, Error> {
        let mut creator = Creator::new(self.mime_type().into()).await?;
        if let Some(size) = resize
            && !self.lossless()
        {
            creator
                .set_encoding_quality(size.quality)
                .map_err(|e| Error::other(&e.to_string()))?;
        }
        creator.cancellable(cancellable);

        // Work from the decoded texture, independent of zoom, display scale and
        // the preview background. The caller supplies any orientation changes.
        let creator = gio::spawn_blocking(move || -> Result<Creator, Error> {
            use gdk::MemoryFormat as Gdk;
            let high_depth = matches!(self, Self::Png | Self::Tiff);
            let (gdk_format, format) = match (high_depth, texture.format()) {
                (true, Gdk::R16g16b16) => (Gdk::R16g16b16, MemoryFormat::R16g16b16),
                (true, Gdk::R16g16b16a16 | Gdk::R16g16b16a16Premultiplied) => {
                    (Gdk::R16g16b16a16, MemoryFormat::R16g16b16a16)
                }
                (_, Gdk::R8g8b8 | Gdk::R16g16b16) => (Gdk::R8g8b8, MemoryFormat::R8g8b8),
                _ => (Gdk::R8g8b8a8, MemoryFormat::R8g8b8a8),
            };
            let mut downloader = gdk::TextureDownloader::new(&texture);
            downloader.set_format(gdk_format);
            let (bytes, stride) = downloader.download_bytes();
            let mut frame = self.edit_frame(
                texture.width() as u32,
                texture.height() as u32,
                stride,
                format,
                bytes.to_vec(),
                &operations,
            )?;
            if let Some(size) = resize {
                frame = frame.resized(size)?;
            }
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

impl OutputFrame {
    fn resized(mut self, size: Resize) -> Result<Self, Error> {
        if !size.fits(self.width) {
            return Err(Error::other("Invalid output dimensions"));
        }
        if (self.width, self.height) == (size.width, size.height) {
            return Ok(self);
        }
        let bytes = self.format.n_bytes().u32();
        let row = (self.width * bytes) as usize;
        let stride = self.stride as usize;
        if row != stride {
            for y in 1..self.height as usize {
                self.pixels
                    .copy_within(y * stride..y * stride + row, y * row);
            }
            self.pixels.truncate(row * self.height as usize);
        }
        let alpha = self.format.has_alpha();
        self.pixels = if bytes > 4 {
            // GTK and Glycin both use native-endian samples for 16-bit RGB(A).
            let samples = self
                .pixels
                .chunks_exact(2)
                .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
                .collect();
            drop(self.pixels);
            resample(samples, self.width, self.height, alpha, size)?
                .into_iter()
                .flat_map(u16::to_ne_bytes)
                .collect()
        } else {
            resample(self.pixels, self.width, self.height, alpha, size)?
        };
        self.width = size.width;
        self.height = size.height;
        self.stride = size.width * bytes;
        Ok(self)
    }
}

fn resample<T>(
    samples: Vec<T>,
    width: u32,
    height: u32,
    alpha: bool,
    size: Resize,
) -> Result<Vec<T>, Error>
where
    T: image::Primitive + Into<u64> + TryFrom<u64> + 'static,
    image::Rgb<T>: image::Pixel<Subpixel = T>,
    image::Rgba<T>: image::Pixel<Subpixel = T>,
{
    use image::imageops::{FilterType, resize};
    use image::{ImageBuffer, Rgb, Rgba};

    if !alpha {
        let input = ImageBuffer::<Rgb<T>, _>::from_raw(width, height, samples)
            .ok_or_else(|| Error::other("Invalid RGB frame"))?;
        return Ok(resize(&input, size.width, size.height, FilterType::Lanczos3).into_raw());
    }

    // Filter premultiplied colors so transparent pixels cannot tint edges.
    let mut input = ImageBuffer::<Rgba<T>, _>::from_raw(width, height, samples)
        .ok_or_else(|| Error::other("Invalid RGBA frame"))?;
    let max: u64 = T::DEFAULT_MAX_VALUE.into();
    for pixel in input.pixels_mut() {
        let alpha: u64 = pixel[3].into();
        for color in &mut pixel.0[..3] {
            *color = T::try_from(((*color).into() * alpha + max / 2) / max)
                .unwrap_or(T::DEFAULT_MAX_VALUE);
        }
    }
    let mut output = resize(&input, size.width, size.height, FilterType::Lanczos3);
    for pixel in output.pixels_mut() {
        let alpha: u64 = pixel[3].into();
        if alpha != 0 {
            for color in &mut pixel.0[..3] {
                *color = T::try_from(((*color).into() * max + alpha / 2) / alpha)
                    .unwrap_or(T::DEFAULT_MAX_VALUE);
            }
        }
    }
    Ok(output.into_raw())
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
    fn resize_skips_row_padding_and_handles_transparency() {
        let half = Resize {
            width: 1,
            height: 1,
            quality: 100,
        };
        let rgb = OutputFrame {
            width: 1,
            height: 2,
            stride: 4,
            format: MemoryFormat::R8g8b8,
            pixels: vec![13, 30, 50, 0, 13, 30, 50],
        };
        assert_eq!(rgb.resized(half).unwrap().pixels, [13, 30, 50]);

        let rgba = OutputFrame {
            width: 2,
            height: 1,
            stride: 8,
            format: MemoryFormat::R8g8b8a8,
            pixels: vec![255, 0, 0, 255, 0, 0, 255, 0],
        };
        let resized = rgba.resized(half).unwrap();
        assert_eq!(&resized.pixels[..3], &[255, 0, 0]);
        assert!((127..=128).contains(&resized.pixels[3]));
    }

    #[test]
    fn resize_preserves_sixteen_bit_samples() {
        let pixels: Vec<_> = [101u16, 30011, 65534]
            .into_iter()
            .flat_map(u16::to_ne_bytes)
            .collect();
        let frame = OutputFrame {
            width: 1,
            height: 1,
            stride: 6,
            format: MemoryFormat::R16g16b16,
            pixels: pixels.clone(),
        };
        let resized = frame
            .resized(Resize {
                width: 2,
                height: 1,
                quality: 100,
            })
            .unwrap();
        assert_eq!(resized.stride, 12);
        assert_eq!(resized.pixels, pixels.repeat(2));
    }

    #[test]
    fn reject_oversized_output_and_intermediate_buffers() {
        let size = Resize {
            width: 640,
            height: 4096,
            quality: 80,
        };
        assert!(size.fits(4096));
        assert!(!size.fits(32768));
        assert!(
            !Resize {
                width: 32768,
                ..size
            }
            .fits(640)
        );
        assert!(!Resize { height: 0, ..size }.fits(640));
    }

    #[test]
    fn output_extension_must_match_format() {
        assert!(Format::Jpeg.matches(Path::new("edited.JpG")));
        assert!(Format::Jpeg.matches(Path::new("edited.jpeg")));
        assert!(Format::Png.matches(Path::new("edited.PNG")));
        assert!(Format::Tiff.matches(Path::new("edited.Tif")));
        assert!(Format::Tiff.matches(Path::new("edited.tiff")));
        assert!(Format::Bmp.matches(Path::new("edited.BMP")));
        assert!(!Format::Jpeg.matches(Path::new("edited.png")));
        assert!(!Format::Png.matches(Path::new("edited.avif")));
        assert!(!Format::Png.matches(Path::new("edited")));
    }
}
