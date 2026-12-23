//! Answers host requests for the keyboard layers.

use crate::{
    serial_proto::{borrowed::DeviceMsg, owned::HostMsg},
    usb::serial::{IN, serial_send},
    util::{SwapCellRead, SwapCellWrite},
    layer::Layers,
};

#[embassy_executor::task]
pub async fn config_task(read: SwapCellRead<Layers>, mut write: SwapCellWrite<Layers>) {
    loop {
        match IN.receive().await {
            HostMsg::GetLayers => {}
            HostMsg::SetLayers(layers) if layers.is_empty() => {
                log::warn!("ignoring empty layer set from host");
            }
            HostMsg::SetLayers(layers) => {
                log::info!("applying {} layer(s) from host", layers.len());
                write.write(layers).await;
            }
        }

        let current = read.read();
        serial_send(&DeviceMsg::Layers(&current));
    }
}
