//! SQLite-backed Durable Object (`OutletCoordinator`) implementing WebSocket Hibernation
//! for real-time outlet-scoped event broadcasts.
//!
//! Architecture rule: This Durable Object NEVER acts as a competing source of financial or
//! inventory truth. Authoritative state lives in Cloudflare D1; this DO coordinates active
//! WebSocket connections and fans out committed `SyncEventEnvelope` deltas.

use newsystem_pos_shared_types::{now_utc_rfc3339, RealtimeServerMessage, SyncEventEnvelope};
use worker::*;

#[durable_object(websocket)]
pub struct OutletCoordinator {
    state: State,
    #[allow(dead_code)]
    env: Env,
}

impl DurableObject for OutletCoordinator {
    fn new(state: State, env: Env) -> Self {
        // Auto-reply to "ping" with "pong" at the edge WITHOUT waking a hibernating DO isolate.
        if let Ok(pair) = WebSocketRequestResponsePair::new("ping", "pong") {
            state.set_websocket_auto_response(&pair);
        }
        Self { state, env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let url = req.url()?;
        let path = url.path();

        match (req.method(), path) {
            (Method::Get, "/connect") => {
                let mut merchant_id = String::new();
                let mut outlet_id = String::new();
                let mut device_id = String::new();
                for (k, v) in url.query_pairs() {
                    match k.as_ref() {
                        "merchant_id" => merchant_id = v.into_owned(),
                        "outlet_id" => outlet_id = v.into_owned(),
                        "device_id" => device_id = v.into_owned(),
                        _ => {}
                    }
                }
                if merchant_id.is_empty() || outlet_id.is_empty() || device_id.is_empty() {
                    return Response::error("Missing outlet identity parameters", 400);
                }

                let pair = WebSocketPair::new()?;
                let client = pair.client;
                let server = pair.server;

                // Accept via WebSocket Hibernation API with device tag.
                self.state
                    .accept_websocket_with_tags(&server, &[&device_id, &outlet_id]);

                let connected_peers = self.state.get_websockets().len();
                let welcome = RealtimeServerMessage::Connected {
                    merchant_id,
                    outlet_id,
                    device_id,
                    connected_peers,
                    server_time: now_utc_rfc3339(),
                };
                if let Ok(json) = serde_json::to_string(&welcome) {
                    let _ = server.send_with_str(&json);
                }

                Response::from_websocket(client)
            }
            (Method::Post, "/broadcast") => {
                let event: SyncEventEnvelope = req.json().await?;
                let frame = RealtimeServerMessage::Event { event };
                let payload = serde_json::to_string(&frame)
                    .map_err(|e| Error::RustError(format!("serialize event: {e}")))?;

                let sockets = self.state.get_websockets();
                let mut delivered = 0usize;
                for ws in sockets {
                    if ws.send_with_str(&payload).is_ok() {
                        delivered += 1;
                    }
                }

                Response::from_json(&serde_json::json!({
                    "delivered": delivered
                }))
            }
            (Method::Get, "/stats") => {
                let connected_peers = self.state.get_websockets().len();
                Response::from_json(&serde_json::json!({
                    "connected_peers": connected_peers
                }))
            }
            _ => Response::error("Not found in OutletCoordinator", 404),
        }
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        message: WebSocketIncomingMessage,
    ) -> Result<()> {
        if let WebSocketIncomingMessage::String(text) = message {
            if text == "ping" {
                let _ = ws.send_with_str("pong");
            }
        }
        Ok(())
    }

    async fn websocket_close(
        &self,
        _ws: WebSocket,
        _code: usize,
        _reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        Ok(())
    }

    async fn websocket_error(&self, _ws: WebSocket, _error: Error) -> Result<()> {
        Ok(())
    }
}
