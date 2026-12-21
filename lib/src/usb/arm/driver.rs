use embassy_executor::Spawner;
use embassy_rp::{Peri, peripherals::USB, usb::Driver};
use embassy_sync::pubsub::PubSubBehavior;
use embassy_usb::{Builder, Config, Handler, UsbDevice};
use static_cell::StaticCell;

use crate::{
    hemicom,
    interrupts::Irqs,
    keyboard::KbEvents,
    usb::{MAX_PACKET_SIZE, USB_EVENTS, UsbEvent, arm::keyboard},
};

use super::serial::{self, UsbSerial};

struct State {
    // TODO: do we need this?
    // device_descriptor: [u8; 256],
    config_descriptor: [u8; 256],
    bos_descriptor: [u8; 256],
    msos_descriptor: [u8; 256],
    control_buf: [u8; 64],
    handler: UsbHandler,
}

static STATE: StaticCell<State> = StaticCell::new();

struct UsbHandler;

impl Handler for UsbHandler {
    fn enabled(&mut self, enabled: bool) {
        USB_EVENTS.publish_immediate(UsbEvent::Enabled(enabled));
        let _ = hemicom::USB_EVENTS_OUT.try_send(UsbEvent::Enabled(enabled));
        log::debug!("usb enabled({enabled})");
    }

    fn reset(&mut self) {
        USB_EVENTS.publish_immediate(UsbEvent::Reset);
        let _ = hemicom::USB_EVENTS_OUT.try_send(UsbEvent::Reset);
        log::debug!("usb reset()");
    }

    fn addressed(&mut self, addr: u8) {
        USB_EVENTS.publish_immediate(UsbEvent::Addressed(addr));
        let _ = hemicom::USB_EVENTS_OUT.try_send(UsbEvent::Addressed(addr));
        log::debug!("usb addressed({addr})");
    }

    fn configured(&mut self, configured: bool) {
        USB_EVENTS.publish_immediate(UsbEvent::Configured(configured));
        let _ = hemicom::USB_EVENTS_OUT.try_send(UsbEvent::Configured(configured));
        log::debug!("usb configured({configured})");
    }

    fn suspended(&mut self, suspended: bool) {
        USB_EVENTS.publish_immediate(UsbEvent::Suspended(suspended));
        let _ = hemicom::USB_EVENTS_OUT.try_send(UsbEvent::Suspended(suspended));
        log::debug!("usb suspended({suspended})");
    }
}

pub async fn setup_logger_and_keyboard(
    usb: Peri<'static, USB>,
    events: KbEvents,
) -> &'static UsbSerial {
    let mut builder = builder(usb);

    let usb_serial = serial::setup(&mut builder).await;
    keyboard::setup(&mut builder, events).await;

    log::info!("building usb device");
    let usb = builder.build();
    log::info!("spawning usb task");
    // TODO: Unsafe, check.
    unsafe {
        Spawner::for_current_executor()
            .await
            .spawn(run(usb).unwrap());
    }

    usb_serial
}

pub fn builder(usb: Peri<'static, USB>) -> Builder<'static, Driver<'static, USB>> {
    // calling init here can't panic because this function can't be called
    // twice since we are taking ownership of the only USB peripheral.
    let state = STATE.init_with(|| State {
        // device_descriptor: [0; 256],
        config_descriptor: [0; 256],
        bos_descriptor: [0; 256],
        msos_descriptor: [0; 256],
        control_buf: [0; 64],
        handler: UsbHandler,
    });

    // Create embassy-usb Config
    let mut config = Config::new(0xb00b, 0x1355);
    config.manufacturer = Some("Tux");
    config.product = Some("Tangentbord1");
    config.serial_number = Some("42069");
    config.max_power = 100;
    config.max_packet_size_0 = MAX_PACKET_SIZE;

    // Required for windows compatiblity.
    // https://developer.nordicsemi.com/nRF_Connect_SDK/doc/1.9.1/kconfig/CONFIG_CDC_ACM_IAD.html#help
    config.device_class = 0xEF;
    config.device_sub_class = 0x02;
    config.device_protocol = 0x01;
    config.composite_with_iads = true;

    let driver = Driver::new(usb, Irqs);

    let mut builder = Builder::new(
        driver,
        config,
        &mut state.config_descriptor,
        &mut state.bos_descriptor,
        &mut state.msos_descriptor,
        &mut state.control_buf,
    );

    builder.handler(&mut state.handler);

    builder
}

#[embassy_executor::task]
pub async fn run(mut device: UsbDevice<'static, Driver<'static, USB>>) {
    log::info!("running usb device");
    device.run().await
}
