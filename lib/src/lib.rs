#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(all(target_os = "none"), feature(impl_trait_in_assoc_type))]

extern crate alloc;

#[cfg(all(target_os = "none", target_arch = "arm"))]
extern crate cortex_m_rt;

#[cfg(target_os = "none")]
pub mod board;
#[cfg(target_os = "none")]
pub mod hal;
#[cfg(target_os = "none")]
pub mod keyboard;
#[cfg(target_os = "none")]
pub mod spawners;

#[cfg(all(target_os = "none", target_arch = "arm"))]
pub mod allocator;
#[cfg(all(target_os = "none", target_arch = "arm"))]
pub mod interrupts;
#[cfg(all(target_os = "none", target_arch = "arm"))]
pub mod panic_handler;
#[cfg(all(target_os = "none", target_arch = "arm"))]
#[path = "./ws2812_pio.rs"]
pub mod ws2812;
#[cfg(all(target_os = "none", target_arch = "riscv32"))]
#[path = "./ws2812_parlio.rs"]
pub mod ws2812;

pub mod atomics;
pub mod button;
pub mod button_layout;
pub mod event;
pub mod gpio_expander;
pub mod hemicom;
pub mod keypress_handler;
pub mod keys;
pub mod layer;
pub mod lights;
pub mod logger;
pub mod rgb;
pub mod rtt;
pub mod serial_proto;
pub mod usb;
pub mod util;

#[cfg(all(feature = "bluetooth", target_os = "none", target_arch = "riscv32"))]
pub mod bluetooth;
pub mod hid_report;

#[cfg(all(target_os = "none", target_arch = "arm"))]
mod entry_rp2040;
#[cfg(all(target_os = "none", target_arch = "arm"))]
pub use entry_rp2040::*;
#[cfg(all(target_os = "none", target_arch = "riscv32"))]
mod entry_esp32;
#[cfg(all(target_os = "none", target_arch = "riscv32"))]
pub use entry_esp32::*;

/// Platform-independant niceview implementation.
#[cfg(feature = "niceview")]
pub mod niceview;

/// ESP32 integration of niceview display.
#[cfg(all(target_os = "none", target_arch = "riscv32", feature = "niceview"))]
pub mod esp32_niceview;
