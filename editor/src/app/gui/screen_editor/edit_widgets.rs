use egui::{Button, ComboBox, DragValue, RichText, Ui};
use tk_pie::niceview::{
    DISP_HEIGHT, DISP_WIDTH, Icon, TextVariant,
    screen::{MAX_WIDGETS, RenderError, Template, Widget, WidgetKind},
};

use crate::app::gui::screen_editor::{ERROR, widget_kind_label};

const TEXT_VARIANTS: [TextVariant; 3] = [
    TextVariant::Regular,
    TextVariant::Large,
    TextVariant::LargeBold,
];

/// An editable widget.
#[derive(Debug, Clone)]
pub struct EditWidget {
    pub widget: Widget,
    pub widget_data: EditWidgetData,
    pub error: Option<&'static str>,
}

impl EditWidget {
    pub fn new(widget: Widget) -> Self {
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
pub enum EditWidgetData {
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

enum WidgetEditAction {
    Up,
    Down,
    Remove,
}

pub fn show_widgets_list(ui: &mut Ui, widgets: &mut Vec<EditWidget>) {
    let count = widgets.len();
    let mut action = None;

    for (index, item) in widgets.iter_mut().enumerate() {
        ui.add_space(4.0);
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}. {}",
                    index + 1,
                    widget_kind_label(&item.widget.kind)
                ));
                if ui.add_enabled(index > 0, Button::new("Up")).clicked() {
                    action = Some((index, WidgetEditAction::Up));
                }
                if ui
                    .add_enabled(index + 1 < count, Button::new("Down"))
                    .clicked()
                {
                    action = Some((index, WidgetEditAction::Down));
                }
                if ui.button("Remove").clicked() {
                    action = Some((index, WidgetEditAction::Remove));
                }
            });

            edit_widget(ui, index, item);
        });
    }

    match action {
        Some((index, WidgetEditAction::Remove)) => {
            widgets.remove(index);
        }
        Some((index, WidgetEditAction::Up)) => widgets.swap(index, index - 1),
        Some((index, WidgetEditAction::Down)) => widgets.swap(index, index + 1),
        None => {}
    }

    ui.add_space(12.0);
    ui.heading("Add widgets");
    ui.horizontal_wrapped(|ui| {
        let can_add = widgets.len() < MAX_WIDGETS;
        if ui.add_enabled(can_add, Button::new("Add text")).clicked() {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Text {
                size: TextVariant::Regular,
                template: Template::new(),
            })));
        }
        if ui.add_enabled(can_add, Button::new("Add icon")).clicked() {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Icon {
                icon: Icon::Pie,
            })));
        }
        if ui
            .add_enabled(can_add, Button::new("Add bluetooth"))
            .clicked()
        {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Bluetooth)));
        }
        if ui.add_enabled(can_add, Button::new("Add usb")).clicked() {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Usb)));
        }
        if ui
            .add_enabled(can_add, Button::new("Add battery"))
            .clicked()
        {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Battery)));
        }
        if ui
            .add_enabled(can_add, Button::new("Add rectangle"))
            .clicked()
        {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Rectangle {
                width: 25,
                height: 25,
                filled: true,
            })));
        }
        if ui.add_enabled(can_add, Button::new("Add video")).clicked() {
            widgets.push(EditWidget::new(Widget::new_for(WidgetKind::Video)));
        }
    });
}

/// Editing view of one widget.
pub fn edit_widget(ui: &mut Ui, index: usize, item: &mut EditWidget) {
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
                        Err(error) => item.error = Some(render_error_message(error)),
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

pub fn render_error_message(error: RenderError) -> &'static str {
    match error {
        RenderError::UnclosedToken => "A '{' has no matching '}'.",
        RenderError::UnknownToken => "Unknown token. Use {half}, {switch}, {layer} or {battery}.",
        RenderError::TextTooLong => "The text is too long.",
        RenderError::TooManyParts => "The text has too many tokens.",
        RenderError::MissingValue => "",
    }
}
