//! Pico RC masaüstü uygulaması: saf model ve KompozR arayüzü.

#![allow(non_snake_case)]

pub mod conn;
pub mod i18n;
pub mod model;
pub mod ui;

// `Res`: `resources/` klasöründeki arayüz metinleri (kompoz resources).
kompoz::resources::kompoz_resources!(dir = "resources");
