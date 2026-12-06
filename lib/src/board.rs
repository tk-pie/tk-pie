#[cfg(any(feature = "wired-hemicom", feature = "usb-hid"))]
use crate::hal::{self, IUart};
use crate::keyboard::KeyboardConfig;
#[cfg(target_arch = "arm")]
use crate::ws2812::Ws2812;
#[cfg(target_arch = "arm")]
use embassy_rp::{Peri, Peripherals, peripherals::*};

/// Pinouts for the ItsyBitsy (M0, IIRC)
#[allow(dead_code, non_snake_case)]
#[cfg(target_arch = "arm")]
pub struct Itsybitsy {
    pub USB: Peri<'static, USB>,
    pub UART0: Peri<'static, UART0>,
    pub PIO0: Peri<'static, PIO0>,
    pub PIO1: Peri<'static, PIO1>,
    pub DMA_CH0: Peri<'static, DMA_CH0>,
    pub DMA_CH1: Peri<'static, DMA_CH1>,
    pub DMA_CH2: Peri<'static, DMA_CH2>,
    pub DMA_CH3: Peri<'static, DMA_CH3>,
    pub DMA_CH4: Peri<'static, DMA_CH4>,
    pub DMA_CH5: Peri<'static, DMA_CH5>,
    pub DMA_CH6: Peri<'static, DMA_CH6>,
    pub DMA_CH7: Peri<'static, DMA_CH7>,
    pub DMA_CH8: Peri<'static, DMA_CH8>,
    pub DMA_CH9: Peri<'static, DMA_CH9>,
    pub DMA_CH10: Peri<'static, DMA_CH10>,
    // pins
    pub a0: Peri<'static, PIN_26>,
    pub a1: Peri<'static, PIN_27>,
    pub a2: Peri<'static, PIN_28>,
    pub a3: Peri<'static, PIN_29>,
    pub d24: Peri<'static, PIN_24>,
    pub d25: Peri<'static, PIN_25>,
    pub sck: Peri<'static, PIN_18>,
    pub mosi: Peri<'static, PIN_19>,
    pub miso: Peri<'static, PIN_20>,
    pub d2: Peri<'static, PIN_12>,
    pub d3: Peri<'static, PIN_5>,
    pub d4: Peri<'static, PIN_4>,
    pub rx: Peri<'static, PIN_1>,
    pub tx: Peri<'static, PIN_0>,
    pub sda: Peri<'static, PIN_2>,
    pub scl: Peri<'static, PIN_3>,
    pub d5: Peri<'static, PIN_14>,
    pub d7: Peri<'static, PIN_6>,
    pub d9: Peri<'static, PIN_7>,
    pub d10: Peri<'static, PIN_8>,
    pub d11: Peri<'static, PIN_9>,
    pub d12: Peri<'static, PIN_10>,
    pub d13: Peri<'static, PIN_11>,
    pub neopixel: Peri<'static, PIN_17>,
    pub neopixel_power: Peri<'static, PIN_16>,
}

#[cfg(target_arch = "arm")]
pub type Board = Itsybitsy;
#[cfg(all(target_arch = "riscv32", feature = "esp32c6"))]
#[expect(non_snake_case)]
pub struct Board {
    pub UART0: esp_hal::peripherals::UART0<'static>,

    pub GPIO0: esp_hal::peripherals::GPIO0<'static>,
    pub GPIO1: esp_hal::peripherals::GPIO1<'static>,
    pub GPIO2: esp_hal::peripherals::GPIO2<'static>,
    pub GPIO3: esp_hal::peripherals::GPIO3<'static>,
    pub GPIO4: esp_hal::peripherals::GPIO4<'static>,
    pub GPIO5: esp_hal::peripherals::GPIO5<'static>,
    pub GPIO6: esp_hal::peripherals::GPIO6<'static>,
    pub GPIO7: esp_hal::peripherals::GPIO7<'static>,
    pub GPIO8: esp_hal::peripherals::GPIO8<'static>,
    pub GPIO9: esp_hal::peripherals::GPIO9<'static>,
    pub GPIO10: esp_hal::peripherals::GPIO10<'static>,
    pub GPIO11: esp_hal::peripherals::GPIO11<'static>,
    pub GPIO12: esp_hal::peripherals::GPIO12<'static>,
    pub GPIO13: esp_hal::peripherals::GPIO13<'static>,
    pub GPIO14: esp_hal::peripherals::GPIO14<'static>,
    pub GPIO15: esp_hal::peripherals::GPIO15<'static>,
    pub GPIO16: esp_hal::peripherals::GPIO16<'static>,
    pub GPIO17: esp_hal::peripherals::GPIO17<'static>,
    pub GPIO18: esp_hal::peripherals::GPIO18<'static>,
    pub GPIO19: esp_hal::peripherals::GPIO19<'static>,
    pub GPIO20: esp_hal::peripherals::GPIO20<'static>,
    // GPIO 21-23 are used by the niceview.
    pub GPIO24: esp_hal::peripherals::GPIO24<'static>,
    pub GPIO25: esp_hal::peripherals::GPIO25<'static>,
    pub GPIO26: esp_hal::peripherals::GPIO26<'static>,
    pub GPIO27: esp_hal::peripherals::GPIO27<'static>,
    pub GPIO28: esp_hal::peripherals::GPIO28<'static>,
    pub GPIO29: esp_hal::peripherals::GPIO29<'static>,
    pub GPIO30: esp_hal::peripherals::GPIO30<'static>,
}

#[cfg(all(target_arch = "riscv32", feature = "esp32s31"))]
#[expect(non_snake_case)]
pub struct Board {
    pub UART0: esp_hal::peripherals::UART0<'static>,

    pub GPIO0: esp_hal::peripherals::GPIO0<'static>,
    pub GPIO1: esp_hal::peripherals::GPIO1<'static>,
    pub GPIO2: esp_hal::peripherals::GPIO2<'static>,
    pub GPIO3: esp_hal::peripherals::GPIO3<'static>,
    pub GPIO4: esp_hal::peripherals::GPIO4<'static>,
    pub GPIO5: esp_hal::peripherals::GPIO5<'static>,
    pub GPIO6: esp_hal::peripherals::GPIO6<'static>,
    pub GPIO7: esp_hal::peripherals::GPIO7<'static>,
    pub GPIO8: esp_hal::peripherals::GPIO8<'static>,
    pub GPIO9: esp_hal::peripherals::GPIO9<'static>,
    pub GPIO10: esp_hal::peripherals::GPIO10<'static>,
    pub GPIO11: esp_hal::peripherals::GPIO11<'static>,
    pub GPIO12: esp_hal::peripherals::GPIO12<'static>,
    pub GPIO13: esp_hal::peripherals::GPIO13<'static>,
    pub GPIO14: esp_hal::peripherals::GPIO14<'static>,
    pub GPIO15: esp_hal::peripherals::GPIO15<'static>,
    pub GPIO16: esp_hal::peripherals::GPIO16<'static>,
    pub GPIO17: esp_hal::peripherals::GPIO17<'static>,
    pub GPIO18: esp_hal::peripherals::GPIO18<'static>,
    pub GPIO19: esp_hal::peripherals::GPIO19<'static>,
    pub GPIO20: esp_hal::peripherals::GPIO20<'static>,
    pub GPIO21: esp_hal::peripherals::GPIO21<'static>,
    pub GPIO22: esp_hal::peripherals::GPIO22<'static>,
    pub GPIO23: esp_hal::peripherals::GPIO23<'static>,
    pub GPIO24: esp_hal::peripherals::GPIO24<'static>,
    pub GPIO25: esp_hal::peripherals::GPIO25<'static>,
    pub GPIO26: esp_hal::peripherals::GPIO26<'static>,
    pub GPIO27: esp_hal::peripherals::GPIO27<'static>,
}
/// A [Board] with the keyboard pins mapped.
#[allow(dead_code, non_snake_case)]
pub struct MappedBoard {
    pub keyboard: KeyboardConfig,

    #[cfg(target_arch = "arm")]
    #[cfg(feature = "usb-hid")]
    pub USB: Peri<'static, USB>,

    /// UART for communication between left and right board.
    #[cfg(feature = "wired-hemicom")]
    pub UART0: <hal::Uart as IUart>::Peripheral,
    /// UART RX pin.
    #[cfg(feature = "wired-hemicom")]
    pub rx: <hal::Uart as IUart>::RxPin,
    /// UART TX pin.
    #[cfg(feature = "wired-hemicom")]
    pub tx: <hal::Uart as IUart>::TxPin,

    /// The pin controlling the onboard ItsyBitsy neopixel
    #[cfg(target_arch = "arm")]
    pub neopixel: Ws2812<PIO0>,

    /// The pin controlling power for the onboard ItsyBitsy neopixel
    #[cfg(target_arch = "arm")]
    pub neopixel_power: Peri<'static, PIN_16>,
}

#[cfg(target_arch = "arm")]
impl From<embassy_rp::Peripherals> for Board {
    fn from(p: Peripherals) -> Self {
        Board {
            USB: p.USB,
            UART0: p.UART0,
            PIO0: p.PIO0,
            PIO1: p.PIO1,
            DMA_CH0: p.DMA_CH0,
            DMA_CH1: p.DMA_CH1,
            DMA_CH2: p.DMA_CH2,
            DMA_CH3: p.DMA_CH3,
            DMA_CH4: p.DMA_CH4,
            DMA_CH5: p.DMA_CH5,
            DMA_CH6: p.DMA_CH6,
            DMA_CH7: p.DMA_CH7,
            DMA_CH8: p.DMA_CH8,
            DMA_CH9: p.DMA_CH9,
            DMA_CH10: p.DMA_CH10,

            // pins
            a0: p.PIN_26,
            a1: p.PIN_27,
            a2: p.PIN_28,
            a3: p.PIN_29,
            d24: p.PIN_24,
            d25: p.PIN_25,
            sck: p.PIN_18,
            mosi: p.PIN_19,
            miso: p.PIN_20,
            d2: p.PIN_12,
            d3: p.PIN_5,
            d4: p.PIN_4,
            rx: p.PIN_1,
            tx: p.PIN_0,
            sda: p.PIN_2,
            scl: p.PIN_3,
            d5: p.PIN_14,
            d7: p.PIN_6,
            d9: p.PIN_7,
            d10: p.PIN_8,
            d11: p.PIN_9,
            d12: p.PIN_10,
            d13: p.PIN_11,
            neopixel: p.PIN_17,
            neopixel_power: p.PIN_16,
        }
    }
}
