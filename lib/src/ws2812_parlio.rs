use core::cmp::min;

use alloc::boxed::Box;
use alloc::vec;
use esp_hal::Async;
use esp_hal::dma::aligned::DmaAlignedMut;
use esp_hal::dma::{DmaDescriptor, DmaTxBuf};
use esp_hal::gpio::{AnyPin, NoPin};
use esp_hal::parl_io::{ParlIo, ParlIoTx, TxConfig, TxOneBit};
use esp_hal::peripherals::{DMA_AXI_CH0, PARL_IO};
use esp_hal::time::Rate;
use zerocopy::IntoBytes;

use crate::lights::LightDriver;
use crate::rgb::Rgb;

/// Ws2812 driver using rp2040 PIO peripheral.
pub struct Ws2812 {
    state: Option<State>,
}

struct State {
    tx: ParlIoTx<'static, Async>,
    dma_buf: DmaTxBuf,
}

/// Clock frequency of the WS2812.
const WS2812_FREQ: u32 = 800_000;

/// Clock frequency required on our end to send data to the WS2812.
const PARLIO_FREQ: u32 = WS2812_FREQ * BITS_PER_BIT as u32;

/// Red, green, and blue.
const RGB_COMPONENTS: usize = 3;

/// Number of bits used to encode a single bit.
/// This is the bitlength of [HIGH] and [LOW].
const BITS_PER_BIT: usize = 8;

/// Waveform for sending a single high bit to the WS2812.
const HIGH: u8 = 0b1111_1000;
/// Waveform for sending a single low bit to the WS2812.
const LOW: u8 = 0b1100_0000;

/// Max number of bytes supported by PARLIO
const PARLIO_MAX_BYTES: usize = 65535;

/// Max number of bytes supported by per descriptor entry
const PARLIO_MAX_BYTES_PER_DESCRIPTOR: usize = 4095;

impl Ws2812 {
    pub fn new(
        parlio: PARL_IO<'static>,
        dma: DMA_AXI_CH0<'static>,
        tx_pin: AnyPin<'static>,
        number_of_leds: usize,
    ) -> Self {
        let parlio = ParlIo::new(parlio, dma)
            .expect("DMA channel must be compatible with PARL_IO peripheral")
            .into_async();

        let config = TxConfig::default()
            .with_frequency(Rate::from_hz(PARLIO_FREQ))
            .with_bit_order(esp_hal::parl_io::BitPackOrder::Lsb);
        let tx = parlio
            .tx
            .with_config(TxOneBit::new(tx_pin), NoPin, config)
            .expect("Configure PARLIO");

        // Use Box::leak since DMA requires all buffers to be 'static
        // Maybe we should just use `static`s instead of allocating?
        let len = number_of_leds * RGB_COMPONENTS * BITS_PER_BIT;
        let len_u64 = len.div_ceil(size_of::<u64>());
        // Byte buffer must be 64-bit aligned, so we use Vec<u64> and cast it to a &[u8] later.
        let buf: &mut [u64] = Box::leak(vec![0u64; len_u64].into_boxed_slice());
        let buf: &mut [u8] = buf.as_mut_bytes();

        let descriptors_required = len.div_ceil(PARLIO_MAX_BYTES_PER_DESCRIPTOR);
        let descriptors =
            Box::leak(vec![DmaDescriptor::EMPTY; descriptors_required].into_boxed_slice());

        let buf = DmaAlignedMut::new(buf).expect("buf is 64-bit aligned");
        let descriptors = DmaAlignedMut::new(descriptors).expect("DmaDescriptor is 64-bit aligned");
        let dma_buf = DmaTxBuf::new(descriptors, buf).expect("create DmaTxBuf");

        Self {
            state: Some(State { tx, dma_buf }),
        }
    }
}

#[inline(always)]
fn get_bit(byte: u8, bit_index: u8) -> bool {
    ((byte >> bit_index) & 1) != 0
}

#[inline(always)]
fn bit_to_waveform(byte: u8, bit_index: u8) -> u8 {
    if get_bit(byte, bit_index) { HIGH } else { LOW }
}

impl LightDriver for Ws2812 {
    async fn write(&mut self, colors: &[Rgb]) {
        let len = colors.len() * RGB_COMPONENTS * BITS_PER_BIT;

        if len > PARLIO_MAX_BYTES {
            log::error!("Buffer length {len} exceeds {PARLIO_MAX_BYTES}");
            return;
        }

        let State { tx, mut dma_buf } = self.state.take().expect("state is always Some");
        if len > dma_buf.capacity() {
            log::error!("Buffer length {len} exceeds {}", dma_buf.capacity());
            return;
        }

        // Convert rgbs into a parlio waveform.
        let waveforms = colors
            .iter()
            // Split RGB into bytes
            .map(|rgb| rgb.components())
            .flat_map(|[r, g, b]| [g, r, b])
            // Unfold each bit into one waveform byte
            .flat_map(|byte| [7, 6, 5, 4, 3, 2, 1, 0].map(|i| bit_to_waveform(byte, i)));

        // Copy waveform into DMA buffer
        let n = min(len, PARLIO_MAX_BYTES);
        dma_buf.set_length(n);
        let buf = dma_buf.as_mut_slice();
        for (waveform, buf_slot) in waveforms.zip(buf) {
            *buf_slot = waveform;
        }

        let mut transfer = match tx.write(n, dma_buf) {
            Ok(transfer) => transfer,
            Err((e, tx, dma_buf)) => {
                log::error!("WS2812 error: {e:?}");
                self.state = Some(State { tx, dma_buf });
                return;
            }
        };

        transfer.wait_for_done().await;
        let (result, tx, dma_buf) = transfer.wait();

        self.state = Some(State { tx, dma_buf });

        if let Err(e) = result {
            log::error!("WS2812 error: {e:?}");
        }

        // TODO: sleep for 50µs to ensure reset?
    }
}
