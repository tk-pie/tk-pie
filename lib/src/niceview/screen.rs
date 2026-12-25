//! Virtual, widget-based screen, extended from and drawn onto a [KeyboardDisplay].

mod template;

use embassy_sync::signal::Signal;
use heapless::Vec;
use msgpck::{
    MsgPack, MsgUnpack, Piece, UnpackErr,
    helpers::{pack_array_header, unpack_array_header},
};

use crate::{
    event::Half,
    niceview::{DISP_HEIGHT, DISP_WIDTH, Icon, KeyboardDisplay, TextVariant, color::Color},
    util::CS,
};

pub use template::Template;

/// Latest screen to show on a display. The display takes the value once and replaces its screen
/// with it. Nothing else keeps a copy.
pub static SCREEN_UPDATE: Signal<CS, Screen> = Signal::new();

/// Asks the display task for its current screen. Answered through [SCREEN_REPLY].
pub static SCREEN_QUERY: Signal<CS, ()> = Signal::new();

/// The display task's current screen, in answer to [SCREEN_QUERY].
pub static SCREEN_REPLY: Signal<CS, Screen> = Signal::new();

/// Most widgets a screen can hold.
pub const MAX_WIDGETS: usize = 16;

/// Most characters a text widget can hold, before tokens are expanded.
pub const MAX_TEXT_LEN: usize = 32;

/// A decoded video frame, as produced by the video decoder.
pub type VideoFrame = [[bool; DISP_HEIGHT]; DISP_WIDTH];

#[derive(Clone, Copy, Debug, PartialEq, Eq, MsgPack, MsgUnpack)]
pub enum StatusKind {
    Bluetooth,
    Usb,
}

#[derive(Clone, Debug, PartialEq, Eq, MsgPack, MsgUnpack)]
pub enum Widget {
    /// Text, where `{token}` placeholders are replaced with live values. Not drawn while a
    /// token has no value yet.
    Text {
        x: u8,
        y: u8,
        size: TextVariant,
        template: Template,
    },

    Icon {
        x: u8,
        y: u8,
        icon: Icon,
    },

    /// An icon that follows the live Bluetooth or USB state.
    Status {
        x: u8,
        y: u8,
        kind: StatusKind,
    },

    /// Fills a rectangle with white.
    Solid {
        x: u8,
        y: u8,
        width: u8,
        height: u8,
        filled: bool,
    },

    /// The current video frame, from [ScreenState::video]. Not drawn if there is none.
    Video,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Screen {
    pub widgets: Vec<Widget, MAX_WIDGETS>,
}

impl MsgPack for Screen {
    fn pack(&self) -> impl Iterator<Item = Piece<'_>> {
        pack_array_header(self.widgets.len())
            .chain(self.widgets.iter().flat_map(|widget| widget.pack()))
    }
}

impl<'buf> MsgUnpack<'buf> for Screen {
    fn unpack(bytes: &mut &'buf [u8]) -> Result<Self, UnpackErr>
    where
        Self: Sized,
    {
        let len = unpack_array_header(bytes)?;
        let mut widgets = Vec::new();
        for _ in 0..len {
            let widget: Widget = MsgUnpack::unpack(bytes)?;
            widgets
                .push(widget)
                .map_err(|_| UnpackErr::Other("too many widgets"))?;
        }
        Ok(Self { widgets })
    }
}

/// Live values that text tokens, status icons, and the video are drawn from.
#[derive(Clone, Copy)]
pub struct ScreenState<'a> {
    pub half: Half,
    /// The last pressed switch, if any.
    pub last_switch: Option<usize>,
    /// The layer, as (x, y) in the layer matrix.
    pub layer: Option<(u16, u16)>,
    pub bluetooth: bool,
    pub usb: bool,
    /// Hard-coded until there is a battery measurement.
    pub battery_percent: u8,
    /// The current video frame.
    pub video: Option<&'a VideoFrame>,
}

impl ScreenState<'_> {
    /// A state with nothing known yet.
    pub fn new(half: Half) -> Self {
        Self {
            half,
            last_switch: None,
            layer: None,
            bluetooth: false,
            // TODO: hardcoded until USB connection is detected on ESP32.
            usb: true,
            // TODO: hardcoded until there is a battery measurement.
            battery_percent: 75,
            video: None,
        }
    }
}

/// Why a screen could not be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    /// A text token has no value yet, such as `{switch}` before any key press. Widgets with this
    /// error are skipped, not drawn.
    MissingValue,
    /// A `{` without a matching `}`.
    UnclosedToken,
    /// A `{token}` that is not one of the known tokens.
    UnknownToken,
    /// The text, once tokens are expanded, does not fit.
    TextTooLong,
    /// The template has more parts than a template can hold.
    TooManyParts,
}

impl Screen {
    /// The screen shown on `half` until a custom one is configured.
    pub fn default_for(half: Half) -> Self {
        let widgets = match half {
            Half::Left => Vec::from_slice(&[
                text(10, 24, TextVariant::LargeBold, "TK-Pie"),
                text(10, 52, TextVariant::Large, "{half}"),
                text(10, 66, TextVariant::Regular, "Switch {switch}"),
                Widget::Icon {
                    x: 143,
                    y: 1,
                    icon: Icon::BatteryThreeQuarter,
                },
            ]),
            Half::Right => Vec::from_slice(&[
                Widget::Video,
                Widget::Solid {
                    x: 142,
                    y: 0,
                    width: 18,
                    height: 10,
                    filled: false,
                },
                Widget::Icon {
                    x: 143,
                    y: 1,
                    icon: Icon::BatteryHalf,
                },
            ]),
        };

        Self {
            widgets: widgets.expect("default screen fits in MAX_WIDGETS"),
        }
    }
}

fn text(x: u8, y: u8, size: TextVariant, text: &str) -> Widget {
    Widget::Text {
        x,
        y,
        size,
        template: Template::new(text).expect("default text is a valid template"),
    }
}

/// Draws screens and their widgets onto a display. Implemented for every [KeyboardDisplay].
pub trait WidgetRenderer: KeyboardDisplay {
    /// Draw every widget of `screen`, in order. Later widgets draw over earlier ones. The caller
    /// is responsible for clearing the display first.
    fn render_screen(
        &mut self,
        screen: &Screen,
        state: &ScreenState<'_>,
    ) -> Result<(), RenderError> {
        for widget in &screen.widgets {
            self.render_widget(widget, state)?;
        }
        Ok(())
    }

    /// Draw a single widget.
    fn render_widget(
        &mut self,
        widget: &Widget,
        state: &ScreenState<'_>,
    ) -> Result<(), RenderError> {
        match *widget {
            Widget::Text {
                x,
                y,
                size,
                ref template,
            } => match template.expand(state) {
                Ok(text) => self.draw_text(text.as_str(), usize::from(x), usize::from(y), size),
                Err(RenderError::MissingValue) => {}
                Err(error) => return Err(error),
            },

            Widget::Icon { x, y, icon } => {
                self.draw_icon(icon, usize::from(x), usize::from(y));
            }

            Widget::Status { x, y, kind } => {
                let icon = match kind {
                    StatusKind::Bluetooth if state.bluetooth => Icon::BluetoothConnected,
                    StatusKind::Bluetooth => Icon::BluetoothDisconnected,
                    StatusKind::Usb if state.usb => Icon::Usb,
                    StatusKind::Usb => Icon::NoUsb,
                };
                self.draw_icon(icon, usize::from(x), usize::from(y));
            }

            Widget::Solid {
                x,
                y,
                width,
                height,
                filled,
            } => {
                let x = usize::from(x);
                let y = usize::from(y);
                for px in x..x + usize::from(width) {
                    for py in y..y + usize::from(height) {
                        self.draw_pixel(px, py, if filled { Color::Black } else { Color::White });
                    }
                }
            }

            Widget::Video => {
                if let Some(frame) = state.video {
                    for (x, column) in frame.iter().enumerate() {
                        for (y, &on) in column.iter().enumerate() {
                            let color = if on { Color::White } else { Color::Black };
                            self.draw_pixel(x, y, color);
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

impl<D: KeyboardDisplay> WidgetRenderer for D {}
