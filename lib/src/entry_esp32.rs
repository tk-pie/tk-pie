use embassy_executor::Spawner;
use embassy_sync::pubsub::WaitResult;
#[cfg(feature = "bluetooth")]
use embassy_sync::pubsub::{PubSubChannel, Publisher, Subscriber};
use esp_hal::timer::timg::TimerGroup;

#[cfg(feature = "wired-hemicom")]
use crate::hemicom::uart;
#[cfg(feature = "bluetooth")]
use crate::{event::button, util::CS};

#[cfg(feature = "bluetooth")]
use {
    crate::bluetooth, embassy_crypto_rustcrypto as _, esp_radio::ble::controller::BleConnector,
    trouble_host::prelude::ExternalController,
};

use crate::{
    board::{Board, MappedBoard},
    keyboard::KbEvents,
    spawners::Spawners,
    util::stall,
};

// TODO: set up interrupt executors
// static EXECUTOR_HIGH: StaticCell<InterruptExecutor> = StaticCell::new();
// static EXECUTOR_MED: StaticCell<InterruptExecutor> = StaticCell::new();

pub type InitFn = fn(Board) -> MappedBoard;

const BUTTON_SUBS_MAX: usize = 8;

/// Keyboard firmware entrypoint for ESP32. Takes an [`InitFn`] which is responsible for defining
/// the board layout, for example to configure the keyboard switch pins for the left/right
/// keyboard halves.
pub async fn run(spawner: Spawner, init: InitFn) -> ! {
    // Log print panics usinng esp_println
    use esp_backtrace as _;

    // Initialize allocator
    esp_alloc::heap_allocator!(size: 128 * 1024);

    // Embed crate info in firmware using esp_idf bootloader format
    esp_bootloader_esp_idf::esp_app_desc!();

    // Use esp_println as the `log` logger
    esp_println::logger::init_logger_from_env(); // Check ESP_LOG

    let p = esp_hal::init(Default::default());

    let timg0 = TimerGroup::new(p.TIMG0);

    // TODO: try `start_with_idle_hook` to improve battery life (experimental)
    esp_rtos::start(timg0.timer0, p.FROM_CPU_INTR0);

    let spawners = Spawners {
        // TODO: set up interrupt executors
        high: spawner,
        med: spawner,
        low: spawner,
    };

    let board = Board {
        UART0: p.UART0,
        GPIO0: p.GPIO0,
        GPIO1: p.GPIO1,
        GPIO2: p.GPIO2,
        GPIO3: p.GPIO3,
        GPIO4: p.GPIO4,
        GPIO5: p.GPIO5,
        GPIO6: p.GPIO6,
        GPIO7: p.GPIO7,
        GPIO8: p.GPIO8,
        GPIO9: p.GPIO9,
        GPIO10: p.GPIO10,
        GPIO11: p.GPIO11,
        GPIO12: p.GPIO12,
        GPIO13: p.GPIO13,
        GPIO14: p.GPIO14,
        GPIO15: p.GPIO15,
        GPIO16: p.GPIO16,
        GPIO17: p.GPIO17,
        GPIO18: p.GPIO18,
        GPIO19: p.GPIO19,
        GPIO20: p.GPIO20,
        GPIO21: p.GPIO21,
        GPIO22: p.GPIO22,
        GPIO23: p.GPIO23,
        GPIO24: p.GPIO24,
        GPIO25: p.GPIO25,
        GPIO26: p.GPIO26,
        GPIO27: p.GPIO27,
        GPIO28: p.GPIO28,
        GPIO29: p.GPIO29,
        GPIO30: p.GPIO30,
    };

    let board: MappedBoard = init(board);
    #[cfg(feature = "wired-hemicom")]
    let half = board.keyboard.half;
    let Some([events1, events2]) = board.keyboard.create(spawners).await else {
        log::error!("failed to create keyboard");
        stall().await;
    };
    spawners
        .low
        .spawn(test_log_keystrokes(BUTTON_EVENTS.subscriber().unwrap()).unwrap());

    static BUTTON_EVENTS: PubSubChannel<CS, button::Event, 32, BUTTON_SUBS_MAX, 1> =
        PubSubChannel::new();
    let button_pub = BUTTON_EVENTS.publisher().unwrap();
    spawners
        .low
        .spawn(keypress_handler_task(events1, button_pub).unwrap());
    #[cfg(feature = "bluetooth")]
    {
        let button_sub = BUTTON_EVENTS.subscriber().unwrap();
        let bluetooth = p.BT;
        spawners.low.spawn(ble_task(bluetooth, button_sub).unwrap());
    }

    #[cfg(not(feature = "wired-hemicom"))]
    drop(events2);
    #[cfg(feature = "wired-hemicom")]
    uart::start(board.tx, board.rx, board.UART0, half, spawners, events2).await;

    log::error!("log_level: error");
    log::warn!("log_level: warn");
    log::info!("log_level: info");
    log::debug!("log_level: debug");
    log::trace!("log_level: trace");

    stall().await
}

use crate::keypress_handler::keypress_handler;

#[cfg(feature = "bluetooth")]
#[embassy_executor::task]
async fn keypress_handler_task(
    mut events: KbEvents,
    mut publisher: Publisher<'static, CS, button::Event, 32, BUTTON_SUBS_MAX, 1>,
) {
    keypress_handler(&mut events.subscriber, &mut publisher).await;
}

#[cfg(feature = "bluetooth")]
#[embassy_executor::task]
async fn ble_task(
    bluetooth: esp_hal::peripherals::BT<'static>,
    mut sub: Subscriber<'static, CS, button::Event, 32, BUTTON_SUBS_MAX, 1>,
) {
    let connector = BleConnector::new(bluetooth, Default::default()).unwrap();
    let controller: ExternalController<BleConnector<'_>, 20> = ExternalController::new(connector);
    bluetooth::run(controller, &mut sub).await;
}

#[embassy_executor::task]
async fn test_log_keystrokes(
    mut sub: Subscriber<'static, CS, button::Event, 32, BUTTON_SUBS_MAX, 1>,
) {
    loop {
        let event = match sub.next_message().await {
            WaitResult::Lagged(_) => continue,
            WaitResult::Message(m) => m,
        };
        log::info!("[test] got event: {event:?}");
    }
}
