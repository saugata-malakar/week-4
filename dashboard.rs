// src/dashboard.rs
//
// ======== Question 3 START ========
//
// QUESTION:  Write a dashboard to display the temperature data.
//
// ANSWER:
//   Three HTTP endpoints serve the dashboard:
//
//   GET /                 — renders templates/dashboard.html (the page shell)
//   GET /api/temperature  — returns the ring-buffer as JSON (polled by JS)
//   GET /api/lcd          — returns the current LCD state as JSON
//   POST /api/request     — triggers an active sensor poll via the MQTT
//                           outpoint in temperature.rs
//   POST /api/lcd/send    — lets the operator type custom text to the LCD
//
//   The HTML template (templates/dashboard.html) contains a small amount of
//   vanilla JavaScript that calls /api/temperature every 2 seconds and
//   updates the chart without a full page reload.
// ======== Question 3 END ========

use crate::state::{get_lcd, snapshot};
use crate::temperature::request_reading;
use crate::lcd::publish_to_lcd;
use hotaru::http::*;
use hotaru::prelude::*;

// ---------------------------------------------------------------------------
// GET / — serve the dashboard page
// ---------------------------------------------------------------------------
endpoint! {
    HTTP_APP.url("/"),
    pub index <HTTP> {
        // akari_render! fills -[ var ]- placeholders in the HTML template.
        // We inject a JS-readable API base URL so the page works regardless
        // of which port the server is on.
        akari_render!("dashboard.html",
            title = "HCR Temperature Dashboard"
        )
    }
}

// ---------------------------------------------------------------------------
// GET /api/temperature — JSON snapshot of all stored readings
//
// Response shape:
//   { "readings": [ { "sensor_id": "s1", "value": 36.5, "timestamp_ms": ... }, ... ] }
// ---------------------------------------------------------------------------
endpoint! {
    HTTP_APP.url("/api/temperature"),
    pub api_temperature <HTTP> {
        let readings = snapshot();
        // Build JSON response.  serde_json serialises the Vec<TemperatureReading>
        // automatically because TemperatureReading derives Serialize.
        let body = serde_json::to_string(&serde_json::json!({
            "readings": readings
        }))
        .unwrap_or_else(|_| r#"{"readings":[]}"#.to_string());

        // Return as application/json.
        // text_response sets Content-Type: text/plain, so we build a raw
        // HTTP response with the correct content-type header.
        let mut resp = text_response(body);
        resp.headers_mut().insert(
            "Content-Type",
            "application/json".parse().unwrap(),
        );
        resp
    }
}

// ---------------------------------------------------------------------------
// GET /api/lcd — current LCD state (what was last sent to the display)
// ---------------------------------------------------------------------------
endpoint! {
    HTTP_APP.url("/api/lcd"),
    pub api_lcd <HTTP> {
        let state = get_lcd();
        let body = serde_json::to_string(&serde_json::json!({
            "line1": state.line1,
            "line2": state.line2
        }))
        .unwrap_or_else(|_| r#"{"line1":"","line2":""}"#.to_string());

        let mut resp = text_response(body);
        resp.headers_mut().insert(
            "Content-Type",
            "application/json".parse().unwrap(),
        );
        resp
    }
}

// ---------------------------------------------------------------------------
// POST /api/request  — actively request a fresh reading from the simulator
//
// Body (JSON): { "sensor_id": "s1" }   or   { "sensor_id": "all" }
// ---------------------------------------------------------------------------
endpoint! {
    HTTP_APP.url("/api/request"),
    pub api_request <HTTP> {
        // Parse the body — default to "all" sensors if missing/malformed.
        let body_bytes = req.body_bytes();
        let sensor_id = if let Ok(v) =
            serde_json::from_slice::<serde_json::Value>(&body_bytes)
        {
            v["sensor_id"]
                .as_str()
                .unwrap_or("all")
                .to_string()
        } else {
            "all".to_string()
        };

        // Fire the MQTT request (non-blocking — we don't wait for the reply).
        tokio::spawn(async move {
            request_reading(&sensor_id).await;
        });

        text_response(r#"{"status":"requested"}"#)
    }
}

// ---------------------------------------------------------------------------
// POST /api/lcd/send — operator sends custom text to the LCD from the dashboard
//
// Body (JSON): { "line1": "Hello", "line2": "World" }
// ---------------------------------------------------------------------------
endpoint! {
    HTTP_APP.url("/api/lcd/send"),
    pub api_lcd_send <HTTP> {
        let body_bytes = req.body_bytes();
        let (line1, line2) =
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&body_bytes) {
                (
                    v["line1"].as_str().unwrap_or("").to_string(),
                    v["line2"].as_str().unwrap_or("").to_string(),
                )
            } else {
                ("".to_string(), "".to_string())
            };

        tokio::spawn(async move {
            publish_to_lcd(&line1, &line2).await;
        });

        text_response(r#"{"status":"sent"}"#)
    }
}
