use egui::{Button, Color32, ComboBox, DragValue, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use tk_pie::{
    event::Half,
    niceview::{
        DISP_HEIGHT, DISP_WIDTH, Icon, KeyboardDisplay, TextVariant,
        color::Color,
        screen::{
            MAX_WIDGETS, RenderError, Screen, ScreenState, Template, Widget, WidgetKind,
            WidgetRenderer,
        },
    },
};

use crate::app::serial::{ConnectionState, RESPONSE_TIMEOUT, ScreenReply, SerialState};

/// Screen pixels to editor pixels.
const SCALE: f32 = 4.0;
const WHITE: Color32 = Color32::from_rgb(160, 230, 180);
const BLACK: Color32 = Color32::from_rgb(20, 40, 30);
const ERROR: Color32 = Color32::RED;

const TEXT_VARIANTS: [TextVariant; 3] = [
    TextVariant::Regular,
    TextVariant::Large,
    TextVariant::LargeBold,
];

pub struct ScreenEditor {
    half: Half,
    widgets: Vec<EditWidget>,
    status: Option<String>,
}

/// An editable widget.
#[derive(Debug, Clone)]
struct EditWidget {
    widget: Widget,
    widget_data: EditWidgetData,
    error: Option<&'static str>,
}

impl EditWidget {
    fn new(widget: Widget) -> Self {
        let edit_data = EditWidgetData::from_kind(&widget.kind);
        Self {
            widget,
            widget_data: edit_data,
            error: None,
        }
    }
}

// TODO: Consider if there's a better solution to this.
/// "Duplicate" data type of Widget kind in the sense that each case represents
/// an intermediate, editable state for a widget kind.
/// Multiple WidgetKinds can correspond to the same EditWidgetData type.
/// Used to allow having invalid states whilst editing but not in the final Widget.
#[derive(Debug, Clone)]
enum EditWidgetData {
    Text(String),
    None,
}

impl EditWidgetData {
    fn from_kind(kind: &WidgetKind) -> Self {
        match kind {
            WidgetKind::Text { .. } => Self::Text(String::new()),
            _ => Self::None,
        }
    }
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

fn error_message(error: RenderError) -> &'static str {
    match error {
        RenderError::UnclosedToken => "A '{' has no matching '}'.",
        RenderError::UnknownToken => "Unknown token. Use {half}, {switch}, {layer} or {battery}.",
        RenderError::TextTooLong => "The text is too long.",
        RenderError::TooManyParts => "The text has too many tokens.",
        RenderError::MissingValue => "",
    }
}

/// A display that keeps its pixels in memory, so the preview is drawn by the same code as the
/// keyboard. `true` is white.
struct Preview {
    pixels: [[bool; DISP_HEIGHT]; DISP_WIDTH],
}

impl KeyboardDisplay for Preview {
    async fn clear_display(&mut self) {
        self.fill_white();
    }

    async fn flush(&mut self) {}

    fn fill_white(&mut self) {
        self.pixels = [[true; DISP_HEIGHT]; DISP_WIDTH];
    }

    fn draw_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x < DISP_WIDTH && y < DISP_HEIGHT {
            self.pixels[x][y] = matches!(color, Color::White);
        }
    }

    async fn write(&mut self, _data: &[u8]) {}
}

impl Default for ScreenEditor {
    fn default() -> Self {
        let mut editor = Self {
            half: Half::Left,
            widgets: Vec::new(),
            status: None,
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
                self.show_help(ui);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                self.show_preview(ui);
                self.show_widgets(ui);
                self.show_actions(ui, serial);
            });
        });
    }

    fn show_help(&self, ui: &mut Ui) {
        let state = sample_state(self.half);

        ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Text templates");
            ui.label(
                "Text widgets can contain template values in curly braces. Each token is replaced with \
                 its value when the screen is drawn.",
            );
            ui.add_space(4.0);
            ui.label("Example: \"Switch {switch} on layer {layer}\" shows \"Switch 3 on layer 0,0\".");

            ui.add_space(8.0);
            ui.strong("Tokens");
            egui::Grid::new("screen_tokens")
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Token");
                    ui.label("Description");
                    ui.label("Sample value");
                    ui.end_row();
                    for (token, meaning) in TOKENS {
                        ui.monospace(token);
                        ui.label(meaning);
                        ui.label(expand_sample(token, &state));
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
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
            ui.selectable_value(&mut self.half, Half::Left, "Left");
            ui.selectable_value(&mut self.half, Half::Right, "Right");
        });

        match render_preview(&self.drawn_screen(), self.half) {
            Ok(preview) => paint_preview(ui, &preview),
            Err(error) => {
                ui.label(RichText::new(error_message(error)).color(ERROR));
            }
        }
    }

    fn show_widgets(&mut self, ui: &mut Ui) {
        let count = self.widgets.len();
        let mut action = None;

        for (index, item) in self.widgets.iter_mut().enumerate() {
            ui.add_space(4.0);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}. {}",
                        index + 1,
                        widget_kind_label(&item.widget.kind)
                    ));
                    if ui.add_enabled(index > 0, Button::new("Up")).clicked() {
                        action = Some((index, Action::Up));
                    }
                    if ui
                        .add_enabled(index + 1 < count, Button::new("Down"))
                        .clicked()
                    {
                        action = Some((index, Action::Down));
                    }
                    if ui.button("Remove").clicked() {
                        action = Some((index, Action::Remove));
                    }
                });

                edit_widget(ui, index, item);
            });
        }

        match action {
            Some((index, Action::Remove)) => {
                self.widgets.remove(index);
            }
            Some((index, Action::Up)) => self.widgets.swap(index, index - 1),
            Some((index, Action::Down)) => self.widgets.swap(index, index + 1),
            None => {}
        }

        ui.add_space(12.0);
        ui.heading("Add widgets");
        ui.horizontal_wrapped(|ui| {
            let can_add = self.widgets.len() < MAX_WIDGETS;
            if ui.add_enabled(can_add, Button::new("Add text")).clicked() {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Text {
                        size: TextVariant::Regular,
                        template: Template::new(),
                    })));
            }
            if ui.add_enabled(can_add, Button::new("Add icon")).clicked() {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Icon {
                        icon: Icon::Pie,
                    })));
            }
            if ui
                .add_enabled(can_add, Button::new("Add bluetooth"))
                .clicked()
            {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Bluetooth)));
            }
            if ui.add_enabled(can_add, Button::new("Add usb")).clicked() {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Usb)));
            }
            if ui
                .add_enabled(can_add, Button::new("Add battery"))
                .clicked()
            {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Battery)));
            }
            if ui
                .add_enabled(can_add, Button::new("Add rectangle"))
                .clicked()
            {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Rectangle {
                        width: 25,
                        height: 25,
                        filled: true,
                    })));
            }
            if ui.add_enabled(can_add, Button::new("Add video")).clicked() {
                self.widgets
                    .push(EditWidget::new(Widget::new_for(WidgetKind::Video)));
            }
        });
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

enum Action {
    Up,
    Down,
    Remove,
}

/// Editing view of one widget.
fn edit_widget(ui: &mut Ui, index: usize, item: &mut EditWidget) {
    let x = &mut item.widget.x;
    let y = &mut item.widget.y;

    position(ui, x, y);

    match (&mut item.widget.kind, &mut item.widget_data) {
        (WidgetKind::Text { size, template }, EditWidgetData::Text(text)) => {
            ui.horizontal(|ui| {
                ui.label("Text");
                let response = ui.text_edit_singleline(text);
                if response.changed() {
                    match Template::parse(&text) {
                        Ok(new) => {
                            *template = new;
                            item.error = None;
                        }
                        Err(error) => item.error = Some(error_message(error)),
                    }
                }
            });
            if let Some(error) = item.error {
                ui.label(RichText::new(error).color(ERROR));
            }

            ComboBox::from_id_salt(("text-size", index))
                .selected_text(format!("{size:?}"))
                .show_ui(ui, |ui| {
                    for variant in TEXT_VARIANTS {
                        ui.selectable_value(size, variant, format!("{variant:?}"));
                    }
                });
        }

        (WidgetKind::Icon { icon }, EditWidgetData::None) => {
            ComboBox::from_id_salt(("icon", index))
                .selected_text(format!("{icon:?}"))
                .show_ui(ui, |ui| {
                    for variant in Icon::ALL {
                        ui.selectable_value(icon, *variant, format!("{variant:?}"));
                    }
                });
        }

        (
            WidgetKind::Rectangle {
                width,
                height,
                filled,
            },
            EditWidgetData::None,
        ) => {
            ui.horizontal(|ui| {
                ui.label("Width");
                ui.add(DragValue::new(width).range(1..=DISP_WIDTH as u8));
                ui.label("Height");
                ui.add(DragValue::new(height).range(1..=DISP_HEIGHT as u8));

                ui.label("Filled");
                ComboBox::from_id_salt(("filled", index))
                    .selected_text(if *filled { "Yes" } else { "No" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(filled, true, "Yes");
                        ui.selectable_value(filled, false, "No");
                    })
            });
        }

        (WidgetKind::Video, EditWidgetData::None) => {
            // TODO: Actually render something to mark out the area (not sure what, rectangle?)
            ui.label("Shows the video, starting at the provided offset and covering a screen-sized area.");
        }

        (kind, EditWidgetData::None) => {
            ui.label(format!(
                "Display current status of {}",
                widget_kind_label(kind)
            ));
        }

        // TODO: Ideally we'd like to only be able to have valid cases here so this arm wouldn't be needed.
        (kind, edit_data) => {
            log::error!("Invalid combination of kind {kind:?} and data {edit_data:?}");
        }
    }
}

fn position(ui: &mut Ui, x: &mut u8, y: &mut u8) {
    ui.horizontal(|ui| {
        ui.label("x");
        ui.add(DragValue::new(x).range(0..=DISP_WIDTH as u8 - 1));
        ui.label("y");
        ui.add(DragValue::new(y).range(0..=DISP_HEIGHT as u8 - 1));
    });
}

/// Draw `screen` the way the keyboard does, using sample values for the live state.
/// The video is not drawn, because the editor does not have the video.
fn render_preview(screen: &Screen, half: Half) -> Result<Preview, RenderError> {
    let mut preview = Preview {
        pixels: [[false; DISP_HEIGHT]; DISP_WIDTH],
    };
    preview.fill_white();

    preview
        .render_screen(screen, &sample_state(half))
        .map(|()| preview)
}

/// The live values the preview is drawn with. Also shown in the token help.
fn sample_state(half: Half) -> ScreenState<'static> {
    ScreenState {
        last_switch: Some(3),
        layer: Some((0, 0)),
        ..ScreenState::new(half)
    }
}

/// Tokens that can be used in text widgets, with what they stand for.
const TOKENS: [(&str, &str); 4] = [
    ("{half}", "Left or Right"),
    ("{switch}", "last pressed switch"),
    ("{layer}", "active layer, as x,y"),
    ("{battery}", "battery level"),
];

/// What a template expands to with the sample values.
fn expand_sample(template: &str, state: &ScreenState<'_>) -> String {
    match Template::parse(template) {
        Ok(template) => match template.expand(state) {
            Ok(text) => text.as_str().to_owned(),
            Err(error) => format!("{error:?}"),
        },
        Err(error) => format!("{error:?}"),
    }
}

fn paint_preview(ui: &mut Ui, preview: &Preview) {
    let size = Vec2::new(DISP_WIDTH as f32, DISP_HEIGHT as f32) * SCALE;
    let (response, painter) = ui.allocate_painter(size, Sense::hover());
    let origin = response.rect.min;

    for (x, column) in preview.pixels.iter().enumerate() {
        for (y, &on) in column.iter().enumerate() {
            let min = origin + Vec2::new(x as f32, y as f32) * SCALE;
            let color = if on { WHITE } else { BLACK };
            painter.rect_filled(Rect::from_min_size(min, Vec2::splat(SCALE)), 0.0, color);
        }
    }
}
