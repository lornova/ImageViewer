// Copyright (c) 2023, 2025 Sophie Herold
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.
//
// SPDX-License-Identifier: GPL-3.0-or-later

mod glycin_proxy;
mod svg;

pub use glycin_proxy::Glycin;
pub use svg::{RSVG_MAX_SIZE, Svg};

use super::{DecoderUpdate, UpdateSender};

/// GTK 4.14 accepts the decoded pixels directly, but has no GdkColorState.
/// Glycin still converts embedded ICC profiles to sRGB by default.
fn texture(frame: &glycin::Frame) -> gtk::gdk::Texture {
    use glycin::MemoryFormat as Source;
    use gtk::gdk::{MemoryFormat as Target, MemoryTexture};
    use gtk::prelude::*;

    let format = match frame.memory_format() {
        Source::B8g8r8a8Premultiplied => Target::B8g8r8a8Premultiplied,
        Source::A8r8g8b8Premultiplied => Target::A8r8g8b8Premultiplied,
        Source::R8g8b8a8Premultiplied => Target::R8g8b8a8Premultiplied,
        Source::B8g8r8a8 => Target::B8g8r8a8,
        Source::A8r8g8b8 => Target::A8r8g8b8,
        Source::R8g8b8a8 => Target::R8g8b8a8,
        Source::A8b8g8r8 => Target::A8b8g8r8,
        Source::R8g8b8 => Target::R8g8b8,
        Source::B8g8r8 => Target::B8g8r8,
        Source::R16g16b16 => Target::R16g16b16,
        Source::R16g16b16a16Premultiplied => Target::R16g16b16a16Premultiplied,
        Source::R16g16b16a16 => Target::R16g16b16a16,
        Source::R16g16b16Float => Target::R16g16b16Float,
        Source::R16g16b16a16Float => Target::R16g16b16a16Float,
        Source::R32g32b32Float => Target::R32g32b32Float,
        Source::R32g32b32a32FloatPremultiplied => Target::R32g32b32a32FloatPremultiplied,
        Source::R32g32b32a32Float => Target::R32g32b32a32Float,
        Source::G8a8Premultiplied => Target::G8a8Premultiplied,
        Source::G8a8 => Target::G8a8,
        Source::G8 => Target::G8,
        Source::G16a16Premultiplied => Target::G16a16Premultiplied,
        Source::G16a16 => Target::G16a16,
        Source::G16 => Target::G16,
    };

    MemoryTexture::new(
        frame.width().try_into().expect("Glycin validated width"),
        frame.height().try_into().expect("Glycin validated height"),
        format,
        &frame.buf_bytes(),
        frame.stride() as usize,
    )
    .upcast()
}
