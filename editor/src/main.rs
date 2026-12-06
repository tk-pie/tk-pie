// Guard against trying to compile this on embedded
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
mod app;

#[cfg(not(target_os = "none"))]
fn main() -> eyre::Result<()> {
    app::run()
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic_blink(_info: &core::panic::PanicInfo) -> ! {
    unreachable!()
}
