use core::{fmt::Write, panic::PanicInfo};

use crate::rtt::rtt_write;

#[cfg(target_arch = "arm")]
#[panic_handler]
fn panic_blink(info: &PanicInfo) -> ! {
    use embassy_rp::gpio::{Level, Output};

    cortex_m::interrupt::disable();

    let _ = write!(&mut Writer, "{info}");

    // SAFETY: we panicked, so no other code will be running.
    let p = unsafe { embassy_rp::Peripherals::steal() };
    // Turn on the itsybitsy LED
    // TODO: dont hardcode PIN_11 here
    let _led = Output::new(p.PIN_11, Level::High);

    cortex_m::asm::udf()
}

/// Write to RTT
struct Writer;

impl core::fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> Result<(), core::fmt::Error> {
        rtt_write(s);
        Ok(())
    }
}
