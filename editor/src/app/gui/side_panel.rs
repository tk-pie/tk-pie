use egui::{
    Button, Color32, RichText, ScrollArea, Sense, Slider, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use tk_pie::{
    button_layout::ButtonLayout,
    layer::{Layer, Layers},
};
use tokio::{sync::oneshot, task::spawn_blocking};

use crate::app::{
    edit_mode::EditModeWrapper,
    layouts::{Layout, Layouts},
    mat::Mat,
    ron_utils::RonEdit,
    serial::{ConnectionState, RESPONSE_TIMEOUT, SerialState, UploadState, scan_for_serial},
};

use super::GuiSettings;

pub fn side_panel(
    ui: &mut egui::Ui,
    serial: &mut SerialState,
    gui_settings: &mut GuiSettings,
    edit_mode: &mut EditModeWrapper,
    layouts: &mut Layouts,
) {
    let GuiSettings { u1, margin } = gui_settings;

    egui::Panel::left("side_panel")
        .resizable(true)
        .size_range(250.0..=500.0)
        .show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Side Panel");

                sidepanel_serial(ui, serial, layouts);

                ui.label("u1");
                ui.add(Slider::new(u1, 20.0..=150.0));
                ui.label("margin");
                ui.add(Slider::new(margin, 0.0..=0.4));

                if ui.button("Edit mode").clicked() {
                    edit_mode.toggle_edit_mode();
                }

                layouts_input(layouts, ui);
            });
        });
}

fn sidepanel_serial(ui: &mut Ui, serial: &mut SerialState, layouts: &mut Layouts) {
    let (color, label) = match serial.connection {
        ConnectionState::Disconnected => (Color32::GRAY, "Not connected"),
        ConnectionState::Connecting => (Color32::YELLOW, "Connecting…"),
        ConnectionState::Connected => (Color32::GREEN, "Connected"),
        ConnectionState::Unresponsive => (Color32::GRAY, "Not responding"),
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter()
            .rect_stroke(rect, 0.0, Stroke::new(1.5, color), StrokeKind::Inside);
        ui.label(label);
    });

    if serial.connection == ConnectionState::Connecting
        || matches!(serial.upload, UploadState::Pending(..))
    {
        ui.ctx().request_repaint_after(RESPONSE_TIMEOUT);
    }

    ui.collapsing("Serial", |ui| {
        if ui.button("scan for serial device").clicked() && serial.scan_task.is_none() {
            let (tx, rx) = oneshot::channel();
            let ctx = ui.ctx().clone();
            spawn_blocking(move || {
                let r = scan_for_serial().map_err(|e| e.to_string());
                let _ = tx.send(r);
                ctx.request_repaint();
            });

            serial.scan_task = Some(rx);
        }

        if serial.scan_task.is_some() {
            ui.label("Scanning...");
        }

        let devs = serial.dev.clone();
        match devs {
            Ok(Some(dev)) => {
                if serial.reader.is_none() && ui.button(format!("Connect to {dev:?}")).clicked() {
                    serial.connect(dev, ui.ctx().clone());
                };
            }
            Ok(None) => {
                ui.label("No devices found.");
            }
            Err(mut e) => {
                ui.code_editor(&mut e);
            }
        }

        let connected = serial.connection == ConnectionState::Connected;
        let editor_layers = layouts.active.to_layers();
        let differs = serial
            .device_layers
            .as_ref()
            .is_some_and(|device| *device != editor_layers);

        if connected && differs {
            ui.label(RichText::new("Keyboard layers differ from the editor").color(Color32::RED));
        }

        ui.horizontal(|ui| {
            if ui
                .add_enabled(connected, Button::new("Upload layers"))
                .clicked()
            {
                serial.upload(editor_layers);
            }

            if connected
                && differs
                && ui.button("Load from keyboard").clicked()
                && let Some(device) = serial.device_layers.clone()
            {
                load_layers(&mut layouts.active, device);
            }
        });

        match &serial.upload {
            UploadState::Idle => {}
            UploadState::Pending(..) => {
                ui.label("Uploading...");
            }
            UploadState::Applied => {
                ui.label("Layers applied");
            }
        }

        if let Some(error) = &serial.error {
            ui.label(RichText::new(error).color(Color32::RED));
        }

        ui.label("Logs");
        ScrollArea::both().show(ui, |ui| {
            for log in &serial.logs {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(&log.level);
                        ui.label(&log.message);
                    });
                });
            }
        })
    });
}

fn load_layers(layout: &mut Layout, layers: Layers) {
    let rows: Vec<Vec<RonEdit<Layer>>> = layers
        .into_iter()
        .map(|row| row.into_iter().map(RonEdit::new).collect())
        .collect();
    layout.layers = Mat::from_rows(rows);
}

fn layouts_input(layout: &mut Layouts, ui: &mut Ui) {
    ui.collapsing("Current layout", |ui| {
        let Layout {
            name,
            button_layout,
            layers,
        } = &mut layout.active;

        ui.text_edit_singleline(name);

        layout_input(button_layout, ui);

        layers_input(layers, ui);

        if ui.button("Add layer row").clicked() {
            layers.push_row(RonEdit::default());
        }

        ui.menu_button("Delete layer row", |ui| {
            for r in 0..layers.height() {
                if ui.button(format!("row {r}")).clicked() {
                    layers.remove_row(r);
                }
            }
        });

        if ui.button("Add layer column").clicked() {
            layers.push_col(RonEdit::default());
        }

        ui.menu_button("Delete layer column", |ui| {
            for c in 0..layers.width() {
                if ui.button(format!("column {c}")).clicked() {
                    layers.remove_col(c);
                }
            }
        });
    });

    ui.collapsing("Alternative layouts", |ui| {
        if layout.alternatives.is_empty() {
            ui.label("No alternative layouts");
        } else {
            for (num, alt) in layout.alternatives.iter().enumerate() {
                ui.label(format!("{num} - {}", alt.name));
            }
        }

        ui.menu_button("Change active", |ui| {
            for num in 0..layout.alternatives.len() {
                if ui.button(format!("layout {num}")).clicked() {
                    let new = layout.alternatives.remove(num);
                    let old = layout.switch_active(new);
                    layout.alternatives.push(old);
                }
            }
        });

        if ui.button("Add layout").clicked() {
            layout.alternatives.push(Layout::default());
        };

        ui.menu_button("Duplicate layout", |ui| {
            if ui.button("active layout").clicked() {
                let new = layout.active.duplicate();
                layout.alternatives.push(new);
            }
            for num in 0..layout.alternatives.len() {
                if ui.button(format!("layout {num}")).clicked() {
                    let new = layout.alternatives[num].duplicate();
                    layout.alternatives.push(new);
                }
            }
        });

        ui.menu_button("Remove layout", |ui| {
            for num in 0..layout.alternatives.len() {
                if ui.button(format!("layout {num}")).clicked() {
                    layout.alternatives.remove(num);
                }
            }
        });
    });
}

fn layout_input(layout: &mut RonEdit<ButtonLayout>, ui: &mut Ui) {
    ui.collapsing("Layout", |ui| {
        if ui
            .add(TextEdit::multiline(&mut layout.ron).code_editor())
            .changed()
        {
            layout.error.clear();
            match ron::from_str(&layout.ron) {
                Ok(new) => layout.t = new,
                Err(e) => layout.error = e.to_string(),
            }
        }

        if !layout.error.is_empty() {
            ui.add(
                TextEdit::multiline(&mut layout.error)
                    .interactive(false)
                    .text_color(Color32::RED),
            );
        }
    });
}

fn layers_input(layers: &mut Mat<RonEdit<Layer>>, ui: &mut Ui) {
    for x in 0..layers.width() {
        for y in 0..layers.height() {
            let layer = layers.get_mut(x, y).unwrap();
            ui.collapsing(format!("Layer {x},{y}"), |ui| {
                if ui
                    .add(TextEdit::multiline(&mut layer.ron).code_editor())
                    .changed()
                {
                    layer.error.clear();
                    match ron::from_str(&layer.ron) {
                        Ok(new) => layer.t = new,
                        Err(e) => layer.error = e.to_string(),
                    }
                }

                if !layer.error.is_empty() {
                    ui.add(
                        TextEdit::multiline(&mut layer.error)
                            .interactive(false)
                            .text_color(Color32::RED),
                    );
                }
            });
        }
    }
}
