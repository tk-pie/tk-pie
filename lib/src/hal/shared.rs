pub mod uart {
    pub struct Config {
        pub baudrate: u32,
        pub data_bits: DataBits,
        pub stop_bits: StopBits,
        pub parity: Parity,
    }

    /// UART data bits
    pub enum DataBits {
        _5,
        _6,
        _7,
        _8,
    }

    /// UART stop bits
    pub enum StopBits {
        _1,
        _2,
    }

    /// UART parity
    pub enum Parity {
        None,
        Even,
        Odd,
    }
}
