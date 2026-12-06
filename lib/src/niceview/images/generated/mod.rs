mod battery_full;
mod battery_half;
mod battery_quarter;
mod battery_three_quarter;
mod bluetooth_connected;
mod bluetooth_disconnected;
mod pie;
pub enum Icon {
    BatteryFull,
    BatteryHalf,
    BatteryQuarter,
    BatteryThreeQuarter,
    BluetoothConnected,
    BluetoothDisconnected,
    Pie,
}
impl Icon {
    #[allow(missing_docs)]
    pub fn get_image<'a>(&self) -> xbm_image::Iter<'a> {
        match &self {
            Icon::BatteryFull => battery_full::IMAGE_DATA.iter(),
            Icon::BatteryHalf => battery_half::IMAGE_DATA.iter(),
            Icon::BatteryQuarter => battery_quarter::IMAGE_DATA.iter(),
            Icon::BatteryThreeQuarter => battery_three_quarter::IMAGE_DATA.iter(),
            Icon::BluetoothConnected => bluetooth_connected::IMAGE_DATA.iter(),
            Icon::BluetoothDisconnected => bluetooth_disconnected::IMAGE_DATA.iter(),
            Icon::Pie => pie::IMAGE_DATA.iter(),
        }
    }
}
