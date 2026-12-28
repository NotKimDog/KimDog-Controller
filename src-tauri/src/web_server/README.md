# KimDog Controller telemetry web server

KimDog Controller serves a browser dashboard on port `8765` while the desktop app is running. Open `http://localhost:8765/` on the same PC. The listener accepts connections on the PC's network interfaces so browser and mobile clients on the same local network can connect using the PC's LAN IP.

The dashboard supports Automatic, Miles and mph, and Kilometres and km/h display units. Automatic follows the app's current rule (imperial for American Truck Simulator, metric for other games). Values in the API remain in their source/canonical units; conversions are display-only. The live instruments offer 15, 30, and 60 second history windows and can be paused independently from live numeric readings.

## Endpoints

- `GET /` — responsive live dashboard.
- `GET /api/telemetry` — current JSON snapshot.
- `GET /api/telemetry/events` — Server-Sent Events stream, emitted when telemetry changes (up to the reader's frame cadence, typically 20–60 updates per second), with a lightweight keep-alive while idle.
- `GET /api/account/profile` — the profile for the account linked to this app, or `null` when signed out.
- `POST /api/account/sign-in/start`, `/api/account/sign-in/poll`, and `/api/account/sign-in/cancel` — browser device-link flow using the same KimDog Studios account session as the desktop app.
- `POST /api/account/sign-out` — signs out the account on this PC.

The snapshot shape is `{ "schema_version": 1, "timestamp_unix_ms": 0, "telemetry": { ... } }`. The `telemetry` value is the complete serialized `TelemetryStatus`, including common vehicle fields, driver inputs, game-specific `extra` channels, `native_channels`, metadata, feed state, and setup information. Consumers should ignore unknown fields and key native channels by their stable `id`.

Example browser client:

```js
const feed = new EventSource("http://PC-LAN-IP:8765/api/telemetry/events");
feed.onmessage = ({ data }) => {
  const snapshot = JSON.parse(data);
  renderTelemetry(snapshot.telemetry);
};
```

The service is available only while KimDog Controller is running. It accepts up to 64 simultaneous HTTP connections and serves each connection on a bounded worker thread. Telemetry is serialized once per changed frame and shared across subscribers; each subscriber has a one-frame latest-value queue, so a slow browser cannot build up an unbounded backlog or delay the telemetry producer. SSE frames are written in a single socket write, and the dashboard coalesces incoming frames to the screen refresh rate before parsing and rendering them. With no event-stream clients, the publisher sleeps and does not serialize telemetry. Idle streams receive a small five-second keep-alive.

The dashboard on the KimDog Studios website (`https://kimdog-logistics.com/controller/dashboard`) may read the two telemetry endpoints from the same PC: they answer that one origin with CORS headers, and no other endpoint does. The website's copy of the page is made by `npm run publish dashboard`.

The telemetry endpoints are read-only and currently have no client authentication, so use them only on a trusted local network. Account sign-in never sends the saved account token to the browser; the Rust service runs the same device-approval flow as the desktop account menu. Account-changing requests require a matching same-origin request from a local host and reject request bodies. Same-origin dashboard requests work directly; browser clients should be served by this endpoint rather than relying on cross-origin access. When a game or feed stops, the app keeps the last telemetry values and marks the connection as stale; the dashboard shows the last sample time. The dashboard puts driving, input, timing, fuel, and temperature readings ahead of suspension and raw motion channels, while keeping the full channel set expandable.
