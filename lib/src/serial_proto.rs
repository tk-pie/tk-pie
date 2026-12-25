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

#[cfg(all(target_arch = "x86_64", test))]
mod tests {
    extern crate std;

    use std::{println, vec, vec::Vec};

    use msgpck::{MsgPack, MsgUnpack};

    use super::owned::HostMsg;
    use crate::{
        button::{Button, LayerDir, LayerShift, Modifier},
        keys::Key,
        layer::Layer,
    };

    /// A full 2×3 layer set must fit in the firmware's host receive buffer (4096 bytes, see
    /// `usb/riscv/serial.rs`), with room to spare.
    #[test]
    fn set_layers_fits_in_receive_buffer() {
        let buttons = (0..18)
            .map(|i| match i % 3 {
                0 => Button::Key(Key::A),
                1 => Button::ModTap(Key::B, Modifier::LAlt),
                _ => Button::Layer(LayerShift::Peek, LayerDir::Right, 1),
            })
            .collect();
        let layer = Layer { buttons };
        let msg = HostMsg::SetLayers(vec![vec![layer; 3]; 2]);

        let mut bytes = Vec::new();
        msg.pack_with_writer(&mut bytes).unwrap();
        println!("SetLayers encodes to {} bytes", bytes.len());
        assert!(bytes.len() < 4096);

        let mut reader = bytes.as_slice();
        match HostMsg::unpack(&mut reader).unwrap() {
            HostMsg::SetLayers(layers) => assert_eq!(layers.len(), 2),
            other => panic!("decoded as {other:?}"),
        }
    }
}
