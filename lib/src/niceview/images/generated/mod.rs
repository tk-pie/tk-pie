#[allow(missing_docs)]
mod battery_full;
#[allow(missing_docs)]
mod battery_half;
#[allow(missing_docs)]
mod battery_quarter;
#[allow(missing_docs)]
mod battery_three_quarter;
#[allow(missing_docs)]
mod bluetooth_connected;
#[allow(missing_docs)]
mod bluetooth_disconnected;
#[allow(missing_docs)]
mod pie;
#[allow(missing_docs)]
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
