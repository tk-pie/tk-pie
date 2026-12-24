use embassy_futures::join::join;
use embassy_futures::select::select;
use embassy_sync::{
    pubsub::{PubSubBehavior, subscriber::Sub},
    watch::Watch,
};
use log::{error, info, warn};
use trouble_host::prelude::service;
use trouble_host::prelude::*;
use usbd_hid::descriptor::{KeyboardUsage, MediaKey};

use crate::{
    button::Modifier,
    event::button::Event,
    hid_report::{
        HID_DESCRIPTOR, KEYBOARD_REPORT_SIZE, KeyboardOutputReport, KeyboardReport,
        MEDIA_KEYBOARD_REPORT_SIZE, MOUSE_REPORT_SIZE, MediaKeyboardReport, MouseReport,
    },
    util::CS,
};
use trouble_host::prelude::descriptors::REPORT_REFERENCE;

const CONNECTIONS_MAX: usize = 1;

/// Whether we have an active bluetooth connection.
pub static CONNECTED: Watch<CS, bool, 2> = Watch::new();

const L2CAP_CHANNELS_MAX: usize = 4; // Signal + att

#[gatt_server]
struct Server {
    hid_service: HidService,
}

pub const HID_REPORT_TYPE_INPUT: u8 = 0x01;
pub const HID_REPORT_TYPE_OUTPUT: u8 = 0x02;

#[gatt_service(uuid = service::HUMAN_INTERFACE_DEVICE)]
pub(crate) struct HidService {
    #[characteristic(uuid = characteristic::HID_INFORMATION, read, value = [0x01, 0x01, 0x00, 0x03], permissions(encrypted))]
    pub(crate) hid_info: [u8; 4],

    #[characteristic(uuid = characteristic::REPORT_MAP, read, value = HID_DESCRIPTOR, permissions(encrypted))]
    pub(crate) report_map: [u8; HID_DESCRIPTOR.len()],

    #[characteristic(uuid = characteristic::HID_CONTROL_POINT, write_without_response, permissions(encrypted))]
    pub(crate) hid_control_point: u8,

    #[characteristic(
        uuid = characteristic::PROTOCOL_MODE,
        read,
        write_without_response,
        value = 1,
        permissions(encrypted)
    )]
    pub(crate) protocol_mode: u8,

    #[descriptor(uuid = REPORT_REFERENCE, read = encrypted, value = [1u8, HID_REPORT_TYPE_INPUT])]
    #[characteristic(uuid = characteristic::REPORT, read, notify, permissions(encrypted))]
    pub(crate) input_keyboard: [u8; KEYBOARD_REPORT_SIZE],

    #[descriptor(uuid = REPORT_REFERENCE, read = encrypted, value = [2u8, HID_REPORT_TYPE_INPUT])]
    #[characteristic(uuid = characteristic::REPORT, read, notify, permissions(encrypted))]
    pub(crate) input_mouse: [u8; MOUSE_REPORT_SIZE],

    #[descriptor(uuid = REPORT_REFERENCE, read = encrypted, value = [3u8, HID_REPORT_TYPE_INPUT])]
    #[characteristic(uuid = characteristic::REPORT, read, notify, permissions(encrypted))]
    pub(crate) input_media_keyboard: [u8; MEDIA_KEYBOARD_REPORT_SIZE],

    #[descriptor(uuid = REPORT_REFERENCE, read = encrypted, value = [1u8, HID_REPORT_TYPE_OUTPUT])]
    #[characteristic(
        uuid = characteristic::REPORT,
        read,
        write,
        write_without_response,
        permissions(encrypted)
    )]
    pub(crate) output_keyboard: [u8; 1],
}

/// Run the BLE stack.
pub async fn run<C>(controller: C, sub: &mut Sub<'_, impl PubSubBehavior<Event>, Event>)
where
    C: Controller,
{
    // Using a fixed "random" address can be useful for testing. In real scenarios, one would
    // use e.g. the MAC 6 byte array as the address (how to get that varies by the platform).
    let address: Address = Address::random([0xff, 0x8f, 0x08, 0x05, 0xe4, 0xff]);
    info!("Our address = {}", address);

    let mut resources: HostResources<DefaultPacketPool, CONNECTIONS_MAX, L2CAP_CHANNELS_MAX> =
        HostResources::new();
    let stack = trouble_host::new(controller, &mut resources)
        .set_random_address(address)
        .set_io_capabilities(IoCapabilities::DisplayOnly)
        .build();

    let runner = stack.runner();
    let mut peripheral = stack.peripheral();

    info!("Starting advertising and GATT service");
    let server = Server::new_with_config(GapConfig::Peripheral(PeripheralConfig {
        name: "Tk🥧",
        appearance: &appearance::human_interface_device::GENERIC_HUMAN_INTERFACE_DEVICE,
    }))
    .unwrap();

    let _ = join(ble_task(runner), async {
        loop {
            match advertise("Tk🥧", &mut peripheral, &server).await {
                Ok(conn) => {
                    conn.raw().set_bondable(true).unwrap();
                    CONNECTED.sender().send(true);
                    // set up tasks when the connection is established to a central, so they don't run when no one is connected.
                    let a = gatt_events_task(&server, &conn);
                    let b = hid_report(&server, &conn, sub);
                    // run until any task ends (usually because the connection has been closed),
                    // then return to advertising state.
                    select(a, b).await;
                    CONNECTED.sender().send(false);
                    info!("Connection dropped");
                }
                Err(e) => {
                    panic!("[adv] error: {:?}", e);
                }
            }
        }
    })
    .await;
}

async fn ble_task<C: Controller, P: PacketPool>(mut runner: Runner<'_, C, P>) {
    loop {
        if let Err(e) = runner.run().await {
            panic!("[ble_task] error: {:?}", e);
        }
    }
}

async fn gatt_events_task(
    server: &Server<'_>,
    conn: &GattConnection<'_, '_, DefaultPacketPool>,
) -> Result<(), Error> {
    let output_keyboard = server.hid_service.output_keyboard;
    let reason =
        loop {
            match conn.next().await {
                GattConnectionEvent::Disconnected { reason } => break reason,
                GattConnectionEvent::PairingComplete {
                    security_level,
                    bond,
                } => {
                    info!("[gatt] pairing complete: {:?}", security_level);
                    if let Some(_bond) = bond {
                        info!("Bond information stored");
                    }
                }
                GattConnectionEvent::PairingFailed(err) => {
                    error!("[gatt] pairing error: {:?}", err);
                }
                GattConnectionEvent::PassKeyDisplay(key) => {
                    info!("PassKeyDisplay {:?}", key);
                }
                GattConnectionEvent::PassKeyConfirm(key) => {
                    info!("PassKeyConfirm {:?}", key);
                    conn.pass_key_confirm().unwrap();
                }
                GattConnectionEvent::PassKeyInput => {
                    info!("PassKeyInput");
                }
                GattConnectionEvent::Gatt { event } => {
                    match &event {
                        GattEvent::Read(event) => {
                            if event.handle() == output_keyboard.handle {
                                let value = conn.get(&output_keyboard);
                                info!("[gatt] Read Event to Level Characteristic: {:?}", value);
                            }
                        }
                        GattEvent::Write(event) => {
                            if event.handle() == output_keyboard.handle {
                                event.with_data(|offset, data| {
                                info!(
                                    "[gatt] Write Event to Level Characteristic at {}: {:?} {:?}",
                                    offset, data, KeyboardOutputReport::new(data[0]).leds()
                                )
                            });
                            }
                        }
                        GattEvent::NotAllowed(event) => {
                            info!(
                                "[gatt] Disallowed GATT request to handle: {:?}",
                                event.handle()
                            );
                        }
                        _ => (),
                    }

                    match event.accept() {
                        Ok(reply) => reply.send().await,
                        Err(e) => warn!("[gatt] error sending response: {:?}", e),
                    }
                }
                _ => {} // ignore other Gatt Connection Events
            }
        };
    info!("[gatt] disconnected: {:?}", reason);
    Ok(())
}

async fn advertise<'values, 'server, C: Controller>(
    name: &'values str,
    peripheral: &mut Peripheral<'values, C, DefaultPacketPool>,
    server: &'server Server<'values>,
) -> Result<GattConnection<'values, 'server, DefaultPacketPool>, BleHostError<C::Error>> {
    let mut advertiser_data = [0; 31];
    let len = AdStructure::encode_slice(
        &[
            AdStructure::Flags(LE_GENERAL_DISCOVERABLE | BR_EDR_NOT_SUPPORTED),
            AdStructure::IncompleteServiceUuids16(&[
                service::BATTERY.to_le_bytes(),
                service::HUMAN_INTERFACE_DEVICE.to_le_bytes(),
            ]),
            AdStructure::CompleteLocalName(name.as_bytes()),
        ],
        &mut advertiser_data[..],
    )?;
    let advertiser = peripheral
        .advertise(
            &Default::default(),
            Advertisement::ConnectableScannableUndirected {
                adv_data: &advertiser_data[..len],
                scan_data: &[],
            },
        )
        .await?;
    info!("[adv] advertising");
    let conn = advertiser.accept().await?.with_attribute_server(server)?;
    info!("[adv] connection established");
    Ok(conn)
}

async fn hid_report<P: PacketPool>(
    server: &Server<'_>,
    conn: &GattConnection<'_, '_, P>,
    sub: &mut Sub<'_, impl PubSubBehavior<Event>, Event>,
) {
    let mut kb_report = Default::default();
    loop {
        let event = sub.next_message_pure().await;
        let pressed = match event {
            Event::PressKey { .. } => true,
            Event::PressMod { .. } => true,
            Event::ReleaseKey { .. } => false,
            Event::ReleaseMod { .. } => false,
            _ => continue,
        };
        info!(
            "[hid] reading {}",
            if pressed { "pressed" } else { "released" }
        );

        let path = 1;
        let res = match path {
            1 => report_kb(server, conn, &mut kb_report, event).await,
            2 => report_mouse(server, conn, pressed).await,
            3 => report_media_kb(server, conn, pressed).await,
            _ => Ok(()),
        };
        if res.is_err() {
            info!("[hid] error notifying connection");
            break;
        }
    }
}

async fn report_kb<P: PacketPool>(
    server: &Server<'_>,
    conn: &GattConnection<'_, '_, P>,
    kb_report: &mut KeyboardReport,
    event: Event,
) -> Result<(), ()> {
    let input = &server.hid_service.input_keyboard;

    match event {
        Event::PressKey(k) => kb_report.set((k as u8).into(), true),
        Event::PressMod(m) => kb_report.set(modifier_to_keyboard_usage(m), true),
        Event::ReleaseKey(k) => kb_report.set((k as u8).into(), false),
        Event::ReleaseMod(m) => kb_report.set(modifier_to_keyboard_usage(m), false),
        _ => (),
    }

    if input
        .notify(conn, &kb_report.serialize(), true)
        .await
        .is_err()
    {
        info!("[hid] error notifying connection");
        return Err(());
    }

    Ok(())
}

fn modifier_to_keyboard_usage(modifier: Modifier) -> KeyboardUsage {
    match modifier {
        Modifier::LCtrl => KeyboardUsage::KeyboardLeftControl,
        Modifier::LShift => KeyboardUsage::KeyboardLeftShift,
        Modifier::LAlt => KeyboardUsage::KeyboardLeftAlt,
        Modifier::LMod => KeyboardUsage::KeyboardLeftGUI,
        Modifier::RCtrl => KeyboardUsage::KeyboardRightControl,
        Modifier::RShift => KeyboardUsage::KeyboardRightShift,
        Modifier::RAlt => KeyboardUsage::KeyboardRightAlt,
        Modifier::RMod => KeyboardUsage::KeyboardRightGUI,
    }
}

async fn report_mouse<P: PacketPool>(
    server: &Server<'_>,
    conn: &GattConnection<'_, '_, P>,
    pressed: bool,
) -> Result<(), ()> {
    if !pressed {
        return Ok(());
    }

    let input = &server.hid_service.input_mouse;
    let report = MouseReport::new(10, 0);

    if input.notify(conn, &report.serialize(), true).await.is_err() {
        info!("[hid] error notifying connection");
        return Err(());
    }

    let report = MouseReport::default();

    if input.notify(conn, &report.serialize(), true).await.is_err() {
        return Err(());
    }

    Ok(())
}

async fn report_media_kb<P: PacketPool>(
    server: &Server<'_>,
    conn: &GattConnection<'_, '_, P>,
    pressed: bool,
) -> Result<(), ()> {
    let input = &server.hid_service.input_media_keyboard;
    let mut report = MediaKeyboardReport::default();
    if pressed {
        report.set(MediaKey::VolumeDecrement);
    }

    if input.notify(conn, &report.serialize(), true).await.is_err() {
        return Err(());
    }

    Ok(())
}
