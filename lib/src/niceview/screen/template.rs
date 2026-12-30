//! Text widget templates: literal text with `{token}` placeholders.

use core::fmt::Write;

use heapless::{String, Vec};
use msgpck::{Marker, MsgPack, MsgUnpack, Piece, UnpackErr};

use super::{MAX_TEXT_LEN, RenderError, ScreenState};
use crate::event::Half;

// The max amount of parts a template can contain.
// TODO: Consider what a reasonable value should be.
const MAX_PARTS: usize = 8;
/// The maximum length of the text after token expansion
pub const MAX_EXPANDED_TEXT_LEN: usize = MAX_TEXT_LEN;

/// Text that may contain templated components, parts are guaranteed to be valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template(Vec<Part, MAX_PARTS>);

impl Template {
    /// Returns a new empty [Template].
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Parses `text` into a [Template].
    /// Returns Err on unclosed braces, unknown tokens, text that is too long or has too many parts.
    pub fn parse(text: &str) -> Result<Self, RenderError> {
        if text.len() > MAX_TEXT_LEN {
            return Err(RenderError::TextTooLong);
        }

        let mut parts = Vec::new();
        for part in parse(text) {
            parts.push(part?).map_err(|_| RenderError::TooManyParts)?;
        }

        Ok(Self(parts))
    }

    /// The template as text without token expansion.
    pub fn to_text(&self) -> String<MAX_TEXT_LEN> {
        let mut text = String::new();
        for part in &self.0 {
            // Cannot fail: the parts together are never longer than the original text.
            let _ = text.push_str(part.as_str());
        }
        text
    }

    /// Expands the tokens based on the current [ScreenState].
    /// Returns [RenderError::MissingValue] if a token has no value yet.
    pub fn expand(
        &self,
        state: &ScreenState<'_>,
    ) -> Result<String<MAX_EXPANDED_TEXT_LEN>, RenderError> {
        let mut out = String::new();
        let mut missing = false;

        for part in &self.0 {
            match part {
                Part::Text(text) => out.push_str(&text).map_err(|_| RenderError::TextTooLong)?,
                Part::Token(Token::Half) => {
                    let half_text = match state.half {
                        Half::Left => "Left",
                        Half::Right => "Right",
                    };

                    out.push_str(&half_text)
                        .map_err(|_| RenderError::TextTooLong)?;
                }
                Part::Token(Token::Switch) => match state.last_switch {
                    Some(switch) => {
                        let text = format_args!("{switch}");
                        out.write_fmt(text).map_err(|_| RenderError::TextTooLong)?;
                    }
                    None => missing = true,
                },
                Part::Token(Token::Layer) => match state.layer {
                    Some((x, y)) => {
                        let text = format_args!("{x},{y}");
                        out.write_fmt(text).map_err(|_| RenderError::TextTooLong)?;
                    }
                    None => missing = true,
                },
                Part::Token(Token::Battery) => {
                    let text = format_args!("{}%", state.battery_percent);
                    out.write_fmt(text).map_err(|_| RenderError::TextTooLong)?;
                }
            }
        }

        if missing {
            Err(RenderError::MissingValue)
        } else {
            Ok(out)
        }
    }
}

impl MsgPack for Template {
    fn pack(&self) -> impl Iterator<Item = Piece<'_>> {
        let len: usize = self.0.iter().map(|part| part.as_str().len()).sum();

        let header = if len <= 0x1f {
            [Some(Piece::from(Marker::FixStr(len as u8))), None]
        } else {
            [
                Some(Piece::from(Marker::Str8)),
                Some(Piece::from(len as u8)),
            ]
        };

        header.into_iter().flatten().chain(
            self.0
                .iter()
                .map(|part| Piece::Bytes(part.as_str().as_bytes())),
        )
    }
}

impl<'buf> MsgUnpack<'buf> for Template {
    fn unpack(bytes: &mut &'buf [u8]) -> Result<Self, UnpackErr>
    where
        Self: Sized,
    {
        let text: &str = MsgUnpack::unpack(bytes)?;
        Template::parse(text).map_err(|_| UnpackErr::Other("invalid template"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String<MAX_TEXT_LEN>),
    Token(Token),
}

impl Part {
    fn as_str(&self) -> &str {
        match self {
            Part::Text(text) => text.as_str(),
            Part::Token(token) => token.source(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Half,
    Switch,
    Layer,
    Battery,
}

impl Token {
    fn from_name(name: &str) -> Result<Self, RenderError> {
        match name {
            "half" => Ok(Self::Half),
            "switch" => Ok(Self::Switch),
            "layer" => Ok(Self::Layer),
            "battery" => Ok(Self::Battery),
            _ => Err(RenderError::UnknownToken),
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Half => "{half}",
            Self::Switch => "{switch}",
            Self::Layer => "{layer}",
            Self::Battery => "{battery}",
        }
    }
}

/// Parses the text into a template, validating that any template values `{ABC}` are supported.
fn parse(template: &str) -> impl Iterator<Item = Result<Part, RenderError>> + '_ {
    let mut rest = template;

    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }

        if !rest.starts_with('{') {
            let end = rest.find('{').unwrap_or(rest.len());
            let (text, tail) = rest.split_at(end);
            rest = tail;
            return Some(
                String::try_from(text)
                    .map(Part::Text)
                    .map_err(|_| RenderError::TextTooLong),
            );
        }

        let Some(end) = rest.find('}') else {
            rest = "";
            return Some(Err(RenderError::UnclosedToken));
        };

        let name = &rest[1..end];
        rest = &rest[end + 1..];
        Some(Token::from_name(name).map(Part::Token))
    })
}
