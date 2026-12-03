//! GPIO Extender driver
//!
//! Model number: PCA9555PW
//!
//! Datasheet: <https://www.mouser.se/datasheet/3/118/1/PCA9555.pdf>
//!
//! ```ignore
//! let mut expander = GpioExpander::new(i2c, address);
//!
//! expander.configure_inputs().await?;
//! expander.set_polarity(0xff, 0xff).await?;
//!
//! let ports = expander.read_inputs().await?;
//! ```

use embedded_hal_async::i2c::I2c;

#[repr(u8)]
#[derive(Clone, Copy, Debug)]
enum Command {
    InputPort0 = 0,
    #[expect(dead_code)]
    InputPort1 = 1,
    #[expect(dead_code)]
    OutputPort0 = 2,
    #[expect(dead_code)]
    OutputPort1 = 3,
    PolarityInversionPort0 = 4,
    #[expect(dead_code)]
    PolarityInversionPort1 = 5,
    ConfigurationPort0 = 6,
    #[expect(dead_code)]
    ConfigurationPort1 = 7,
}

pub struct GpioExpander<I2C> {
    i2c: I2C,
    address: u8,
}

#[derive(Debug, PartialEq)]
pub struct InputPorts {
    pub port0: u8,
    pub port1: u8,
}

impl From<[u8; 2]> for InputPorts {
    fn from(value: [u8; 2]) -> Self {
        Self {
            port0: value[0],
            port1: value[1],
        }
    }
}

impl<I2C: I2c> GpioExpander<I2C> {
    pub fn new(i2c: I2C, address: u8) -> Self {
        Self { i2c, address }
    }

    pub async fn read_inputs(&mut self) -> Result<InputPorts, I2C::Error> {
        let mut ports = [0u8; 2];

        self.i2c
            .write_read(self.address, &[Command::InputPort0 as u8], &mut ports)
            .await?;

        Ok(ports.into())
    }

    pub async fn configure_inputs(&mut self) -> Result<(), I2C::Error> {
        self.i2c
            .write(
                self.address,
                &[Command::ConfigurationPort0 as u8, 0xff, 0xff],
            )
            .await
    }

    pub async fn set_polarity(&mut self, port0: u8, port1: u8) -> Result<(), I2C::Error> {
        self.i2c
            .write(
                self.address,
                &[Command::PolarityInversionPort0 as u8, port0, port1],
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use embedded_hal_mock::eh1::i2c::{Mock as I2cMock, Transaction};

    #[test]
    fn read_input_returns_ports() {
        let expectations = [Transaction::write_read(
            0x20,                           // test address
            vec![0],                        // select the import port 0
            vec![0b1010_0101, 0b0101_1010], // mock chip response
        )];

        let i2c = I2cMock::new(&expectations);
        let mut expander = GpioExpander::new(i2c, 0x20);

        let ports = embassy_futures::block_on(expander.read_inputs()).unwrap();

        assert_eq!(
            ports,
            InputPorts {
                port0: 0b1010_0101,
                port1: 0b0101_1010
            }
        );

        expander.i2c.done();
    }

    #[test]
    fn configure_inputs_sets_both_ports_to_inputs() {
        let expectations = [Transaction::write(0x20, vec![6, 0xff, 0xff])];

        let i2c = I2cMock::new(&expectations);
        let mut expander = GpioExpander::new(i2c, 0x20);

        embassy_futures::block_on(expander.configure_inputs()).unwrap();

        expander.i2c.done();
    }

    #[test]
    fn set_polarity_masks_correctly() {
        let expectations = [Transaction::write(0x20, vec![4, 0xff, 0x00])];

        let i2c = I2cMock::new(&expectations);
        let mut expander = GpioExpander::new(i2c, 0x20);

        embassy_futures::block_on(expander.set_polarity(0xff, 0x00)).unwrap();

        expander.i2c.done();
    }

    #[test]
    fn read_inputs_returns_i2c_error() {
        use embedded_hal::i2c::ErrorKind;

        let expectations =
            [Transaction::write_read(0x20, vec![0], vec![0, 0]).with_error(ErrorKind::Other)];

        let i2c = I2cMock::new(&expectations);
        let mut expander = GpioExpander::new(i2c, 0x20);

        let result = embassy_futures::block_on(expander.read_inputs());

        assert_eq!(result, Err(ErrorKind::Other));
        expander.i2c.done();
    }
}
