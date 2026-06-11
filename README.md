# HCR Week 4 — Programming Languages Assignment

**Student:** Saugata Malakar  
**Project:** MA7 — Vision-Language-Action Model for Autonomous Robotic Hair Cutting  
**Deadline:** 29:59, 14 Jun 2026

---

## Project Structure

```
hcr_week4/
├── Cargo.toml                  ← dependencies (hotaru, hotaru_mqtt, tokio, serde)
├── build.rs                    ← standard Hotaru scaffold (do not edit)
├── src/
│   ├── main.rs                 ← server setup, MQTT broker, tokio entry point
│   ├── state.rs                ← shared ring-buffer + LCD state (used by all Qs)
│   ├── lcd.rs                  ← Question 1: LCD data flow (in + out)
│   ├── temperature.rs          ← Question 2: temperature endpoint + outpoint
│   └── dashboard.rs            ← Question 3: HTTP dashboard endpoints
└── templates/
    └── dashboard.html          ← Question 3: browser UI with JS polling + chart
```

---

## Running

```bash
cargo run
```

| Service    | Address                     |
|------------|-----------------------------|
| MQTT broker | `mqtt://127.0.0.1:1883`    |
| Dashboard  | `http://127.0.0.1:3003`     |

Open `http://127.0.0.1:3003` in a browser to see the live dashboard.

---

## Question 1 — LCD Data Flow (in / out) from the broker

**File:** `src/lcd.rs`

The LCD requires **two** data-flow directions:

| Direction | MQTT Topic      | Hotaru primitive | Purpose |
|-----------|-----------------|------------------|---------|
| **OUT**   | `lcd/display`   | `outpoint!` + `run!` | Server publishes formatted text → broker → LCD hardware renders it |
| **IN**    | `lcd/ack`       | `endpoint!` | LCD hardware publishes an acknowledgement → broker → our server logs it |

Key design decisions:
- QoS **1** on `lcd/display` — we want the broker to confirm receipt ("at least once"), but we don't need the full 4-way QoS 2 handshake for a display command.
- `retain: true` on `lcd/display` — new subscribers (e.g. after a display reboot) immediately receive the last message without waiting for the next update.

```rust
// OUT — defined in lcd.rs
pub async fn publish_to_lcd(line1: &str, line2: &str) { ... }

// IN — auto-subscribed by the endpoint! macro
endpoint! { MQTT_APP.url("lcd/ack"), pub on_lcd_ack <MQTT> { ... } }
```

---

## Question 2 — Temperature Sensor Endpoint / Outpoint

**File:** `src/temperature.rs`

### Endpoint (subscribe — receive data FROM the simulator)

```rust
endpoint! {
    MQTT_APP.url("sensors/<sensor_id>/temperature"),
    pub on_temperature <MQTT> { ... }
}
```

- Topic wildcard `<sensor_id>` compiles to MQTT wire filter `sensors/+/temperature`.
- Decodes JSON payload `{ "value": 36.5, "timestamp_ms": ... }`.
- Stores reading in the shared ring-buffer (`state::push_reading`).
- Spawns a task to publish the latest value to `lcd/display`.

### Outpoint (publish — request a fresh reading from the simulator)

```rust
outpoint! { MQTT_APP.url(""), request_temperature_reading <MQTT> { send; Ok(req) } }
pub async fn request_reading(sensor_id: &str) { ... }
```

- Publishes to `sensors/request` with payload `{ "sensor_id": "s1" }`.
- The simulator's sensor driver subscribes to that topic and immediately
  replies with a new PUBLISH on `sensors/<id>/temperature`, which the
  endpoint above picks up.

---

## Question 3 — Temperature Dashboard

**Files:** `src/dashboard.rs`, `templates/dashboard.html`

### HTTP Endpoints

| Method | Path              | Description |
|--------|-------------------|-------------|
| GET    | `/`               | Serves `dashboard.html` (Hotaru template render) |
| GET    | `/api/temperature`| Returns ring-buffer as JSON (polled by JS every 2 s) |
| GET    | `/api/lcd`        | Returns current LCD state as JSON |
| POST   | `/api/request`    | Triggers an active sensor poll via MQTT outpoint |
| POST   | `/api/lcd/send`   | Operator sends custom text to the LCD |

### Dashboard Features

- **Summary cards** — latest temperature, active sensor ID, total readings count.
- **LCD emulator** — green-on-dark monospace display showing what was last sent to `lcd/display`.
- **Sparkline chart** — last 60 readings drawn on a `<canvas>` (no external library).
- **Readings table** — last 50 readings, newest first, colour-coded (hot/warm/cool).
- **Controls** — "Request Reading" button, custom LCD text input.
- **Auto-polling** — JS `setInterval` calls `/api/temperature` and `/api/lcd` every 2 seconds.

---

## MQTT Topic Map

```
sensors/<id>/temperature   ← simulator publishes here (our endpoint subscribes)
sensors/request            ← our outpoint publishes here (simulator reads)
lcd/display                ← our server publishes here (LCD hardware subscribes)
lcd/ack                    ← LCD hardware publishes here (our endpoint subscribes)
```
