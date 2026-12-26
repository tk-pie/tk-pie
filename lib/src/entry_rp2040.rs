use embassy_executor::{Executor, InterruptExecutor};
use embassy_rp::gpio::{Level, Output};
use embassy_rp::interrupt;
use embassy_rp::interrupt::{InterruptExt, Priority};
use embassy_time::Timer;
use static_cell::StaticCell;

use crate::{
    board::{Board, MappedBoard},
    lights::LightDriver,
    logger::LogOutput,
    rgb::Rgb,
    spawners::Spawners,
    util::stall,
    {allocator, rtt},
};
#[cfg(feature = "usb-hid")]
use crate::{logger::LogMultiplexer, usb};

static EXECUTOR_HIGH: InterruptExecutor = InterruptExecutor::new();
static EXECUTOR_MED: InterruptExecutor = InterruptExecutor::new();
static EXECUTOR_LOW: StaticCell<Executor> = StaticCell::new();

#[interrupt]
unsafe fn SWI_IRQ_1() {
    // SAFETY: We are in an interrupt handler.
    unsafe { EXECUTOR_HIGH.on_interrupt() }
}

#[interrupt]
unsafe fn SWI_IRQ_0() {
    // SAFETY: We are in an interrupt handler.
    unsafe { EXECUTOR_MED.on_interrupt() }
}

pub type InitFn = fn(Board) -> MappedBoard;

/// Keyboard firmware entrypoint for RP2040. Takes an [`InitFn`] which is responsible for defining
/// the board layout, for example to configure the keyboard switch pins for the left/right
/// keyboard halves.
pub fn run(init: InitFn) -> ! {
    let rtt_logger = rtt::init_rtt_logger();

    allocator::init();

    let p = embassy_rp::init(Default::default());
    let board = Board::from(p);

    interrupt::SWI_IRQ_1.set_priority(Priority::P2);
    let spawner_high = EXECUTOR_HIGH.start(interrupt::SWI_IRQ_1);

    interrupt::SWI_IRQ_0.set_priority(Priority::P3);
    let spawner_med = EXECUTOR_MED.start(interrupt::SWI_IRQ_0);

    let executor = EXECUTOR_LOW.init(Executor::new());
    executor.run(|spawner| {
        let spawners = Spawners {
            high: spawner_high,
            med: spawner_med,
            low: spawner,
        };

        spawner.spawn(main_task(board, init, rtt_logger, spawners).unwrap());
    });
}

#[embassy_executor::task]
async fn main_task(
    board: Board,
    init: InitFn,
    rtt_logger: &'static dyn LogOutput,
    spawners: Spawners,
) {
    let mut board: MappedBoard = init(board);
    let half = board.keyboard.half;

    let _neopixel_power = Output::new(board.neopixel_power, Level::High);

    //let mut neopixel = Ws2812::new(board.PIO0, Irqs, board.DMA_CH0, board.neopixel);
    //let neopixels_d5 = Ws2812::new(board.PIO1, Irqs, board.DMA_CH1, board.d5);

    let Some([events1, events2]) = board.keyboard.create(spawners).await else {
        log::error!("failed to create keyboard");
        return;
    };

    cfg_select! {
        feature = "wired-hemicom" => {
            crate::hemicom::uart::start(board.tx, board.rx, board.UART0, half, spawners, events2)
                .await;
        }
        _ => drop((half, events2)),
    }

    // TODO: delaying the logger until here is not ideal
    cfg_select! {
        feature = "usb-hid" => {
            let usb_logger = usb::driver::setup_logger_and_keyboard(board.USB, events1).await;
            LogMultiplexer::new(&[rtt_logger, usb_logger]).init();
        }
        _ => drop((rtt_logger, events1)),
    }

    log::error!("log_level: error");
    log::warn!("log_level: warn");
    log::info!("log_level: info");
    log::debug!("log_level: debug");
    log::trace!("log_level: trace");

    board.neopixel.write(&[Rgb::BLUE]).await;

    // fade the led after a few seconds
    Timer::after_secs(5).await;
    for b in (0u8..0xff).rev() {
        board.neopixel.write(&[Rgb::new(0, 0, b)]).await;
        Timer::after_millis(10).await;
    }

    stall().await
}
