// src/state.rs
//
// Shared, thread-safe state that is written by the MQTT subscriber
// (temperature sensor endpoint) and read by the HTTP dashboard endpoint.
//
// We use once_cell::sync::Lazy (re-exported as Lazy in hotaru::prelude)
// to create a global Arc<Mutex<Vec<TemperatureReading>>> that lives
// for the lifetime of the program.

use hotaru::prelude::*;                 // Lazy is re-exported here
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// A single temperature sample arriving from the simulator sensor.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TemperatureReading {
    /// Which sensor published this (comes from the MQTT topic wildcard).
    pub sensor_id: String,
    /// Temperature in degrees Celsius.
    pub value: f64,
    /// Unix-epoch milliseconds, supplied by the simulator in the payload.
    pub timestamp_ms: u64,
}

/// Global ring-buffer: we keep only the most recent MAX_READINGS readings
/// so the dashboard does not grow unbounded during a long session.
const MAX_READINGS: usize = 200;

pub static TEMPERATURE_STORE: Lazy<Arc<Mutex<Vec<TemperatureReading>>>> =
    Lazy::new(|| Arc::new(Mutex::new(Vec::with_capacity(MAX_READINGS))));

/// Append one reading; evict the oldest entry if we are over the cap.
pub fn push_reading(r: TemperatureReading) {
    let mut store = TEMPERATURE_STORE.lock().unwrap();
    if store.len() >= MAX_READINGS {
        store.remove(0);
    }
    store.push(r);
}

/// Return a snapshot (clone) of all stored readings for the dashboard.
pub fn snapshot() -> Vec<TemperatureReading> {
    TEMPERATURE_STORE.lock().unwrap().clone()
}

/// LCD display state: the latest message sent to the broker for the LCD.
#[derive(Clone, Debug, Default)]
pub struct LcdState {
    pub line1: String,
    pub line2: String,
}

pub static LCD_STATE: Lazy<Arc<Mutex<LcdState>>> =
    Lazy::new(|| Arc::new(Mutex::new(LcdState::default())));

pub fn update_lcd(line1: impl Into<String>, line2: impl Into<String>) {
    let mut state = LCD_STATE.lock().unwrap();
    state.line1 = line1.into();
    state.line2 = line2.into();
}

pub fn get_lcd() -> LcdState {
    LCD_STATE.lock().unwrap().clone()
}
