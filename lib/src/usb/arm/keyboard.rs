pub mod report;

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_rp::{peripherals::USB, usb::Driver};
use embassy_sync::{
    blocking_mutex::raw::NoopRawMutex,
    mutex::Mutex,
    pubsub::{PubSubBehavior, PubSubChannel, WaitResult, subscriber::Sub},
    signal::Signal,
};
use embassy_time::{Duration, Timer};
use embassy_usb::{
    Builder,
    class::hid::{self, HidReaderWriter, ReadError, ReportId, RequestHandler},
    control::OutResponse,
};
use embassy_usb_driver::EndpointError;
use log::error;
use static_cell::StaticCell;
use usbd_hid::descriptor::SerializedDescriptor;

use crate::{
    event::button,
    keyboard::KbEvents,
    keypress_handler::keypress_handler,
    usb::{
        MAX_PACKET_SIZE,
        arm::keyboard::report::{EMPTY_KEYBOARD_REPORT, KeyboardReport},
    },
    util::CS,
};

struct Handler;

struct Reports {
    /// The report to be sent to the host machine.
    actual: KeyboardReport,

    /// Key presses which hasn't been sent yet.
    unsent: KeyboardReport,
}

struct Context {
    reports: Mutex<CS, Reports>,

    /// Signalled by [report_task] when a report is sent.
    report_signal: Signal<CS, ()>,
}

/// Set up a USB HID keyboard. This function panics if called more than once.
pub async fn setup(builder: &mut Builder<'static, Driver<'static, USB>>, events: KbEvents) {
    log::info!("setting up usb hid");

    let context = {
        static CONTEXT: StaticCell<Context> = StaticCell::new();
        // this panics if the functon is called twice
        CONTEXT.init(Context {
            reports: Mutex::new(Reports {
                actual: EMPTY_KEYBOARD_REPORT,
                unsent: EMPTY_KEYBOARD_REPORT,
            }),
            report_signal: Signal::new(),
        })
    };

    let request_handler = {
        static USB_HANDLER: StaticCell<Handler> = StaticCell::new();
        // this panics if the functon is called twice
        USB_HANDLER.init(Handler)
    };

    let hid_state = {
        static HID_STATE: StaticCell<hid::State<'static>> = StaticCell::new();
        // this panics if the functon is called twice
        HID_STATE.init(hid::State::new())
    };

    let config = hid::Config {
        //report_descriptor: MouseReport::desc(),
        report_descriptor: KeyboardReport::desc(),
        request_handler: Some(request_handler),
        poll_ms: 2,
        max_packet_size: MAX_PACKET_SIZE as u16,
    };

    let stream = HidStream::new(builder, hid_state, config);

    // TODO: FIXME: safety comment or use something else
    let spawner = unsafe { Spawner::for_current_executor().await };

    spawner.spawn(report_task(stream, context).unwrap());
    spawner.spawn(event_listener_task(events, context).unwrap());

    log::info!("done setting up usb keyboard");
}

impl RequestHandler for Handler {
    fn get_report(&mut self, id: ReportId, buf: &mut [u8]) -> Option<usize> {
        log::info!("get_report({id:?}, {buf:?})");
        let _ = (id, buf);
        None
    }

    fn set_report(&mut self, id: ReportId, data: &[u8]) -> embassy_usb::control::OutResponse {
        log::info!("set_report({id:?}, {data:?})");
        let _ = (id, data);
        OutResponse::Rejected
    }

    fn get_idle_ms(&mut self, id: Option<ReportId>) -> Option<u32> {
        log::info!("get_idle_ms({id:?})");
        let _ = id;
        None
    }

    fn set_idle_ms(&mut self, id: Option<ReportId>, duration_ms: u32) {
        log::info!("set_idle_ms({id:?}, {duration_ms})");
        let _ = (id, duration_ms);
    }
}
type HidStream = HidReaderWriter<'static, Driver<'static, USB>, 256, 256>;

/// Capacity of the [button::Event] buffer in [event_listener_task]. A too small capacity may cause
/// events to be dropped.
pub const BUTTON_EVENT_BUF_LEN: usize = 32;

#[embassy_executor::task]
async fn event_listener_task(mut events: KbEvents, ctx: &'static Context) -> ! {
    let button_events =
        PubSubChannel::<NoopRawMutex, button::Event, BUTTON_EVENT_BUF_LEN, 1, 1>::new();
    let mut button_pub = button_events.publisher().unwrap();
    let mut button_sub = button_events.subscriber().unwrap();

    let r = select(
        button_events_to_report(ctx, &mut *button_sub),
        keypress_handler(&mut *events.subscriber, &mut *button_pub),
    )
    .await;

    // match hack because rust isn't smart enough.
    match r {
        Either::First(never) | Either::Second(never) => match never {},
    }
}

/// Listen for [button::Event]s and add them to the keyboard [Reports].
async fn button_events_to_report(
    ctx: &'static Context,
    button_sub: &mut Sub<'_, impl PubSubBehavior<button::Event>, button::Event>,
) -> ! {
    loop {
        let WaitResult::Message(event) = button_sub.next_message().await else {
            error!("lagged");
            continue;
        };

        loop {
            let mut r = ctx.reports.lock().await;
            match event {
                button::Event::PressKey(k) => {
                    r.actual.press_key(k);
                    r.unsent.press_key(k);
                }
                button::Event::PressMod(m) => {
                    r.actual.press_modifier(m);
                    r.unsent.press_modifier(m);
                }

                // we got a key release, but if the key press hasn't been sent yet, we
                // wait for a bit until it has.
                button::Event::ReleaseKey(k) if r.unsent.key_pressed(k) => {
                    ctx.report_signal.reset();
                    drop(r);
                    ctx.report_signal.wait().await;
                    continue;
                }
                button::Event::ReleaseMod(m) if r.unsent.modifier_pressed(m) => {
                    ctx.report_signal.reset();
                    drop(r);
                    ctx.report_signal.wait().await;
                    continue;
                }

                button::Event::ReleaseKey(k) => r.actual.release_key(k),
                button::Event::ReleaseMod(m) => r.actual.release_modifier(m),

                button::Event::Wait => {
                    ctx.report_signal.reset();
                    drop(r);
                    ctx.report_signal.wait().await;
                }
            }
            break;
        }
    }
}

#[embassy_executor::task]
async fn report_task(stream: HidStream, ctx: &'static Context) {
    if let Err(e) = write_reports(stream, ctx).await {
        log::error!("keyboard error: {e:?}");
    }
}

/// Write keyboard reports.
async fn write_reports(mut stream: HidStream, ctx: &'static Context) -> Result<(), Error> {
    stream.ready().await;
    loop {
        Timer::after(Duration::from_millis(2)).await;

        let report = {
            let mut reports = ctx.reports.lock().await;
            ctx.report_signal.signal(());
            reports.unsent = EMPTY_KEYBOARD_REPORT;
            reports.actual
        };

        if report.keycodes != EMPTY_KEYBOARD_REPORT.keycodes {
            log::trace!("keys: {:x?}", report.keycodes);
        }

        #[cfg(feature = "n-key-rollover")]
        stream.write(report.as_bytes()).await?;

        #[cfg(not(feature = "n-key-rollover"))]
        stream.write_serialize(&report).await?;
    }
}

#[derive(Debug)]
#[allow(dead_code)]
enum Error {
    Read(ReadError),
    Endpoint(EndpointError),
}

impl From<ReadError> for Error {
    fn from(value: ReadError) -> Self {
        Error::Read(value)
    }
}
impl From<EndpointError> for Error {
    fn from(value: EndpointError) -> Self {
        Error::Endpoint(value)
    }
}
