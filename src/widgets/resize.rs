// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gufo::common::orientation::{Orientation, Rotation};

use super::{LpImage, LpImageWindow};
use crate::decoder::formats::Svg;
use crate::deps::*;
use crate::editing::export::{Format, Resize};
use crate::util::gettext::*;
use crate::util::root::ParentWindow;

struct Controls {
    unit: gtk::DropDown,
    entries: [gtk::Entry; 2],
    labels: [gtk::Label; 2],
    linked: gtk::ToggleButton,
    format: gtk::DropDown,
    quality_box: gtk::Box,
    quality: gtk::Scale,
    quality_label: gtk::Label,
    new: [gtk::Label; 3],
    save: gtk::Button,
    updating: Cell<bool>,
    jpeg_quality: Cell<u8>,
    source: gio::File,
    original: [u32; 2],
    texture: Option<gdk::Texture>,
    orientation: Orientation,
    revision: Cell<u64>,
    worker: async_lock::Mutex<()>,
    encoded: RefCell<Option<glib::Bytes>>,
    cancellable: gio::Cancellable,
}

fn dimensions([w, h]: [u32; 2]) -> String {
    gettext_f("{} × {} px", [w, h])
}

fn transpose(orientation: Orientation) -> bool {
    matches!(orientation.rotate(), Rotation::_90 | Rotation::_270)
}

fn summary_row(grid: &gtk::Grid, row: i32, values: [String; 3]) -> [gtk::Label; 3] {
    std::array::from_fn(|i| {
        let label = gtk::Label::new(Some(&values[i]));
        label.set_xalign(if i == 0 { 0. } else { 1. });
        label.set_hexpand(i == 0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars([8, 6, 4][i]);
        grid.attach(&label, i as i32 + 1, row, 1, 1);
        label
    })
}

pub(super) fn present(parent: &LpImageWindow, image: &LpImage) {
    let Some(source) = image.file() else { return };
    let orientation = image.display_orientation();
    let texture = image.full_texture();
    let (width, height) = match &texture {
        Some(t) => (t.width(), t.height()),
        None if image.metadata().is_svg() => image.image_size(),
        None => return,
    };
    let mut original = [width as u32, height as u32];
    if transpose(orientation) {
        original.swap(0, 1);
    }
    let ui = gtk::Builder::from_string(include_str!("resize.ui"));
    let dialog = ui.object::<adw::Dialog>("dialog").unwrap();
    let summary = ui.object::<gtk::Grid>("summary").unwrap();
    let ext = source.basename().and_then(|path| {
        path.extension()
            .map(|s| format!(".{}", s.to_string_lossy()))
    });
    summary_row(
        &summary,
        0,
        [
            dimensions(original),
            image.metadata().file_size().unwrap_or_else(|| "—".into()),
            ext.unwrap_or_else(|| "—".into()),
        ],
    );

    let state = Rc::new(Controls {
        unit: ui.object("unit").unwrap(),
        entries: [ui.object("width").unwrap(), ui.object("height").unwrap()],
        labels: [
            ui.object("width_label").unwrap(),
            ui.object("height_label").unwrap(),
        ],
        linked: ui.object("linked").unwrap(),
        format: ui.object("format").unwrap(),
        quality_box: ui.object("quality_box").unwrap(),
        quality: ui.object("quality").unwrap(),
        quality_label: ui.object("quality_label").unwrap(),
        new: summary_row(&summary, 1, Default::default()),
        save: ui.object("save").unwrap(),
        updating: Cell::new(false),
        jpeg_quality: Cell::new(80),
        source,
        original,
        texture,
        orientation,
        revision: Cell::new(0),
        worker: Default::default(),
        encoded: RefCell::default(),
        cancellable: gio::Cancellable::new(),
    });
    let formats = Format::ALL.map(|f| match f {
        Format::Jpeg => "JPEG",
        Format::Png => "PNG",
        Format::Tiff => "TIFF",
        Format::Bmp => "BMP",
    });
    state
        .format
        .set_model(Some(&gtk::StringList::new(&formats)));
    let mime = image.metadata().mime_type();
    if let Some(i) = Format::ALL
        .iter()
        .position(|f| Some(f.mime_type()) == mime.as_deref())
    {
        state.format.set_selected(i as u32);
    }
    state.show_dimensions(original);
    state.update_quality();
    state.refresh();
    for (i, entry) in state.entries.iter().enumerate() {
        entry.connect_changed(glib::clone!(
            #[weak]
            state,
            move |_| state.dimension_changed(i)
        ));
    }
    state.unit.connect_selected_notify(glib::clone!(
        #[weak]
        state,
        move |_| {
            // The text still uses the previous unit.
            let size = state.size(!state.percent()).unwrap_or(state.original);
            state.show_dimensions(size);
            state.refresh();
        }
    ));
    state.linked.connect_toggled(glib::clone!(
        #[weak]
        state,
        move |button| {
            if button.is_active() {
                state.dimension_changed(0);
            }
        }
    ));
    state.format.connect_selected_notify(glib::clone!(
        #[weak]
        state,
        move |_| {
            state.update_quality();
            state.refresh();
        }
    ));
    state.quality.connect_value_changed(glib::clone!(
        #[weak]
        state,
        move |slider| {
            if !state.updating.get() {
                state.jpeg_quality.set(slider.value().round() as u8);
                state.update_quality();
                state.refresh();
            }
        }
    ));
    dialog.set_default_widget(Some(&state.save));
    dialog.set_focus(Some(&state.entries[0]));
    state.entries[0].select_region(0, -1);
    ui.object::<gtk::Button>("cancel")
        .unwrap()
        .connect_clicked(glib::clone!(
            #[weak]
            dialog,
            move |_| {
                dialog.close();
            }
        ));
    state.save.connect_clicked(glib::clone!(
        #[weak]
        state,
        #[weak]
        dialog,
        move |_| {
            dialog.set_can_close(false);
            dialog.set_sensitive(false);
            glib::spawn_future_local(async move {
                state.save_copy(&dialog).await;
                dialog.set_can_close(true);
                dialog.set_sensitive(true);
            });
        }
    ));
    dialog.connect_closed(move |_| state.cancellable.cancel());
    dialog.present(Some(parent));
}

fn parse_value(text: &str, percent: bool) -> Option<f64> {
    let text = text.trim();
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || (percent && matches!(c, '.' | ',')))
    {
        return None;
    }
    let n: f64 = text.replace(',', ".").parse().ok()?;
    (n.is_finite() && n > 0.).then_some(n)
}

fn to_pixels(value: f64, original: u32, percent: bool) -> u32 {
    if percent {
        (value * f64::from(original) / 100.).round().max(1.) as u32
    } else {
        value as u32
    }
}

fn linked_value(value: f64, from: u32, to: u32, percent: bool) -> f64 {
    if percent {
        value
    } else {
        (value * f64::from(to) / f64::from(from)).round().max(1.)
    }
}

impl Controls {
    fn percent(&self) -> bool {
        self.unit.selected() == 1
    }

    fn format(&self) -> Format {
        Format::ALL[self.format.selected() as usize]
    }

    fn size(&self, percent: bool) -> Option<[u32; 2]> {
        let mut size = self.original;
        for (value, entry) in size.iter_mut().zip(&self.entries) {
            *value = to_pixels(parse_value(&entry.text(), percent)?, *value, percent);
        }
        Some(size)
    }

    fn show_dimensions(&self, size: [u32; 2]) {
        self.updating.set(true);
        let labels = if self.percent() {
            [gettext("_Width (%)"), gettext("_Height (%)")]
        } else {
            [gettext("_Width (px)"), gettext("_Height (px)")]
        };
        for (i, n) in size.into_iter().enumerate() {
            self.labels[i].set_label(&labels[i]);
            let value = if self.percent() {
                let pct = f64::from(n) * 100. / f64::from(self.original[i]);
                (pct * 10000.).round() / 10000.
            } else {
                f64::from(n)
            };
            self.entries[i].set_text(&value.to_string());
        }
        self.updating.set(false);
    }

    fn dimension_changed(self: &Rc<Self>, i: usize) {
        if self.updating.get() {
            return;
        }
        if self.linked.is_active()
            && let Some(n) = parse_value(&self.entries[i].text(), self.percent())
        {
            let other = linked_value(n, self.original[i], self.original[1 - i], self.percent());
            self.updating.set(true);
            self.entries[1 - i].set_text(&other.to_string());
            self.updating.set(false);
        }
        self.refresh();
    }

    fn update_quality(&self) {
        let lossless = self.format().lossless();
        let q = if lossless {
            100
        } else {
            self.jpeg_quality.get()
        };
        self.updating.set(true);
        self.quality_box.set_sensitive(!lossless);
        self.quality.set_value(f64::from(q));
        let label = match q {
            100 => gettext("100%"),
            80.. => gettext_f("{}% (High)", [q]),
            50.. => gettext_f("{}% (Medium)", [q]),
            _ => gettext_f("{}% (Low)", [q]),
        };
        self.quality_label.set_text(&label);
        self.updating.set(false);
    }

    fn refresh(self: &Rc<Self>) {
        let revision = self.revision.get() + 1;
        self.revision.set(revision);
        self.encoded.take();
        self.save.set_sensitive(false);
        let format = self.format();
        self.new[2].set_text(&format!(".{}", format.extension()));
        self.new[1].set_text("—");
        self.new[1].set_tooltip_text(None);
        let Some([width, height]) = self.size(self.percent()) else {
            self.new[0].set_text(&gettext("Invalid size"));
            return;
        };
        let size = Resize {
            width,
            height,
            quality: self.quality.value() as u8,
        };
        if !size.fits(self.original[0]) {
            self.new[0].set_text(&gettext("Too large"));
            return;
        }
        self.new[0].set_text(&dimensions([width, height]));
        self.new[1].set_text("…");

        // Debounce typing and serialize full-frame jobs. Only the latest result
        // can enable Save, and the same bytes are reused for the actual file.
        glib::timeout_add_local_once(
            Duration::from_millis(300),
            glib::clone!(
                #[weak(rename_to=state)]
                self,
                move || {
                    if state.revision.get() == revision {
                        glib::spawn_future_local(state.preview(revision, format, size));
                    }
                }
            ),
        );
    }

    async fn preview(self: Rc<Self>, revision: u64, format: Format, size: Resize) {
        let _lock = self.worker.lock().await;
        if self.cancellable.is_cancelled() || self.revision.get() != revision {
            return;
        }
        let result = self.encode(format, size).await;
        if self.cancellable.is_cancelled() || self.revision.get() != revision {
            return;
        }
        match result {
            Ok(data) => {
                self.new[1].set_text(&glib::format_size(data.len() as u64));
                self.new[1].set_tooltip_text(Some(&gettext_f("{} bytes", [data.len()])));
                self.encoded.replace(Some(glib::Bytes::from_owned(data)));
                self.save.set_sensitive(true);
            }
            Err(err) => {
                self.new[1].set_text(&gettext("Failed"));
                self.new[1].set_tooltip_text(Some(&err.to_string()));
                tracing::warn!("Failed to resize image: {err}");
            }
        }
    }

    async fn encode(&self, format: Format, size: Resize) -> anyhow::Result<Vec<u8>> {
        let texture = match &self.texture {
            Some(texture) => texture.clone(),
            None => {
                // Vector images can be rendered directly at their target size.
                let mut dims = [size.width as i32, size.height as i32];
                if transpose(self.orientation) {
                    dims.swap(0, 1);
                }
                Svg::render_print(&self.source, dims[0], dims[1]).await?
            }
        };
        let operations = glycin::Operations::new_orientation(self.orientation);
        Ok(format
            .encode_with_size(
                texture,
                operations.into(),
                self.cancellable.clone(),
                Some(size),
            )
            .await?)
    }

    async fn save_copy(&self, dialog: &adw::Dialog) {
        let Some(window) = dialog.try_window() else {
            return;
        };
        let Some(data) = self.encoded.borrow().clone() else {
            return;
        };
        let Ok(destination) = window
            .choose_copy(&self.source, Some(self.format()), false)
            .await
        else {
            return;
        };
        let _hold = window.application().map(|app| app.hold());
        let result = destination
            .replace_contents_future(data, None, true, gio::FileCreateFlags::REPLACE_DESTINATION)
            .await;
        match result {
            Ok(_) => {
                dialog.force_close();
                window.show_toast(&gettext("Image saved"), adw::ToastPriority::Normal);
            }
            Err((_, err)) => window.show_copy_error(&err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_aspect_ratio() {
        assert_eq!(linked_value(320., 640, 420, false), 210.);
        assert_eq!(linked_value(50., 640, 420, true), 50.);
        assert_eq!(to_pixels(12.5, 640, true), 80);
        assert_eq!(to_pixels(0.1, 100, true), 1);
        assert_eq!(parse_value("12,5", true), Some(12.5));
        for text in ["", "-1", "0", "1.5", "NaN", "1e10"] {
            assert_eq!(parse_value(text, false), None);
        }
    }
}
