use egui::{Button, Color32, RichText, ScrollArea, Ui};
use tk_pie::{
    event::Half,
    niceview::{
        KeyboardDisplay,
        screen::{RenderError, Screen, ScreenState, WidgetKind, WidgetRenderer},
    },
};

const ERROR: Color32 = Color32::RED;

use crate::app::{
    gui::screen_editor::{
        edit_widgets::{EditWidget, render_error_message, show_widgets_list},
        preview::Preview,
    },
    serial::{ConnectionState, RESPONSE_TIMEOUT, ScreenReply, SerialState},
};

mod edit_widgets;
mod help;
mod preview;

pub struct ScreenEditor {
    widgets: Vec<EditWidget>,
    status: Option<String>,
    screen_state: ScreenState<'static>,
}

fn widget_kind_label(kind: &WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Text { .. } => "Text",
        WidgetKind::Icon { .. } => "Icon",
        WidgetKind::Rectangle { .. } => "Rectangle",
        WidgetKind::Bluetooth => "Bluetooth",
        WidgetKind::Usb => "USB",
        WidgetKind::Battery => "Battery",
        WidgetKind::Video => "Video",
    }
}

impl Default for ScreenEditor {
    fn default() -> Self {
        let mut editor = Self {
            widgets: Vec::new(),
            status: None,
            screen_state: ScreenState {
                last_switch: Some(3),
                layer: Some((0, 0)),
                ..ScreenState::new(Half::Left)
            },
        };
        editor.reset();
        editor
    }
}

impl ScreenEditor {
    /// Update that needs to be called each frame.
    /// Listens & replies to messages from the keyboard.
    pub fn update(&mut self, ctx: &egui::Context, serial: &mut SerialState) {
        if let Some(reply) = serial.screen_reply.take() {
            self.status = Some(match reply {
                ScreenReply::Loaded(screen) => {
                    self.load(&screen);
                    "Loaded from keyboard".into()
                }
                ScreenReply::Applied => "Screen applied".into(),
                ScreenReply::TimedOut => "No response from keyboard".into(),
            });
        }

        if serial.screen_pending.is_some() {
            ctx.request_repaint_after(RESPONSE_TIMEOUT);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, serial: &mut SerialState) {
        // Must be before the central panel in order to render above rather than below it (and be hidden).
        egui::Panel::right("screen_help")
            .resizable(true)
            .size_range(200.0..=400.0)
            .show(ui, |ui| {
                help::show_help(ui, &self.screen_state);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                self.show_preview(ui);
                show_widgets_list(ui, &mut self.widgets);
                self.show_actions(ui, serial);
            });
        });
    }

    fn reset(&mut self) {
        self.load(&Screen::new());
    }

    fn load(&mut self, screen: &Screen) {
        self.widgets = screen
            .widgets
            .iter()
            .cloned()
            .map(EditWidget::new)
            .collect();
    }

    /// The screen to show or upload.
    /// Returns `None` if any widget is invalid, for any reason.
    fn screen(&self) -> Option<Screen> {
        if self.widgets.iter().any(|item| item.error.is_some()) {
            return None;
        }

        Some(self.drawn_screen())
    }

    /// Returns a fresh screen with the latest valid versions of each widget.
    fn drawn_screen(&self) -> Screen {
        let mut screen = Screen::default();
        for item in &self.widgets {
            let _ = screen.widgets.push(item.widget.clone());
        }
        screen
    }

    fn show_preview(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.screen_state.half, Half::Left, "Left");
            ui.selectable_value(&mut self.screen_state.half, Half::Right, "Right");
        });

        match self.render_preview() {
            Ok(preview) => preview.paint(ui),
            Err(error) => {
                ui.label(RichText::new(render_error_message(error)).color(ERROR));
            }
        }
    }

    fn render_preview(&self) -> Result<Preview, RenderError> {
        let mut preview = Preview::new();
        preview.fill_white();

        preview
            .render_screen(&self.drawn_screen(), &self.screen_state)
            .map(|()| preview)
    }

    fn show_actions(&mut self, ui: &mut Ui, serial: &mut SerialState) {
        let connected = serial.connection == ConnectionState::Connected;
        let busy = serial.screen_pending.is_some();

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Reset to default").clicked() {
                self.reset();
                self.status = None;
            }

            if ui
                .add_enabled(connected && !busy, Button::new("Load from keyboard"))
                .clicked()
            {
                serial.request_screen();
                self.status = Some("Requesting screen...".into());
            }

            let uploadable = connected && !busy && self.screen().is_some();
            if ui
                .add_enabled(uploadable, Button::new("Upload screen"))
                .clicked()
                && let Some(screen) = self.screen()
            {
                serial.upload_screen(screen);
                self.status = Some("Uploading...".into());
            }
        });

        if let Some(status) = &self.status {
            ui.label(status);
        }
    }
}
