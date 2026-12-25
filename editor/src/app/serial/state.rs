use std::{
    collections::VecDeque,
    mem,
    path::PathBuf,
    time::{Duration, Instant},
};

use egui::Context;
use tk_pie::{
    layer::Layers,
    niceview::screen::Screen,
    serial_proto::owned::{ChangeLayer, DeviceMsg, HostMsg, LogRecord},
};
use tokio::sync::{
    mpsc::{self, Receiver, Sender},
    oneshot::{self, error::TryRecvError},
};

use super::{PortEvent, connect_to_serial};

/// How long a connected keyboard may take to answer before it is shown as unresponsive.
pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Unresponsive,
}

#[derive(Default)]
pub enum UploadState {
    #[default]
    Idle,
    /// Waiting for the keyboard to answer with the layers it applied, since when.
    Pending(Layers, Instant),
    Applied,
}

/// The keyboard's answer to a screen request.
pub enum ScreenReply {
    /// The screen the keyboard is showing.
    Loaded(Screen),
    /// The keyboard has the screen that was uploaded.
    Applied,
    TimedOut,
}

pub struct SerialState {
    pub scan_task: Option<oneshot::Receiver<Result<Option<PathBuf>, String>>>,
    pub dev: Result<Option<PathBuf>, String>,
    pub reader: Option<Receiver<PortEvent>>,
    pub writer: Option<Sender<HostMsg>>,
    pub connection: ConnectionState,
    pub connecting_since: Option<Instant>,
    pub upload: UploadState,
    /// The layers last reported by the keyboard.
    pub device_layers: Option<Layers>,
    /// When the last screen request was sent, while it is waiting for an answer.
    pub screen_pending: Option<Instant>,
    /// The answer to the last screen request, until the UI takes it.
    pub screen_reply: Option<ScreenReply>,
    /// Why the last connection or upload failed.
    pub error: Option<String>,
    pub logs: VecDeque<LogRecord>,
    pub active_layer: Option<(u16, u16)>,
}

impl Default for SerialState {
    fn default() -> Self {
        Self {
            scan_task: Default::default(),
            dev: Ok(None),
            reader: Default::default(),
            writer: Default::default(),
            connection: Default::default(),
            connecting_since: None,
            upload: Default::default(),
            device_layers: None,
            screen_pending: None,
            screen_reply: None,
            error: None,
            logs: Default::default(),
            active_layer: None,
        }
    }
}

impl SerialState {
    pub fn connect(&mut self, dev: PathBuf, ctx: Context) {
        let (reader, writer) = connect_to_serial(dev, ctx);
        self.reader = Some(reader);
        self.writer = Some(writer);
        self.connection = ConnectionState::Connecting;
        self.connecting_since = Some(Instant::now());
        self.upload = UploadState::Idle;
        self.device_layers = None;
        self.error = None;
    }

    /// Ask the keyboard for its current screen.
    pub fn request_screen(&mut self) {
        self.send_screen_request(HostMsg::GetScreen);
    }

    /// Send `screen` to the keyboard.
    pub fn upload_screen(&mut self, screen: Screen) {
        self.send_screen_request(HostMsg::SetScreen(screen));
    }

    fn send_screen_request(&mut self, request: HostMsg) {
        let Some(writer) = &self.writer else {
            return;
        };

        if writer.try_send(request).is_ok() {
            self.screen_pending = Some(Instant::now());
        } else {
            log::warn!("could not queue screen request");
        }
    }

    /// Send `layers` to the keyboard. Only possible while connected.
    pub fn upload(&mut self, layers: Layers) {
        let Some(writer) = &self.writer else {
            return;
        };

        if writer.try_send(HostMsg::SetLayers(layers.clone())).is_ok() {
            self.error = None;
            self.upload = UploadState::Pending(layers, Instant::now());
        } else {
            log::warn!("could not queue layer upload");
        }
    }

    // TODO: Name?
    pub fn check_serial(&mut self) {
        let Self {
            scan_task: scan_serial_task,
            dev: serial_devs,
            reader: serial_reader,
            writer: serial_writer,
            connection,
            connecting_since,
            upload,
            device_layers,
            screen_pending,
            screen_reply,
            error,
            logs: serial_logs,
            active_layer,
        } = self;

        while let Some(rx) = scan_serial_task {
            match rx.try_recv() {
                Ok(r) => {
                    *serial_devs = r;
                    *scan_serial_task = None;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Closed) => {
                    *scan_serial_task = None;
                    break;
                }
            }
        }

        while let Some(rx) = serial_reader {
            match rx.try_recv() {
                Ok(PortEvent::Opened) => {}
                Ok(PortEvent::Failed(message)) => {
                    *error = Some(message);
                }
                Ok(PortEvent::Message(DeviceMsg::Layers(layers))) => {
                    *connection = ConnectionState::Connected;
                    *upload = match mem::take(upload) {
                        UploadState::Pending(sent, _) => {
                            if sent == layers {
                                UploadState::Applied
                            } else {
                                UploadState::Idle
                            }
                        }
                        other => other,
                    };
                    *device_layers = Some(layers);
                }
                Ok(PortEvent::Message(DeviceMsg::Log(record))) => {
                    serial_logs.push_back(record);
                    if serial_logs.len() > 10 {
                        serial_logs.pop_front();
                    }
                }
                Ok(PortEvent::Message(DeviceMsg::ChangeLayer(ChangeLayer { x, y }))) => {
                    *active_layer = Some((x, y));
                }
                Ok(PortEvent::Message(DeviceMsg::Screen(screen))) => {
                    *screen_pending = None;
                    *screen_reply = Some(ScreenReply::Loaded(screen));
                }
                Ok(PortEvent::Message(DeviceMsg::ScreenApplied)) => {
                    *screen_pending = None;
                    *screen_reply = Some(ScreenReply::Applied);
                }
                Ok(PortEvent::Message(_)) => {}
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    *serial_reader = None;
                    *serial_writer = None;
                    *connection = ConnectionState::Disconnected;
                    *connecting_since = None;
                    *device_layers = None;
                    *upload = UploadState::Idle;
                    *screen_pending = None;
                    break;
                }
            }
        }

        if *connection == ConnectionState::Connecting
            && connecting_since.is_some_and(|since| since.elapsed() > RESPONSE_TIMEOUT)
        {
            *connection = ConnectionState::Unresponsive;
        }

        if let UploadState::Pending(_, since) = upload
            && since.elapsed() > RESPONSE_TIMEOUT
        {
            *upload = UploadState::Idle;
            *error = Some("The keyboard did not confirm the upload".into());
        }

        if let Some(since) = *screen_pending
            && since.elapsed() > RESPONSE_TIMEOUT
        {
            *screen_pending = None;
            *screen_reply = Some(ScreenReply::TimedOut);
        }
    }
}
