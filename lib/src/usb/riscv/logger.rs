use embassy_time::Instant;
use log::{Metadata, Record};
use static_cell::StaticCell;

use super::serial::serial_send;
use crate::{
    serial_proto::borrowed::{DeviceMsg, LogRecord},
    util::DisplayPack,
};

const FILTER_SPEC: &str = match option_env!("TK_PIE_LOG") {
    Some(spec) => spec,
    None => "info",
};

struct UsbLogger {
    filter: env_filter::Filter,
}

impl log::Log for UsbLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.filter.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let entry = LogRecord {
            timestamp: Instant::now().as_millis(),
            level: DisplayPack(record.level()),
            message: DisplayPack(record.args()),
        };

        serial_send(&DeviceMsg::Log(entry));
    }

    fn flush(&self) {}
}

pub fn init() {
    static LOGGER: StaticCell<UsbLogger> = StaticCell::new();

    let filter = env_filter::Builder::new()
        .try_parse(FILTER_SPEC)
        .expect("invalid TK_PIE_LOG")
        .build();
    let max_level = filter.filter();
    let logger: &'static UsbLogger = LOGGER.init(UsbLogger { filter });

    log::set_logger(logger).unwrap();
    log::set_max_level(max_level);
}
