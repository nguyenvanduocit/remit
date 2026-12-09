//! Imports Claude setup tokens through the owner gate without sending them through an agent or chat.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequest, Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Router, routing::post};
use orch::Orchestrator;
use reach::credentials::ClaudeSubscription;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone)]
struct Importer {
    owner: Arc<auth::OwnerGate>,
    orchestrator: Arc<Orchestrator>,
}

#[derive(Deserialize)]
struct Export {
    seats: Vec<Seat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seat {
    seat_id: String,
    auth_kind: String,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    needs_login: bool,
    claude_ai_oauth: Option<OAuth>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OAuth {
    access_token: Option<String>,
    expires_at: Option<u64>,
}

#[derive(Serialize)]
struct Report {
    imported: usize,
    existing: usize,
    skipped: usize,
}

pub fn router(orchestrator: Arc<Orchestrator>, owner: Arc<auth::OwnerGate>) -> Router {
    Router::new()
        .route("/auth/claude-seats/import", post(import))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(Importer { owner, orchestrator })
}

async fn import(State(door): State<Importer>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Response {
    // Accept only a local administrative client, with a local destination even behind the usual HTTP proxy.
    let host = req.headers().get(header::HOST).and_then(|value| value.to_str().ok());
    let local_host = host
        .and_then(|value| value.parse::<axum::http::uri::Authority>().ok())
        .is_some_and(|authority| matches!(authority.host(), "localhost" | "127.0.0.1" | "[::1]"));
    if !peer.ip().is_loopback() || !local_host || req.headers().contains_key(header::ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(who) = crate::agentmcp::bearer(&req).and_then(|token| door.owner.key().verify(token).ok()) else {
        return crate::agentmcp::refusal();
    };
    let body = match Bytes::from_request(req, &()).await {
        Ok(body) => body,
        Err(error) => return (error.status(), "invalid Claude seats export").into_response(),
    };
    // A deserialization error can contain the submitted value.
    let Ok(export) = serde_json::from_slice::<Export>(&body) else {
        return (StatusCode::BAD_REQUEST, "invalid Claude seats export").into_response();
    };
    let now_ms = time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    let Ok((entries, skipped)) = export.subscriptions(now_ms) else {
        return (StatusCode::UNPROCESSABLE_ENTITY, "invalid or duplicate Claude seat").into_response();
    };
    let eligible = entries.len();
    let by = model::by_owner(who, "claude-seats-import");
    match door.orchestrator.reach.import_claude_subscriptions(entries, &by).await {
        Ok(imported) => crate::serve::json(
            StatusCode::OK,
            &Report {
                imported,
                existing: eligible.saturating_sub(imported),
                skipped,
            },
        ),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "Claude seats could not be stored").into_response(),
    }
}

impl Export {
    fn subscriptions(self, now_ms: i128) -> Result<(Vec<ClaudeSubscription>, usize), ()> {
        let mut entries = Vec::new();
        let mut connections = BTreeSet::new();
        let mut skipped = 0_usize;
        for seat in self.seats {
            let active = seat.auth_kind == "setup-token" && !seat.disabled && !seat.needs_login;
            let oauth = seat
                .claude_ai_oauth
                .filter(|oauth| active && oauth.expires_at.is_some_and(|expires| i128::from(expires) > now_ms));
            let Some(oauth) = oauth else {
                skipped = skipped.saturating_add(1);
                continue;
            };
            let token = oauth.access_token.as_deref().ok_or(())?.trim();
            if seat.seat_id.trim().is_empty() || !ClaudeSubscription::valid_token(token) {
                return Err(());
            }
            let digest = Sha256::digest(seat.seat_id.as_bytes());
            let connection = format!("seat-{}", hex::encode(digest.get(..12).ok_or(())?));
            if !connections.insert(connection.clone()) {
                return Err(());
            }
            entries.push(ClaudeSubscription {
                connection,
                token: token.to_owned(),
            });
        }
        Ok((entries, skipped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn imports_only_live_setup_tokens_and_refuses_duplicate_seats() -> Result<(), &'static str> {
        let active = json!({
            "seatId": "synthetic-seat", "authKind": "setup-token",
            "claudeAiOauth": { "accessToken": "sk-ant-oat01-example", "expiresAt": 200 }
        });
        let refresh = json!({
            "seatId": "refresh-seat", "authKind": "refresh-token",
            "claudeAiOauth": { "refreshToken": "synthetic-example" }
        });
        let expired = json!({
            "seatId": "expired-seat", "authKind": "setup-token",
            "claudeAiOauth": { "accessToken": "sk-ant-oat01-example", "expiresAt": 100 }
        });
        let export: Export =
            serde_json::from_value(json!({"seats": [active, refresh, expired]})).map_err(|_| "read export")?;
        let (entries, skipped) = export.subscriptions(100).map_err(|_| "select setup tokens")?;
        assert_eq!(entries.len(), 1);
        assert_eq!(skipped, 2);
        assert_eq!(
            entries.first().map(|entry| entry.token.as_str()),
            Some("sk-ant-oat01-example")
        );
        let duplicated: Export =
            serde_json::from_value(json!({"seats": [active, active]})).map_err(|_| "read duplicated export")?;
        assert!(duplicated.subscriptions(100).is_err());
        Ok(())
    }
}
