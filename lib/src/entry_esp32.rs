use embassy_executor::Spawner;
use embassy_time::{Duration, Timer};
use esp_hal::{
    gpio::{Level, Output, OutputConfig},
    spi::{self, Mode, master::Spi},
    time::Rate,
    timer::timg::TimerGroup,
};

#[cfg(feature = "wired-hemicom")]
use crate::hemicom::uart;
use core::fmt::Write;
use embassy_futures::select::{Either, select};

use crate::{
    board::{Board, MappedBoard},
    esp32_niceview::NiceView,
    event::{Half, switch::EventKind},
    keyboard::KbEvents,
    niceview::{Icon, KeyboardDisplay, TextVariant, color::Color, video_decoder::VideoDecoder},
    spawners::Spawners,
    util::stall,
};

// TODO: set up interrupt executors
// static EXECUTOR_HIGH: StaticCell<InterruptExecutor> = StaticCell::new();
// static EXECUTOR_MED: StaticCell<InterruptExecutor> = StaticCell::new();

const BAD_APPLE_COMPRESSED: &[u8; 1669901] =
    include_bytes!("../../resources/videos/bad_apple_compressed.bin");
const FRAMES_PER_SECOND: u64 = 30;
const FRAME_DURATION_MS: u64 = 1000 / FRAMES_PER_SECOND;

pub type InitFn = fn(Board) -> MappedBoard;

/// Keyboard firmware entrypoint for ESP32. Takes an [`InitFn`] which is responsible for defining
/// the board layout, for example to configure the keyboard switch pins for the left/right
/// keyboard halves.
pub async fn run(spawner: Spawner, init: InitFn) -> ! {
    // Log print panics usinng esp_println
    use esp_backtrace as _;

    // Initialize allocator
    esp_alloc::heap_allocator!(size: 32 * 1024);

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
        GPIO24: p.GPIO24,
        GPIO25: p.GPIO25,
        GPIO26: p.GPIO26,
        GPIO27: p.GPIO27,
        GPIO28: p.GPIO28,
        GPIO29: p.GPIO29,
        GPIO30: p.GPIO30,
    };

    let board: MappedBoard = init(board);

    let niceview = {
        // Required SPI config for the NiceView.
        let spi_config = spi::master::Config::default()
            .with_frequency(Rate::from_mhz(1))
            .with_mode(Mode::_0)
            .with_write_bit_order(spi::BitOrder::LsbFirst)
            .with_read_bit_order(spi::BitOrder::LsbFirst);

        // NiceView CS is active high.
        let cs = Output::new(p.GPIO23, Level::Low, OutputConfig::default());

        let spi = Spi::new(p.SPI2, spi_config)
            .expect("SPI config is valid")
            .with_sck(p.GPIO22)
            .with_mosi(p.GPIO21)
            .with_dma(p.DMA_CH0)
            .into_async();

        NiceView::new(spi, cs)
    };

    let half = board.keyboard.half;

    let Some([events1, events2, events3]) = board.keyboard.create(spawners).await else {
        log::error!("failed to create keyboard");
        stall().await;
    };
    spawners.low.spawn(test_log_keystrokes(events1).unwrap());

    spawners
        .low
        .spawn(niceview_task(niceview, half, events3).unwrap());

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

#[embassy_executor::task]
async fn test_log_keystrokes(mut events: KbEvents) {
    loop {
        let event = events.recv().await;
        log::info!("[test] got event: {event:?}");
    }
}

/// Draws `TK-Pie`, the keyboard half, and the last-pressed switch onto the NiceView display.
#[embassy_executor::task]
async fn niceview_task(
    mut display: crate::esp32_niceview::NiceView,
    half: crate::event::Half,
    mut events: KbEvents,
) {
    let half_label = match half {
        Half::Left => "Left",
        Half::Right => "Right",
    };

    let mut frames = {
        let mut f: VideoDecoder<{ NiceView::WIDTH }, { NiceView::HEIGHT }> =
            VideoDecoder::new(BAD_APPLE_COMPRESSED);
        f.get_frame(); // Skip first frame?
        f
    };

    display.clear_display().await;

    let mut last_switch: Option<usize> = None;

    loop {
        display.fill_white();

        match half {
            Half::Left => {
                display.draw_text("Tk", 10, 30, TextVariant::LargeBold);
                display.draw_icon(crate::niceview::Icon::Pie, 30, 4);
                display.draw_text(half_label, 10, 52, TextVariant::Large);
                if let Some(sw) = last_switch {
                    let mut buf = heapless::String::<16>::new();
                    let _ = write!(buf, "Switch {sw}");
                    display.draw_text(buf.as_str(), 10, 66, TextVariant::Regular);
                }
                // Image is 16x8, give it 2px margin.
                display.draw_icon(Icon::BatteryThreeQuarter, 160 - 18, 2);
            }
            Half::Right => {
                for x in 0..NiceView::WIDTH {
                    for y in 0..NiceView::HEIGHT {
                        if x > 140 && y < 12 {
                            // Leave space for battery icon.
                            continue;
                        }

                        let pixel = frames.buffer[x][y];
                        if pixel {
                            display.draw_pixel(x, y, Color::White);
                        } else {
                            display.draw_pixel(x, y, Color::Black);
                        }
                    }
                }
                // Image is 16x8, give it 2px margin.
                display.draw_icon(Icon::BatteryHalf, 160 - 18, 2);
            }
        }

        display.flush().await;

        match select(
            Timer::after(Duration::from_millis(FRAME_DURATION_MS)),
            events.recv(),
        )
        .await
        {
            Either::First(()) => {}
            Either::Second(ev) => {
                if let EventKind::Press { .. } = ev.kind {
                    last_switch = Some(ev.source_button);
                }
            }
        }
        frames.get_frame();
    }
}
