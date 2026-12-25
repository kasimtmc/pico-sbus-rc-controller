//! Kartın bulunduğu ve açıldığı yer: gerçekte seri portlar, testte sahte cihaz.

use picolink::Link;
use std::sync::Arc;

/// Kart arama ve bağlantı açma. Yöneticinin iş parçacığında çağrılır.
pub trait DeviceSource: Send + 'static {
    /// İlk bulunan kartın portu.
    fn find(&mut self) -> Option<String>;
    /// Portu açar.
    fn open(&mut self, port: &str) -> picolink::Result<Arc<Link>>;
    /// Bulunan bütün kartlar; ilki kullanılır, kalanların sayısı şeritte söylenir.
    /// Varsayılan: yalnız [`DeviceSource::find`]'ın bulduğu.
    fn find_all(&mut self) -> Vec<String> {
        self.find().into_iter().collect()
    }
}

/// Gerçek seri portlar: `find_ports` + `Link::open`.
pub struct SerialDevices;

impl DeviceSource for SerialDevices {
    fn find(&mut self) -> Option<String> {
        picolink::find_ports().into_iter().next()
    }

    fn open(&mut self, port: &str) -> picolink::Result<Arc<Link>> {
        Link::open(port).map(Arc::new)
    }

    fn find_all(&mut self) -> Vec<String> {
        picolink::find_ports()
    }
}
