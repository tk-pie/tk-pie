//! Answers host requests for the keyboard layers and screen.

use crate::{
    layer::Layers,
    serial_proto::{borrowed::DeviceMsg, owned::HostMsg},
    usb::serial::{IN, serial_send},
    util::{SwapCellRead, SwapCellWrite},
};

#[cfg(feature = "niceview")]
use crate::niceview::screen::{SCREEN_QUERY, SCREEN_REPLY, SCREEN_UPDATE};

#[embassy_executor::task]
pub async fn config_task(read: SwapCellRead<Layers>, mut write: SwapCellWrite<Layers>) {
    loop {
        match IN.receive().await {
            HostMsg::GetLayers => reply_layers(&read),
            HostMsg::SetLayers(layers) if layers.is_empty() => {
                log::warn!("ignoring empty layer set from host");
                reply_layers(&read);
            }
            HostMsg::SetLayers(layers) => {
                log::info!("applying {} layer(s) from host", layers.len());
                write.write(layers).await;
                reply_layers(&read);
            }
            #[cfg(feature = "niceview")]
            HostMsg::GetScreen => {
                SCREEN_QUERY.signal(());
                let screen = SCREEN_REPLY.wait().await;
                serial_send(&DeviceMsg::Screen(&screen));
            }
            #[cfg(feature = "niceview")]
            HostMsg::SetScreen(screen) => {
                SCREEN_UPDATE.signal(screen);
                serial_send(&DeviceMsg::ScreenApplied);
            }
        }
    }
}

fn reply_layers(read: &SwapCellRead<Layers>) {
    let current = read.read();
    serial_send(&DeviceMsg::Layers(&current));
}
