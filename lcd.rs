// src/lcd.rs
//
// ======== Question 1 START ========
//
// QUESTION:  For letting the LCD display something, we require
//            data flow (in / out) from the broker.
//
// ANSWER:
//   The LCD needs TWO data-flow directions:
//
//   OUT (publish)  — our server pushes a formatted message
//                    to the broker topic  "lcd/display".
//                    Anyone subscribed (the physical or virtual LCD)
//                    receives it and renders the text.
//
//   IN  (subscribe) — our server subscribes to "lcd/ack".
//                     The LCD sends back an acknowledgement once it
//                     has rendered the content (useful for detecting
//                     display failures or slow panels).
//
//   Together these two directions give us a full request / confirm
//   loop for the LCD sub-system, which is the data flow the question asks for.
//
// TOPIC MAP
//   lcd/display          OUT — server → broker → LCD hardware
//   lcd/ack              IN  — LCD hardware → broker → server
// ======== Question 1 END ========

use crate::state::{update_lcd, get_lcd};
use bytes::Bytes;
use hotaru::prelude::*;
use hotaru_mqtt::{Broker, MqttRequest, PublishRequest, QoS, BROKER_STATICS_KEY, MQTT};
use serde_json::json;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// OUT: publish a message to the LCD via the broker.
// This outpoint attaches to MQTT_APP on an empty-path base;
// we set the actual topic at call-time in the run! macro.
// ---------------------------------------------------------------------------
outpoint! {
    MQTT_APP.url(""),
    lcd_publish <MQTT> {
        // "send;" fires the PUBLISH packet on the wire.
        // After this line, `req` holds the broker acknowledgement.
        send;
        Ok(req)
    }
}

/// Helper — called by the HTTP "/api/lcd" endpoint (Question 3 dashboard)
/// and from inside the temperature subscriber when a new hot reading arrives.
///
/// Builds a JSON payload, wraps it in an MqttRequest::Publish, and fires
/// it through the broker at QoS 1 so we know the broker received it
/// ("at least once" delivery — good enough for a display command).
pub async fn publish_to_lcd(line1: &str, line2: &str) {
    // Keep a local copy in the shared LCD state so the dashboard can show it.
    update_lcd(line1, line2);

    let payload_json = json!({ "line1": line1, "line2": line2 }).to_string();

    let _ = run!(MQTT_APP<MQTT>::lcd_publish,
        MqttRequest::Publish(PublishRequest {
            topic:   Arc::from("lcd/display"),
            payload: Bytes::from(payload_json),
            qos:     QoS::AtLeastOnce,   // confirmed delivery to broker
            retain:  true,               // retain: new subscribers see the last message
        })
    ).await;
}

// ---------------------------------------------------------------------------
// IN: subscribe to "lcd/ack" so the LCD can confirm successful render.
// ---------------------------------------------------------------------------
endpoint! {
    MQTT_APP.url("lcd/ack"),
    pub on_lcd_ack <MQTT> {
        // Extract the raw acknowledgement payload from the incoming PUBLISH.
        let payload_bytes = req
            .incoming
            .as_ref()
            .unwrap()
            .payload();

        let ack_text = String::from_utf8_lossy(payload_bytes).to_string();

        // In a production system we would log this or update a health metric.
        // Here we simply print it so it shows up in cargo run output.
        println!("[LCD ACK] received: {}", ack_text);

        // The endpoint must return Ok(req) to signal the broker that this
        // PUBLISH was fully processed (needed for QoS 1 flow).
        Ok(req)
    }
}
