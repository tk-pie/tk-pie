use egui::{ScrollArea, Ui};
use tk_pie::niceview::screen::{ScreenState, Template};

/// Template keys (and potential values) that can be used in text widgets, with what they stand for.
const TEMPLATE_VALUES: [(&str, &str); 4] = [
    ("{half}", "Left or Right"),
    ("{switch}", "last pressed switch"),
    ("{layer}", "active layer, as x,y"),
    ("{battery}", "battery level"),
];

pub fn show_help(ui: &mut Ui, screen_state: &ScreenState) {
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
                for (token, meaning) in TEMPLATE_VALUES {
                    ui.monospace(token);
                    ui.label(meaning);
                    ui.label(expand_sample(token, screen_state));
                    ui.end_row();
                }
            });

        ui.add_space(8.0);
    });
}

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
