//! Firmware for Tk🥧, esp32, left half.

#![cfg_attr(target_os = "none", no_main)]
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", feature(impl_trait_in_assoc_type))]

#[cfg(target_os = "none")]
extern crate alloc;

#[cfg(target_os = "none")] // only try to compile this for embedded
#[esp_rtos::main]
async fn main(spawner: embassy_executor::Spawner) -> ! {
    use alloc::vec::Vec;
    use tk_pie::{board::MappedBoard, event::Half, keyboard::KeyboardConfig, layer::Layer};

    tk_pie::run(spawner, |board| {
        use tk_pie::{keyboard::SWITCH_COUNT, ws2812::Ws2812};

        let layers = include_bytes!("left.layers.pc");
        let Ok(layers): Result<Vec<Vec<Layer>>, _> = postcard::from_bytes(layers) else {
            log::error!("Failed to deserialize layer config");
            #[expect(clippy::empty_loop)]
            loop {}
        };

        let keyboard = KeyboardConfig {
            half: Half::Left,
            pins: [
                // row 1
                // TODO: S1 (GPIOE)
                // TODO: S2 (GPIOE)
                // TODO: S3 (GPIOE)
                // TODO: S4 (GPIOE)
                board.GPIO19.into(), // S5
                board.GPIO20.into(), // S6
                // row 2
                // TODO: S7 (GPIOE)
                // TODO: S8 (GPIOE)
                // TODO: S9 (GPIOE)
                // TODO: S10 (GPIOE)
                board.GPIO9.into(),  // S11
                board.GPIO18.into(), // S12
                // row 3
                // TODO: S13 (GPIOE)
                // TODO: S14 (GPIOE)
                // TODO: S15 (GPIOE)
                // TODO: S16 (GPIOE)
                board.GPIO1.into(), // S17
                board.GPIO14.into(), // S18
                                    // row 4
                                    // TODO: S19 (GPIOE)
                                    // thumbpad
                                    // TODO: S20 (GPIOE)
                                    // TODO: S21 (GPIOE)
                                    // TODO: S22 (GPIOE)
            ],
            // the index of the LEDs is different than the switch index.
            // each number is the index of the LED for the switch of that index.
            // led_map: [4, 3, 2, 1, 0, 5, 6, 7, 8, 9, 14, 13, 12, 11, 10, 15, 16, 17],
            // TODO: fill this array with the correct values for all 22 switches
            led_map: [0, 1, 2, 3, 4, 5],
            // TODO: fill this array with the correct values for all 22 switches
            switch_coords: [
                (0, 1), // switch 0 is at x=0, y=1
                (1, 1), // etc..
                (2, 1),
                (3, 1),
                (4, 1),
                (5, 1),
                // (5, 2),
                // (4, 2),
                // (3, 2),
                // (2, 2),
                // (1, 2),
                // (0, 2),
                // (0, 3),
                // (1, 3),
                // (2, 3),
                // (3, 3),
                // (4, 3),
                // (5, 3),
                // (2, 4),
                // (3, 4),
                // (4, 4),
                // (5, 4),
            ],
            // #[cfg(feature = "esp32s31")]
            led_driver: Ws2812::new(
                board.PARL_IO,
                board.DMA_AXI_CH0,
                board.GPIO34.into(),
                SWITCH_COUNT,
            ), // TODO
            // #[cfg(feature = "esp32c6")]
            // led_driver: NoopLightDriver, // TODO
            layers,
        };

        MappedBoard { keyboard }
    })
    .await
}

#[cfg(not(target_os = "none"))] // stub main for non-embedded targets
fn main() {
    panic!("Wrong! You must specify another --target when building this crate.")
}
