// Copyright (c) 2024-2026 Sophie Herold
// Copyright (c) 2025 Abhinandan Thakur
// Copyright (c) 2026 Maximiliano Sandoval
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

use adw::prelude::*;
use anyhow::Context;

use super::{LpImage, LpImageWindow, LpWindow};
use crate::decoder::formats::Svg;
use crate::deps::*;
use crate::editing::export::Format;
use crate::util::gettext::*;
use crate::util::root::ParentWindow;

impl LpImageWindow {
    pub(super) async fn save_as(&self) {
        let Some(image) = self.image_view().current_image() else {
            return;
        };
        let Some(source) = image.file() else {
            return;
        };
        let window = self.window();
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Save As")),
            Some(&gettext("Choose a format for the copy.")),
        );
        dialog.add_response("cancel", &gettext("Cancel"));
        dialog.add_response("jpeg", &gettext("Save as _JPEG…"));
        dialog.add_response("png", &gettext("Save as _PNG…"));
        dialog.set_close_response("cancel");

        let format = match dialog.choose_future(Some(self)).await.as_str() {
            "jpeg" => Format::Jpeg,
            "png" => Format::Png,
            _ => return,
        };
        let Ok(destination) = window.choose_copy(&source, Some(format), false).await else {
            return;
        };

        // Let the save finish even if the last window closes during encoding.
        let _hold = window.application().map(|app| app.hold());
        match image.write_copy(&source, &destination, format).await {
            Ok(()) => window.show_toast(&gettext("Image saved"), adw::ToastPriority::Normal),
            Err(err) => window.show_copy_error(&err.to_string()),
        }
    }
}

impl LpImage {
    async fn write_copy(
        &self,
        source: &gio::File,
        destination: &gio::File,
        format: Format,
    ) -> anyhow::Result<()> {
        let orientation = self.display_orientation();
        let unchanged = self.metadata().mime_type().as_deref() == Some(format.mime_type())
            && orientation == self.metadata().orientation();
        let data = if unchanged {
            // Preserve metadata and avoid another lossy JPEG encoding.
            source.load_bytes_future().await?.0
        } else {
            let texture = if self.metadata().is_svg() {
                let (width, height) = self.image_size();
                Svg::render_print(source, width, height).await?
            } else {
                self.full_texture()
                    .context("Missing full-resolution image")?
            };
            let operations = glycin::Operations::new_orientation(orientation);
            let pixels = format
                .encode(texture, operations.into(), gio::Cancellable::new())
                .await?;
            glib::Bytes::from_owned(pixels)
        };

        destination
            .replace_contents_future(data, None, true, gio::FileCreateFlags::REPLACE_DESTINATION)
            .await
            .map_err(|(_, err)| err)?;
        Ok(())
    }
}

// GFile equality only compares paths. The original may also be reachable
// through a symlinked directory, or under a different name on the same volume.
async fn same_file(source: &gio::File, destination: &gio::File) -> bool {
    async fn file_id(file: &gio::File) -> Option<glib::GString> {
        file.query_info_future(
            gio::FILE_ATTRIBUTE_ID_FILE,
            gio::FileQueryInfoFlags::NONE,
            glib::Priority::DEFAULT,
        )
        .await
        .ok()?
        .attribute_string(gio::FILE_ATTRIBUTE_ID_FILE)
    }

    source.equal(destination)
        || match file_id(destination).await {
            Some(id) => file_id(source).await == Some(id),
            None => false,
        }
}

impl LpWindow {
    pub(super) fn show_copy_error(&self, message: &str) {
        // A window toast would be obscured by the Resize dialog.
        let dialog = adw::AlertDialog::new(Some(&gettext("Failed to Save Image")), Some(message));
        dialog.add_response("close", &gettext("_Close"));
        dialog.present(Some(self));
    }

    pub(super) async fn choose_copy(
        &self,
        current_file: &gio::File,
        format: Option<Format>,
        edited: bool,
    ) -> Result<gio::File, ()> {
        let file_dialog = gtk::FileDialog::new();
        if let Some(format) = format {
            let filter = gtk::FileFilter::new();
            filter.add_mime_type(format.mime_type());
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            file_dialog.set_filters(Some(&filters));
            file_dialog.set_default_filter(Some(&filter));
        }
        if let (Some(parent), Some(basename)) = (current_file.parent(), current_file.basename())
            && let Some(stem) = basename.file_stem()
        {
            let extension = format
                .map(|f| std::ffi::OsStr::new(f.extension()))
                .or_else(|| basename.extension());
            for i in (if edited { 1 } else { 0 })..=20 {
                let mut name = stem.to_os_string();
                if edited {
                    // Translators: Filename suffix, {} is replaced by a number
                    name.push(ngettext(" (Edited)", " (Edited {})", i));
                } else if i > 0 {
                    // Translators: Filename suffix, {} is replaced by a number
                    name.push(ngettext(" (Copy)", " (Copy {})", i));
                }
                if let Some(ext) = extension {
                    name.push(".");
                    name.push(ext);
                }
                let file = parent.child(name);
                if i == 20
                    || file
                        .query_info_future(
                            gio::FILE_ATTRIBUTE_STANDARD_NAME,
                            gio::FileQueryInfoFlags::NONE,
                            glib::Priority::DEFAULT,
                        )
                        .await
                        .is_err()
                {
                    file_dialog.set_initial_file(Some(&file));
                    break;
                }
            }
        }

        let new_file = file_dialog.save_future(Some(self)).await.map_err(|err| {
            if !err.matches(gtk::DialogError::Dismissed)
                && !err.matches(gtk::DialogError::Cancelled)
            {
                self.show_copy_error(&err.to_string());
            }
        })?;
        if same_file(current_file, &new_file).await {
            self.show_copy_error(&gettext(
                "Choose a different file to keep the original image.",
            ));
            return Err(());
        }
        if let Some(format) = format
            && !new_file
                .basename()
                .is_some_and(|name| format.matches(&name))
        {
            let message = match format {
                Format::Jpeg => gettext("Choose a different file with a .jpg or .jpeg extension."),
                Format::Png => gettext("Choose a different file with a .png extension."),
                Format::Tiff => gettext("Choose a different file with a .tif or .tiff extension."),
                Format::Bmp => gettext("Choose a different file with a .bmp extension."),
            };
            self.show_copy_error(&message);
            return Err(());
        }

        Ok(new_file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_rejects_an_alias_of_the_original() {
        let (source, _stream) = gio::File::new_tmp(Some("imageviewer-XXXXXX")).unwrap();
        let path = source.path().unwrap();
        let alias = path.with_extension("alias");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        let destination = gio::File::for_path(&alias);
        glib::MainContext::new().block_on(async {
            assert!(same_file(&source, &source).await);
            assert!(same_file(&source, &destination).await);
            assert!(same_file(&destination, &source).await);
            std::fs::remove_file(&alias).unwrap();
            assert!(!same_file(&source, &destination).await);
        });
        std::fs::remove_file(path).unwrap();
    }
}
