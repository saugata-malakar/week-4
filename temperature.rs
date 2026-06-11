// src/temperature.rs
//
// ======== Question 2 START ========
//
// QUESTION:  Implement the endpoint/outpoint for reading the temperature
//            data from the sensor (simulator).
//
// ANSWER:
//   The simulator publishes temperature readings on the MQTT topic
//   "sensors/<sensor_id>/temperature"  (one topic per physical sensor).
//
//   We need:
//     ENDPOINT  — subscribe to that wildcard topic so our server is
//                 notified every time the simulator emits a new sample.
//     OUTPOINT  — let our server actively request a fresh reading by
//                 publishing to "sensors/request".  The simulator's
//                 sensor driver listens there and responds with a new
//                 PUBLISH on the temperature topic.
//
// DATA FLOW
//   Simulator  →  sensors/<id>/temperature  →  our endpoint  →  store + LCD
//   Our server →  sensors/request           →  Simulator     →  (triggers above)
// ======== Question 2 END ========

use crate::lcd::publish_to_lcd;
use crate::state::{push_reading, TemperatureReading};
use bytes::Bytes;
use hotaru::prelude::*;
use hotaru_mqtt::{MqttRequest, PublishRequest, QoS, MQTT};
use serde_json::json;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// ENDPOINT — receive temperature data published by the simulator.
//
// The MQTT topic wildcard  sensors/<sensor_id>/temperature  maps to
// Hotaru's route grammar exactly as shown in Lecture 4:
//   single-segment wildcard  <sensor_id>  compiles to MQTT wire filter  +
// So the broker sends us every "sensors/+/temperature" message.
// ---------------------------------------------------------------------------
endpoint! {
    MQTT_APP.url("sensors/<sensor_id>/temperature"),
    pub on_temperature <MQTT> {
        // --- 1. Extract route parameter (sensor id from the topic) -----------
        let sensor_id = req
            .param("sensor_id")
            .unwrap_or("unknown")
            .to_string();

        // --- 2. Extract the raw PUBLISH payload ------------------------------
        let payload_bytes = req
            .incoming
            .as_ref()
            .unwrap()
            .payload();

        // --- 3. Decode JSON  { "value": 36.5, "timestamp_ms": 1717000000000 }
        //        Fall back to 0.0 / 0 if the simulator sends something
        //        unexpected so we never crash the broker loop.
        let (value, timestamp_ms) = if let Ok(v) =
            serde_json::from_slice::<serde_json::Value>(payload_bytes)
        {
            let t = v["value"].as_f64().unwrap_or(0.0);
            let ts = v["timestamp_ms"].as_u64().unwrap_or(0);
            (t, ts)
        } else {
            // Plain numeric string fallback: "36.5"
            let s = String::from_utf8_lossy(payload_bytes);
            (s.trim().parse::<f64>().unwrap_or(0.0), 0u64)
        };

        // --- 4. Persist reading into the shared ring-buffer ------------------
        push_reading(TemperatureReading {
            sensor_id: sensor_id.clone(),
            value,
            timestamp_ms,
        });

        println!("[TEMP] sensor={} value={:.2}°C ts={}", sensor_id, value, timestamp_ms);

        // --- 5. Reflect the latest value on the LCD --------------------------
        //   Line 1: "Temp: 36.50 C"
        //   Line 2: sensor id (truncated to 16 chars for a typical 16x2 LCD)
        let line1 = format!("Temp: {:.2} C", value);
        let line2 = format!("Sensor: {}", &sensor_id[..sensor_id.len().min(8)]);
        // Spawn so we don't block the broker loop while publishing to lcd/display.
        tokio::spawn(async move {
            publish_to_lcd(&line1, &line2).await;
        });

        Ok(req)
    }
}

// ---------------------------------------------------------------------------
// OUTPOINT — actively request a fresh temperature reading from the simulator.
//
// We publish to "sensors/request".  The simulator listens on that topic and
// immediately replies with a PUBLISH on "sensors/<id>/temperature", which
// the endpoint above picks up.
// ---------------------------------------------------------------------------
outpoint! {
    MQTT_APP.url(""),
    request_temperature_reading <MQTT> {
        send;
        Ok(req)
    }
}

/// Call this function from an HTTP endpoint (e.g. the dashboard "Refresh"
/// button) or on a timer to poll the simulator for an up-to-date reading.
///
/// `sensor_id` — which sensor to ask; use "all" to request all sensors.
pub async fn request_reading(sensor_id: &str) {
    let payload = json!({ "sensor_id": sensor_id }).to_string();

    let _ = run!(MQTT_APP<MQTT>::request_temperature_reading,
        MqttRequest::Publish(PublishRequest {
            topic:   Arc::from("sensors/request"),
            payload: Bytes::from(payload),
            qos:     QoS::AtLeastOnce,
            retain:  false,
        })
    ).await;
}
