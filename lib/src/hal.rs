//! This module abstracts between different HAL implementations.
//!
//! It exports a number of type aliases. For example, [`Input`], where the concrete type is from
//! `esp-hal` or `embassy-rp` (depending on compiler target), both of which implements
//! [`embedded_hal::digital::InputPin`].

pub mod shared;

/// Trait for abstracting between different HAL crates.
pub trait IHal {
    type AnyPin<'a>;
    type Input<'a>: embedded_hal::digital::InputPin
        + embedded_hal_async::digital::Wait
        + embedded_hal::digital::ErrorType;
    /// Configured UART device.
    type Uart: IUart;
}

pub trait IUart: embedded_io_async::Write + embedded_io_async::Read {
    type Peripheral;
    type TxPin;
    type RxPin;
    type Tx: embedded_io_async::Write;
    type Rx: embedded_io_async::Read;
    fn configure(
        p: Self::Peripheral,
        tx: Self::TxPin,
        rx: Self::RxPin,
        config: shared::uart::Config,
    ) -> Self;
    fn split(self) -> (Self::Tx, Self::Rx);
}

// Re-export Hal associated types for convenience

/// An unconfigured GPIO pin. See [`IHal::AnyPin`]
pub type AnyPin<'a> = <Hal as IHal>::AnyPin<'a>;
/// A GPIO input pin. See [`IHal::Input`]
pub type Input<'a> = <Hal as IHal>::Input<'a>;
/// UART device. See [`IHal::Uart`]
pub type Uart = <Hal as IHal>::Uart;
pub type UartTx = <Uart as IUart>::Tx;
pub type UartRx = <Uart as IUart>::Rx;

cfg_select! {
    target_arch = "arm" => {
        pub use rp2040::Rp2040Hal as Hal;
        mod rp2040;
    }
    target_arch = "riscv32" => {
        pub use esp32::EspHal as Hal;
        mod esp32;
    }
}
