use embassy_rp::{
    Peri,
    uart::{self, BufferedUart, BufferedUartRx, BufferedUartTx, DataBits},
};
use static_cell::StaticCell;

use crate::{hal::shared, interrupts::Irqs};

pub struct Rp2040Hal;

impl super::IHal for Rp2040Hal {
    type AnyPin<'a> = Peri<'a, embassy_rp::gpio::AnyPin>;
    type Input<'a> = embassy_rp::gpio::Input<'a>;
    type Uart = BufferedUart;
}

impl From<shared::uart::DataBits> for DataBits {
    fn from(data_bits: shared::uart::DataBits) -> Self {
        match data_bits {
            shared::uart::DataBits::_5 => DataBits::DataBits5,
            shared::uart::DataBits::_6 => DataBits::DataBits6,
            shared::uart::DataBits::_7 => DataBits::DataBits7,
            shared::uart::DataBits::_8 => DataBits::DataBits8,
        }
    }
}

impl From<shared::uart::StopBits> for uart::StopBits {
    fn from(data_bits: shared::uart::StopBits) -> Self {
        match data_bits {
            shared::uart::StopBits::_1 => uart::StopBits::STOP1,
            shared::uart::StopBits::_2 => uart::StopBits::STOP2,
        }
    }
}

impl From<shared::uart::Parity> for uart::Parity {
    fn from(parity: shared::uart::Parity) -> Self {
        match parity {
            shared::uart::Parity::None => uart::Parity::ParityNone,
            shared::uart::Parity::Even => uart::Parity::ParityEven,
            shared::uart::Parity::Odd => uart::Parity::ParityOdd,
        }
    }
}

impl<'a> super::IUart for BufferedUart {
    type Peripheral = Peri<'static, embassy_rp::peripherals::UART0>;
    type TxPin = Peri<'static, embassy_rp::peripherals::PIN_0>;
    type RxPin = Peri<'static, embassy_rp::peripherals::PIN_1>;
    type Tx = BufferedUartTx;
    type Rx = BufferedUartRx;

    fn configure(
        uart: Self::Peripheral,
        tx: Self::TxPin,
        rx: Self::RxPin,
        config: shared::uart::Config,
    ) -> Self {
        let shared::uart::Config {
            baudrate,
            data_bits,
            stop_bits,
            parity,
        } = config;

        static TX_BUF: StaticCell<[u8; 256]> = StaticCell::new();
        static RX_BUF: StaticCell<[u8; 256]> = StaticCell::new();

        let mut config = uart::Config::default();
        config.baudrate = baudrate;
        config.data_bits = data_bits.into();
        config.stop_bits = stop_bits.into();
        config.parity = parity.into();

        BufferedUart::new(
            uart,
            tx,
            rx,
            Irqs,
            TX_BUF.init_with(|| [0u8; 256]),
            RX_BUF.init_with(|| [0u8; 256]),
            config,
        )
    }

    fn split(self) -> (Self::Tx, Self::Rx) {
        self.split()
    }
}
