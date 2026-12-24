mod lights;

use core::sync::atomic::Ordering;

use alloc::vec::Vec;
use embassy_sync::{
    pubsub::{ImmediatePublisher, PubSubChannel, Subscriber},
    watch::Watch,
};
use embassy_time::{Duration, Instant, Timer};
use log::{debug, error, info, warn};
use static_cell::StaticCell;

#[cfg(target_arch = "riscv32")]
use crate::lights::NoopLightDriver;

#[cfg(target_arch = "arm")]
use crate::ws2812::Ws2812;
#[cfg(target_arch = "arm")]
use embassy_rp::{
    gpio::{Pin, Pull},
    peripherals::PIO1,
};

use crate::{
    atomics::AtomicCoord,
    button::{Button, LayerDir, LayerShift},
    event::{
        Half,
        switch::{Event, EventKind},
    },
    hal::{AnyPin, Input},
    layer::{Layer, Layers},
    lights::Lights,
    serial_proto::{
        borrowed::DeviceMsg,
        owned::{ChangeLayer, SwitchPress, SwitchRelease},
    },
    spawners::Spawners,
    usb::serial::serial_send,
    util::{CS, SwapCell, SwapCellRead},
};

#[cfg(target_arch = "arm")]
type LedDriver = Ws2812<PIO1>;

// TODO: Implement LED driver for RISC-V
#[cfg(target_arch = "riscv32")]
type LedDriver = NoopLightDriver;

pub struct KeyboardConfig {
    /// Whether this is the left or right board.
    pub half: Half,
    /// Array of input pins of each switch
    pub pins: [AnyPin<'static>; SWITCH_COUNT],
    /// Array of LED indices of each switch
    pub led_map: [usize; SWITCH_COUNT],
    /// X,Y coordinate of each switch. Used for switch LED animations.
    pub switch_coords: [(u16, u16); SWITCH_COUNT],
    /// Matrix of layers. Stored as rows of columns.
    pub layers: Vec<Vec<Layer>>,
    pub led_driver: LedDriver,
}

struct State {
    /// Which board is this.
    half: Half,
    current_layer: AtomicCoord,
    layer_cols: usize,
    layer_rows: usize,
    layers: SwapCellRead<Layers>,
    /// Array of LED indices of each switch
    led_map: [usize; SWITCH_COUNT],
    /// X,Y coordinate of each switch. Used for switch LED animations.
    switch_coords: [(u16, u16); SWITCH_COUNT],
    lights: Lights<LedDriver, SWITCH_COUNT>,
}

/// Number of [KbEvents] returned by [KeyboardConfig::create].
pub const KB_SUBSCRIBERS: usize = 3;

/// Max number of subscribers for [KB_EVENTS]. Equals [KB_SUBSCRIBERS] plus the two used by
/// [layer_switch_task] and [lights::task].
const ACTUAL_KB_SUBSCRIBERS: usize = KB_SUBSCRIBERS + 2;

const KB_EVENT_CAP: usize = 128;
/// The layer the keyboard is on, as (x, y) in the layer matrix.
pub static ACTIVE_LAYER: Watch<CS, (u16, u16), 2> = Watch::new();

static KB_EVENTS: PubSubChannel<CS, Event, KB_EVENT_CAP, ACTUAL_KB_SUBSCRIBERS, 0> =
    PubSubChannel::new();
pub struct KbEvents {
    pub subscriber: Subscriber<'static, CS, Event, KB_EVENT_CAP, ACTUAL_KB_SUBSCRIBERS, 0>,
    pub publisher: ImmediatePublisher<'static, CS, Event, KB_EVENT_CAP, ACTUAL_KB_SUBSCRIBERS, 0>,
}

pub struct KbEventsTx {
    publisher: ImmediatePublisher<'static, CS, Event, KB_EVENT_CAP, ACTUAL_KB_SUBSCRIBERS, 0>,
}

pub struct KbEventsRx {
    subscriber: Subscriber<'static, CS, Event, KB_EVENT_CAP, ACTUAL_KB_SUBSCRIBERS, 0>,
}

impl KeyboardConfig {
    pub async fn create(self, spawners: Spawners) -> Option<[KbEvents; KB_SUBSCRIBERS]> {
        if self.layers.is_empty() {
            error!("no layers defined");
            return None;
        }

        info!(
            "setting up keyboard layout with {} layer(s)",
            self.layers.len()
        );

        for (y, row) in self.layers.iter().enumerate() {
            for (x, layer) in row.iter().enumerate() {
                if layer.buttons.len() != SWITCH_COUNT {
                    warn!(
                        "layer ({x}, {y}) defines {} buttons, but there are {SWITCH_COUNT} switches",
                        layer.buttons.len(),
                    )
                }
            }
        }

        let layer_cols = self.layers.iter().map(|row| row.len()).max().unwrap_or(0);
        let layer_rows = self.layers.len();

        static LAYERS: StaticCell<SwapCell<Layers>> = StaticCell::new();
        let layers = LAYERS.init_with(|| SwapCell::new(self.layers));
        let (layers_read, layers_write) = layers.split();

        #[cfg(target_arch = "riscv32")]
        spawners.low.spawn(
            crate::config::config_task(layers_read.clone(), layers_write).unwrap(),
        );
        #[cfg(not(target_arch = "riscv32"))]
        let _ = layers_write;

        static STATE: StaticCell<State> = StaticCell::new();
        let state = STATE.init_with(|| State {
            half: self.half,
            current_layer: AtomicCoord::new(),
            layer_cols,
            layer_rows,
            layers: layers_read,
            lights: Lights::new(self.led_driver),
            led_map: self.led_map,
            switch_coords: self.switch_coords,
        });

        for (i, pin) in self.pins.into_iter().enumerate() {
            let Ok(token) = switch_task(i, pin, state) else {
                error!("failed to spawn switch task, pool_size mismatch?");
                break;
            };
            spawners.high.spawn(token);
        }

        spawners.med.spawn(
            layer_switch_task(
                KbEvents {
                    publisher: KB_EVENTS.immediate_publisher(),
                    subscriber: KB_EVENTS
                        .subscriber()
                        .expect("Not enough KbEvents allocated"),
                },
                state,
            )
            .unwrap(),
        );

        spawners.low.spawn(
            lights::task(
                KbEvents {
                    publisher: KB_EVENTS.immediate_publisher(),
                    subscriber: KB_EVENTS
                        .subscriber()
                        .expect("Not enough KbEvents allocated"),
                },
                state,
            )
            .unwrap(),
        );

        Some([(); KB_SUBSCRIBERS].map(|_| {
            KbEvents {
                publisher: KB_EVENTS.immediate_publisher(),
                subscriber: KB_EVENTS
                    .subscriber()
                    .expect("Not enough KbEvents allocated"),
            }
        }))
    }
}

impl KbEvents {
    pub async fn send(&mut self, event: Event) {
        self.publisher.publish_immediate(event);
    }

    pub async fn recv(&mut self) -> Event {
        self.subscriber.next_message_pure().await
    }

    pub fn split(self) -> (KbEventsRx, KbEventsTx) {
        let tx = KbEventsTx {
            publisher: self.publisher,
        };
        let rx = KbEventsRx {
            subscriber: self.subscriber,
        };
        (rx, tx)
    }
}

impl KbEventsRx {
    pub async fn recv(&mut self) -> Event {
        self.subscriber.next_message_pure().await
    }
}

impl KbEventsTx {
    pub fn send(&mut self, event: Event) {
        self.publisher.publish_immediate(event);
    }
}

// TODO: make all of these configurable
pub const MOD_TAP_TIME: Duration = Duration::from_millis(200);
pub const DEBOUNCE_THRESHOLD: Duration = Duration::from_millis(15);
pub const SWITCH_COUNT: usize = cfg_select! {
    target_arch = "arm" => 18,
    target_arch = "riscv32" => 6, // TODO
};

/// Task for monitoring a single switch pin, and handling button presses.
#[cfg(target_arch = "arm")]
#[embassy_executor::task(pool_size = 18)]
async fn switch_task(switch_num: usize, pin: AnyPin<'static>, state: &'static State) -> ! {
    let _pin_nr = pin.pin();
    let pin = Input::new(pin, Pull::Up);
    switch_task_inner(switch_num, pin, state).await
}

/// Task for monitoring a single switch pin, and handling button presses.
#[cfg(target_arch = "riscv32")]
#[embassy_executor::task(pool_size = 18)]
async fn switch_task(switch_num: usize, pin: AnyPin<'static>, state: &'static State) -> ! {
    use esp_hal::gpio::{InputConfig, Pull};
    let pin = Input::new(pin, InputConfig::default().with_pull(Pull::Up));
    switch_task_inner(switch_num, pin, state).await
}

async fn switch_task_inner(switch_num: usize, mut pin: Input<'static>, state: &'static State) -> ! {
    let events = KB_EVENTS.immediate_publisher();
    loop {
        // pins are pull-up, so when the switch is pressed they are brought low.
        pin.wait_for_low().await;
        let pressed_at = Instant::now();

        // TODO: do we need debouncing?

        // get current layer
        let (x, y) = state.current_layer.load(Ordering::Relaxed);

        let layers = state.layers.read();
        let Some(Layer { buttons }) = layers
            .get(usize::from(y))
            .and_then(|row| row.get(usize::from(x)))
        else {
            // currently layer is null, do nothing
            pin.wait_for_high().await;
            continue;
        };

        let button = buttons.get(switch_num).cloned();
        drop(layers);

        // and current button
        let Some(button) = button else {
            warn!("no button defined for switch {switch_num}");
            pin.wait_for_high().await;
            continue;
        };

        debug!("switch {switch_num} button {button:?} pressed");
        serial_send(&DeviceMsg::SwitchPress(SwitchPress(switch_num as u16)));

        let ev = |kind| Event {
            source: state.half,
            source_button: switch_num,
            kind,
        };

        events.publish_immediate(ev(EventKind::Press {
            button: button.clone(),
        }));

        Timer::after(DEBOUNCE_THRESHOLD).await;
        pin.wait_for_high().await;
        let released_after = pressed_at.elapsed();

        debug!("switch {switch_num} button {button:?} released");
        serial_send(&DeviceMsg::SwitchRelease(SwitchRelease(switch_num as u16)));

        events.publish_immediate(ev(EventKind::Release {
            button: button.clone(),
            after: released_after.into(),
        }));

        Timer::after(DEBOUNCE_THRESHOLD).await;
    }
}

#[embassy_executor::task]
async fn layer_switch_task(mut events: KbEvents, state: &'static State) {
    ACTIVE_LAYER
        .sender()
        .send(state.current_layer.load(Ordering::Relaxed));

    let col_count = state.layer_cols as u16;
    let row_count = state.layer_rows as u16;
    let Some(last_row) = row_count.checked_sub(1) else {
        error!("no layers specified");
        return;
    };

    let Some(last_col) = col_count.checked_sub(1) else {
        error!("no layers specified");
        return;
    };

    loop {
        use LayerDir::*;
        use LayerShift::*;

        let event = events.recv().await;
        let (x, y) = state.current_layer.load(Ordering::Relaxed);
        let (nx, ny) = match event.kind {
            EventKind::Press { button } => match button {
                Button::Layer(_, Up, n) => (x, y.checked_sub(n).unwrap_or(last_row)),
                Button::Layer(_, Down, n) => (x, y.wrapping_add(n) % row_count),
                Button::Layer(_, Left, n) => (x.checked_sub(n).unwrap_or(last_col), y),
                Button::Layer(_, Right, n) => (x.wrapping_add(n) % col_count, y),
                _ => continue,
            },
            EventKind::Release { button, .. } => match button {
                Button::Layer(Peek, Up, n) => (x, y.wrapping_add(n) % row_count),
                Button::Layer(Peek, Down, n) => (x, y.checked_sub(n).unwrap_or(last_row)),
                Button::Layer(Peek, Left, n) => (x.wrapping_add(n) % col_count, y),
                Button::Layer(Peek, Right, n) => (x.checked_sub(n).unwrap_or(last_col), y),
                _ => continue,
            },
        };

        state.current_layer.store(nx, ny, Ordering::Relaxed);
        ACTIVE_LAYER.sender().send((nx, ny));
        serial_send(&DeviceMsg::ChangeLayer(ChangeLayer { x: nx, y: ny }));
        debug!("switched to layer ({nx}, {ny})");
    }
}

/// Random functions for testing
#[allow(dead_code)]
pub mod test {
    use crate::{button::Button, keys::Key};

    pub fn letter_to_key(c: char) -> Button {
        if !c.is_ascii() {
            return Button::None;
        }

        let c = c.to_ascii_uppercase();

        let key = match c {
            'A' => Key::A,
            'B' => Key::B,
            'C' => Key::C,
            'D' => Key::D,
            'E' => Key::E,
            'F' => Key::F,
            'G' => Key::G,
            'H' => Key::H,
            'I' => Key::I,
            'J' => Key::J,
            'K' => Key::K,
            'L' => Key::L,
            'M' => Key::M,
            'N' => Key::N,
            'O' => Key::O,
            'P' => Key::P,
            'Q' => Key::Q,
            'R' => Key::R,
            'S' => Key::S,
            'T' => Key::T,
            'U' => Key::U,
            'V' => Key::V,
            'W' => Key::W,
            'X' => Key::X,
            'Y' => Key::Y,
            'Z' => Key::Z,
            ' ' => Key::Space,
            '\n' => Key::Return,
            _ => {
                log::info!("char {c:?} -> None");
                return Button::None;
            }
        };

        log::info!("char {c:?} -> {key:?}");

        Button::Key(key)
    }
}
