use esp_hal::{
    Async,
    uart::{self, Config, DataBits, StopBits, Uart, UartRx, UartTx},
};

use super::shared;

pub struct EspHal;

impl super::IHal for EspHal {
    type AnyPin<'a> = esp_hal::gpio::AnyPin<'a>;
    type Input<'a> = esp_hal::gpio::Input<'a>;
    type Uart = Uart<'static, Async>;
}

impl From<shared::uart::DataBits> for DataBits {
    fn from(data_bits: shared::uart::DataBits) -> Self {
        match data_bits {
            shared::uart::DataBits::_5 => DataBits::_5,
            shared::uart::DataBits::_6 => DataBits::_6,
            shared::uart::DataBits::_7 => DataBits::_7,
            shared::uart::DataBits::_8 => DataBits::_8,
        }
    }
}

impl From<shared::uart::StopBits> for StopBits {
    fn from(data_bits: shared::uart::StopBits) -> Self {
        match data_bits {
            shared::uart::StopBits::_1 => StopBits::_1,
            shared::uart::StopBits::_2 => StopBits::_2,
        }
    }
}

impl From<shared::uart::Parity> for uart::Parity {
    fn from(parity: shared::uart::Parity) -> Self {
        match parity {
            shared::uart::Parity::None => uart::Parity::None,
            shared::uart::Parity::Even => uart::Parity::Even,
            shared::uart::Parity::Odd => uart::Parity::Odd,
        }
    }
}

impl super::IUart for Uart<'static, Async> {
    type Peripheral = esp_hal::peripherals::UART0<'static>;
    type TxPin = esp_hal::peripherals::GPIO0<'static>;
    type RxPin = esp_hal::peripherals::GPIO1<'static>;
    type Tx = UartTx<'static, Async>;
    type Rx = UartRx<'static, Async>;

    fn configure(
        uart: Self::Peripheral,
        tx: Self::TxPin,
        rx: Self::RxPin,
        config: shared::uart::Config,
    ) -> Self {
        let config = Config::default()
            .with_baudrate(config.baudrate)
            .with_parity(config.parity.into())
            .with_stop_bits(config.stop_bits.into())
            .with_data_bits(config.data_bits.into());
        Uart::new(uart, config)
            .expect("Failed to configure UART") // TODO
            .with_tx(tx)
            .with_rx(rx)
            .into_async()
    }

    fn split(self) -> (Self::Tx, Self::Rx) {
        let (rx, tx) = self.split();
        (tx, rx)
    }
}
