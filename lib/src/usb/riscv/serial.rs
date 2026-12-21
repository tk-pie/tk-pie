use crate::{
    serial_proto::{borrowed::DeviceMsg, owned::HostMsg},
    util::CS,
};

use embassy_executor::Spawner;
use embassy_sync::{channel::Channel, pipe::Pipe};
use embedded_io_async::{Read, Write};
use esp_hal::{
    Async,
    peripherals::USB_DEVICE,
    usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagRx, UsbSerialJtagTx},
};
use msgpck::{MsgPack, MsgUnpack, PackErr, UnpackErr};

const BUFFER_SIZE: usize = 16 * 1024;
static OUT: Pipe<CS, BUFFER_SIZE> = Pipe::new();
pub static IN: Channel<CS, HostMsg, 16> = Channel::new();

pub fn setup(spawner: Spawner, usb_device: USB_DEVICE<'static>) {
    let (rx, tx) = UsbSerialJtag::new(usb_device).into_async().split();

    spawner.spawn(serial_tx_task(tx).unwrap());
    spawner.spawn(serial_rx_task(rx).unwrap());
}

#[embassy_executor::task]
async fn serial_tx_task(mut tx: UsbSerialJtagTx<'static, Async>) {
    let mut buf = [0u8; 64];
    loop {
        let n = OUT.read(&mut buf).await;
        let _ = tx.write_all(&buf[..n]).await;

        // flush sends a zero-length packet if the data was a multiple of the max packet size.
        let _ = tx.flush().await;
    }
}

#[embassy_executor::task]
async fn serial_rx_task(mut rx: UsbSerialJtagRx<'static, Async>) {
    let mut buf = [0u8; 1024];
    let mut len = 0;
    loop {
        if len == buf.len() {
            log::warn!("max message size exceeded");
            len = 0;
        }

        let Ok(n) = rx.read(&mut buf[len..]).await;
        len += n;

        while len > 0 {
            let mut reader = &buf[..len];
            match HostMsg::unpack(&mut reader) {
                Ok(message) => {
                    let consumed = len - reader.len();
                    buf.copy_within(consumed..len, 0);
                    len -= consumed;

                    if IN.try_send(message).is_err() {
                        log::error!("USB serial in buffer is full");
                    }
                }

                // the message is incomplete, wait for more bytes.
                Err(UnpackErr::UnexpectedEof) => break,

                Err(e) => {
                    log::warn!("corrupt message: {e:?}");
                    len = 0;
                }
            }
        }
    }
}

/// Send a [DeviceMsg] over the serial connection.
///
/// If the OUT buffer is full, the message may be partially dropped.
pub fn serial_send(message: &DeviceMsg<'_>) {
    struct UsbWriter;
    impl msgpck::Write for UsbWriter {
        fn write_all(&mut self, bytes: &[u8]) -> Result<(), PackErr> {
            // TODO: Consider what it means if try_write returns Ok(n) where n < bytes.len()?
            OUT.try_write(bytes).map_err(|_| PackErr::BufferOverflow)?;
            Ok(())
        }
    }

    let _ = message.pack_with_writer(&mut UsbWriter);
}
