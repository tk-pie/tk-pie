pub mod owned {
    use alloc::string::String;
    use msgpck::{MsgPack, MsgUnpack};

    #[cfg(feature = "niceview")]
    use crate::niceview::screen::Screen;
    use crate::layer::Layers;

    #[derive(Debug, MsgPack, MsgUnpack)]
    pub struct LogRecord {
        /// Milliseconds since boot
        pub timestamp: u64,

        pub level: String,

        pub message: String,
    }

    /// Press the switch with the provided index.
    #[derive(Debug, MsgPack, MsgUnpack)]
    pub struct SwitchPress(pub u16);

    /// Release the switch with the provided index.
    #[derive(Debug, MsgPack, MsgUnpack)]
    pub struct SwitchRelease(pub u16);

    /// Change to the layer at the provided coordinates in the layer matrix.
    #[derive(Debug, MsgPack, MsgUnpack)]
    pub struct ChangeLayer {
        pub x: u16,
        pub y: u16,
    }

    #[derive(Debug, MsgPack, MsgUnpack)]
    pub enum DeviceMsg {
        Log(LogRecord),
        SwitchPress(SwitchPress),
        SwitchRelease(SwitchRelease),
        ChangeLayer(ChangeLayer),
        Layers(Layers),
        /// The current screen, in answer to [HostMsg::GetScreen].
        #[cfg(feature = "niceview")]
        Screen(Screen),
        /// Sent after a [HostMsg::SetScreen] has been handed to the display.
        #[cfg(feature = "niceview")]
        ScreenApplied,
    }

    #[derive(Debug, MsgPack, MsgUnpack)]
    pub enum HostMsg {
        GetLayers,
        /// Replace the live layers. The device answers with [DeviceMsg::Layers].
        SetLayers(Layers),
        /// Ask for the current screen. The device answers with [DeviceMsg::Screen].
        #[cfg(feature = "niceview")]
        GetScreen,
        /// Replace the screen. The device answers with [DeviceMsg::ScreenApplied].
        #[cfg(feature = "niceview")]
        SetScreen(Screen),
    }
}

pub mod borrowed {
    use msgpck::MsgPack;

    #[cfg(feature = "niceview")]
    use crate::niceview::screen::Screen;
    use super::owned::*;
    use crate::{layer::Layers, util::DisplayPack};

    #[derive(Debug, MsgPack)]
    pub struct LogRecord<'a> {
        /// Milliseconds since boot
        pub timestamp: u64,

        pub level: DisplayPack<log::Level>,

        pub message: DisplayPack<&'a core::fmt::Arguments<'a>>,
    }

    #[derive(Debug, MsgPack)]
    pub enum DeviceMsg<'a> {
        Log(LogRecord<'a>),
        SwitchPress(SwitchPress),
        SwitchRelease(SwitchRelease),
        ChangeLayer(ChangeLayer),
        Layers(&'a Layers),
        #[cfg(feature = "niceview")]
        Screen(&'a Screen),
        #[cfg(feature = "niceview")]
        ScreenApplied,
    }
}
