//! Bağlantı yöneticisi: seri bağlantıyı kendi `std::thread`'inde tutar, durumu KompozR
//! akışlarıyla yayınlar ve arayüzden gelen komutları yürütür. UI iş parçacığı hiç beklemez.

mod device;
mod manager;

pub use device::{DeviceSource, SerialDevices};
pub use manager::{
    Command, ConnState, Connected, Event, FlashFail, Manager, ManagerHandle, Page,
    PROFILE_LOST,
};
