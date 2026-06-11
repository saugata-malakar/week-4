// src/main.rs
//
// Entry point for the HCR Week 4 project.
//
// This file wires together:
//   1. An MQTT broker server (port 1883) — all sensor and LCD traffic
//   2. An HTTP server       (port 3003) — the dashboard (Question 3)
//
// All three questions are answered in separate modules:
//   src/lcd.rs         — Question 1 (LCD in/out data flow)
//   src/temperature.rs — Question 2 (temperature endpoint / outpoint)
//   src/dashboard.rs   — Question 3 (HTTP dashboard endpoints)
//   src/state.rs       — shared ring-buffer + LCD state (used by Q1-Q3)

use hotaru::prelude::*;
use hotaru::http::*;
use hotaru_mqtt::{Broker, BROKER_STATICS_KEY, MQTT};
use std::net::TcpStream;

mod lcd;
mod temperature;
mod dashboard;
pub mod state;            // pub so modules can import state::*

// ---------------------------------------------------------------------------
// MQTT broker server — listens on port 1883 (standard MQTT port).
//
// Every endpoint! block that says <MQTT> and references MQTT_APP attaches
// its subscription to this broker automatically when the program starts.
// ---------------------------------------------------------------------------
LServer!(
    MQTT_APP = Server::new()
        .binding("127.0.0.1:1883")
        .single_protocol(ProtocolBuilder::new(MQTT::server()))
        .build()
);

// ---------------------------------------------------------------------------
// HTTP server — listens on port 3003 (standard Hotaru dev port).
//
// Every endpoint! block that says <HTTP> and references HTTP_APP attaches
// its route here.
// ---------------------------------------------------------------------------
LServer!(
    HTTP_APP = Server::new()
        .binding("127.0.0.1:3003")
        .single_protocol(ProtocolBuilder::new(HTTP::server(HttpSafety::default())))
        .build()
);

// ---------------------------------------------------------------------------
// main — start the tokio runtime, register the MQTT broker, run both servers.
// ---------------------------------------------------------------------------
#[tokio::main]
async fn main() {
    println!("=== HCR Week 4: Temperature Dashboard ===");
    println!("  MQTT broker : mqtt://127.0.0.1:1883");
    println!("  Dashboard   : http://127.0.0.1:3003");
    println!("  Topics      : sensors/<id>/temperature  (subscribe)");
    println!("                sensors/request           (publish)");
    println!("                lcd/display               (publish)");
    println!("                lcd/ack                   (subscribe)");

    // Register the Broker struct in runtime statics.
    // Without this the server accepts MQTT connections but has no
    // subscription table, so PUBLISH fanout never happens.
    //
    // We store it so any HTTP endpoint can access it via:
    //   req.statics::<Broker<TcpStream>>(BROKER_STATICS_KEY)
    let broker = Broker::<TcpStream>::new();
    let _runtime = AppBuilder::new()
        .set_static(BROKER_STATICS_KEY, broker.clone())
        .build();

    // Run both servers concurrently.  tokio::join! drives both futures;
    // the program exits only when BOTH servers stop (i.e. never under
    // normal operation — Ctrl-C kills the process).
    tokio::join!(
        MQTT_APP.clone().run(),
        HTTP_APP.clone().run(),
    );
}
