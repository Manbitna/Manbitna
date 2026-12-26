use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::http::BoxFuture;
use crate::mail::HttpReply;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Delete,
}

pub trait Transport: Send + Sync {
    fn request<'a>(
        &'a self,
        method: Method,
        url: &'a str,
        authorization: &'a str,
        body: Option<String>,
    ) -> BoxFuture<'a, Result<HttpReply, Error>>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VoiceRole {
    Host,
    Listener,
    Speaker,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Transport,
    Response,
    UnsafePreset,
    Status(u16),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport => f.write_str("RealtimeKit connection failed"),
            Self::Response => f.write_str("RealtimeKit returned an unexpected response"),
            Self::UnsafePreset => {
                f.write_str("RealtimeKit preset is incompatible with voice lessons")
            }
            Self::Status(status) => write!(f, "RealtimeKit request failed with status {status}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Deserialize)]
pub struct Admission {
    #[serde(rename = "id")]
    pub participant_id: Uuid,
    pub token: String,
}

impl fmt::Debug for Admission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Admission")
            .field("participant_id", &self.participant_id)
            .finish_non_exhaustive()
    }
}

pub struct Presets {
    pub host: Uuid,
    pub listener: Uuid,
    pub speaker: Uuid,
}

#[derive(Clone)]
pub struct RealtimeKit {
    transport: Arc<dyn Transport>,
    base: Arc<str>,
    authorization: Arc<str>,
    presets: [Uuid; 3],
}

#[derive(Deserialize)]
struct Identity {
    id: Uuid,
}

#[derive(Deserialize)]
struct ActiveSession {
    id: Uuid,
    status: String,
    live_participants: u32,
}

#[derive(Deserialize)]
struct SessionParticipants {
    participants: Vec<SessionPeer>,
    paging: Option<SessionPaging>,
}

#[derive(Deserialize)]
struct SessionPaging {
    total_count: usize,
}

#[derive(Deserialize)]
struct SessionPeer {
    id: Uuid,
    custom_participant_id: Option<Uuid>,
    joined_at: Option<String>,
    left_at: Option<String>,
}

#[derive(Deserialize)]
struct Response<T> {
    success: bool,
    data: Option<T>,
}

impl RealtimeKit {
    pub fn new(
        transport: Arc<dyn Transport>,
        account: &str,
        app: Uuid,
        api_token: &str,
        presets: Presets,
    ) -> Option<Self> {
        if account.len() != 32
            || !account.bytes().all(|byte| byte.is_ascii_hexdigit())
            || api_token.is_empty()
            || !api_token.bytes().all(|byte| byte.is_ascii_graphic())
            || app.is_nil()
            || [presets.host, presets.listener, presets.speaker]
                .iter()
                .any(Uuid::is_nil)
            || presets.host == presets.listener
            || presets.speaker == presets.listener
        {
            return None;
        }
        let base =
            format!("https://api.cloudflare.com/client/v4/accounts/{account}/realtime/kit/{app}");
        Some(Self {
            transport,
            base: base.into(),
            authorization: format!("Bearer {api_token}").into(),
            presets: [presets.host, presets.listener, presets.speaker],
        })
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<HttpReply, Error> {
        let url = format!("{}{}", self.base, path);
        self.transport
            .request(
                method,
                &url,
                &self.authorization,
                body.map(|v| v.to_string()),
            )
            .await
    }

    fn envelope<T: DeserializeOwned>(reply: HttpReply) -> Result<Option<T>, Error> {
        if !(200..300).contains(&reply.status) {
            return Err(Error::Status(reply.status));
        }
        if reply.status == 204 && reply.body.is_empty() {
            return Ok(None);
        }
        let response: Response<T> =
            serde_json::from_str(&reply.body).map_err(|_| Error::Response)?;
        if !response.success {
            return Err(Error::Response);
        }
        Ok(response.data)
    }

    async fn data<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, Error> {
        Self::envelope(self.request(method, path, body).await?)?.ok_or(Error::Response)
    }

    pub async fn create_meeting(&self, lesson: Uuid) -> Result<Uuid, Error> {
        let meeting: Identity = self
            .data(
                Method::Post,
                "/meetings",
                Some(json!({
                    "title": lesson.to_string(),
                    "record_on_start": false,
                    "live_stream_on_start": false,
                    "persist_chat": false,
                    "enable_sip": false,
                    "transcribe_on_end": false,
                    "summarize_on_end": false,
                })),
            )
            .await?;
        Ok(meeting.id)
    }

    pub async fn admit(
        &self,
        meeting: Uuid,
        alias: Uuid,
        role: VoiceRole,
        expires_on: DateTime<Utc>,
    ) -> Result<Admission, Error> {
        let preset_id = self.presets[match role {
            VoiceRole::Host => 0,
            VoiceRole::Listener => 1,
            VoiceRole::Speaker => 2,
        }];
        let preset: Value = self
            .data(Method::Get, &format!("/presets/{preset_id}"), None)
            .await?;
        let name = safe_preset_name(&preset, role).ok_or(Error::UnsafePreset)?;
        let admission: Admission = self
            .data(
                Method::Post,
                &format!("/meetings/{meeting}/participants"),
                Some(json!({
                    "name": alias.to_string(),
                    "custom_participant_id": alias.to_string(),
                    "preset_name": name,
                    "token": { "expires_on": expires_on.to_rfc3339() },
                })),
            )
            .await?;
        if admission.token.is_empty() || admission.participant_id.is_nil() {
            return Err(Error::Response);
        }
        Ok(admission)
    }

    pub async fn revoke(&self, meeting: Uuid, participant: Uuid) -> Result<(), Error> {
        let reply = self
            .request(
                Method::Delete,
                &format!("/meetings/{meeting}/participants/{participant}"),
                None,
            )
            .await?;
        if reply.status != 404 {
            let _ = Self::envelope::<Value>(reply)?;
        }
        Ok(())
    }

    async fn active_session(&self, meeting: Uuid) -> Result<Option<ActiveSession>, Error> {
        let reply = self
            .request(
                Method::Get,
                &format!("/meetings/{meeting}/active-session"),
                None,
            )
            .await?;
        if reply.status == 404 {
            return Ok(None);
        }
        Self::envelope(reply)
    }

    pub async fn verify_connected(&self, meeting: Uuid, alias: Uuid) -> Result<bool, Error> {
        Ok(self.active_peer_count(meeting, alias).await? == 1)
    }

    pub async fn active_peer_count(&self, meeting: Uuid, alias: Uuid) -> Result<usize, Error> {
        let Some(session) = self.active_session(meeting).await? else {
            return Ok(0);
        };
        if session.status != "LIVE" {
            return Ok(0);
        }
        // Session reports distinguish provider peer IDs from the admission's custom identity.
        let peers: SessionParticipants = self
            .data(
                Method::Get,
                &format!(
                    "/sessions/{}/participants?search={alias}&per_page=50",
                    session.id
                ),
                None,
            )
            .await?;
        if peers
            .paging
            .is_some_and(|p| p.total_count > peers.participants.len())
        {
            return Err(Error::Response);
        }
        let mut active = std::collections::BTreeSet::new();
        for peer in peers.participants {
            if peer.custom_participant_id == Some(alias)
                && peer.joined_at.is_some()
                && peer.left_at.is_none()
            {
                active.insert(peer.id);
            }
        }
        Ok(active.len())
    }

    pub async fn duplicate_aliases(
        &self,
        meeting: Uuid,
    ) -> Result<std::collections::BTreeSet<Uuid>, Error> {
        let Some(session) = self.active_session(meeting).await? else {
            return Ok(Default::default());
        };
        let mut active =
            std::collections::BTreeMap::<Uuid, std::collections::BTreeSet<Uuid>>::new();
        for page in 1..=4 {
            let peers: SessionParticipants = self
                .data(
                    Method::Get,
                    &format!(
                        "/sessions/{}/participants?per_page=50&page={page}",
                        session.id
                    ),
                    None,
                )
                .await?;
            let more = peers.paging.is_some_and(|p| p.total_count > page * 50);
            for peer in peers.participants {
                if let Some(alias) = peer.custom_participant_id
                    && peer.joined_at.is_some()
                    && peer.left_at.is_none()
                {
                    active.entry(alias).or_default().insert(peer.id);
                }
            }
            if !more {
                return Ok(active
                    .into_iter()
                    .filter_map(|(alias, ids)| (ids.len() > 1).then_some(alias))
                    .collect());
            }
        }
        Err(Error::Response)
    }

    pub async fn end(&self, meeting: Uuid) -> Result<(), Error> {
        let status: Value = self
            .data(
                Method::Patch,
                &format!("/meetings/{meeting}"),
                Some(json!({ "status": "INACTIVE" })),
            )
            .await?;
        if status["status"].as_str() != Some("INACTIVE") {
            return Err(Error::Response);
        }
        // Inactive denies new joins. Kick any existing peers before confirming shutdown.
        let reply = self
            .request(
                Method::Post,
                &format!("/meetings/{meeting}/active-session/kick-all"),
                None,
            )
            .await?;
        if reply.status != 404 {
            let _ = Self::envelope::<Value>(reply)?;
        }
        if self
            .active_session(meeting)
            .await?
            .is_some_and(|session| session.live_participants > 0)
        {
            return Err(Error::Response);
        }
        Ok(())
    }
}

fn safe_preset_name(preset: &Value, role: VoiceRole) -> Option<&str> {
    let permissions = &preset["permissions"];
    let audio = if role == VoiceRole::Listener {
        "NOT_ALLOWED"
    } else {
        "ALLOWED"
    };
    let allowed = preset.pointer("/config/view_type").and_then(Value::as_str) == Some("AUDIO_ROOM")
        && permissions
            .pointer("/media/audio/can_produce")
            .and_then(Value::as_str)
            == Some(audio)
        && ["/media/video/can_produce", "/media/screenshare/can_produce"]
            .iter()
            .all(|path| permissions.pointer(path).and_then(Value::as_str) == Some("NOT_ALLOWED"))
        && [
            "/can_record",
            "/can_livestream",
            "/can_edit_display_name",
            "/can_accept_production_requests",
            "/can_change_participant_permissions",
            "/accept_waiting_requests",
            "/kick_participant",
            "/disable_participant_audio",
            "/disable_participant_video",
            "/disable_participant_screensharing",
            "/chat/private/can_send",
            "/chat/public/can_send",
            "/chat/private/can_receive",
            "/connected_meetings/can_alter_connected_meetings",
            "/connected_meetings/can_switch_connected_meetings",
            "/connected_meetings/can_switch_to_parent_meeting",
            "/plugins/can_start",
        ]
        .iter()
        .all(|path| permissions.pointer(path).and_then(Value::as_bool) == Some(false))
        && permissions["transcription_enabled"].as_bool() != Some(true)
        && permissions["is_recorder"].as_bool() != Some(true)
        && permissions["recorder_type"].as_str() == Some("NONE")
        && permissions["waiting_room_type"].as_str() == Some("SKIP");
    if allowed {
        preset["name"].as_str().filter(|name| !name.is_empty())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener() -> Value {
        json!({
            "name": "listener",
            "config": { "view_type": "AUDIO_ROOM" },
            "permissions": {
                "media": {
                    "audio": { "can_produce": "NOT_ALLOWED" },
                    "video": { "can_produce": "NOT_ALLOWED" },
                    "screenshare": { "can_produce": "NOT_ALLOWED" },
                },
                "accept_waiting_requests": false,
                "can_record": false,
                "can_livestream": false,
                "can_edit_display_name": false,
                "can_accept_production_requests": false,
                "can_change_participant_permissions": false,
                "kick_participant": false,
                "disable_participant_audio": false,
                "disable_participant_video": false,
                "disable_participant_screensharing": false,
                "chat": { "private": { "can_send": false, "can_receive": false }, "public": { "can_send": false } },
                "connected_meetings": {
                    "can_alter_connected_meetings": false,
                    "can_switch_connected_meetings": false,
                    "can_switch_to_parent_meeting": false,
                },
                "plugins": { "can_start": false },
                "recorder_type": "NONE",
                "waiting_room_type": "SKIP",
            }
        })
    }

    #[test]
    fn listener_cannot_publish_or_record_and_speakers_need_audio() {
        let mut preset = listener();
        assert_eq!(
            safe_preset_name(&preset, VoiceRole::Listener),
            Some("listener")
        );
        assert_eq!(safe_preset_name(&preset, VoiceRole::Speaker), None);
        preset["permissions"]["media"]["audio"]["can_produce"] = json!("ALLOWED");
        assert_eq!(safe_preset_name(&preset, VoiceRole::Listener), None);
        assert!(safe_preset_name(&preset, VoiceRole::Speaker).is_some());
        preset["permissions"]["can_record"] = json!(true);
        assert_eq!(safe_preset_name(&preset, VoiceRole::Speaker), None);
    }

    #[test]
    fn redirect_responses_are_rejected() {
        let redirect = HttpReply {
            status: 307,
            retry_after_secs: None,
            body: json!({"success": true, "data": {"id": Uuid::nil()}}).to_string(),
        };
        assert_eq!(
            RealtimeKit::envelope::<Value>(redirect).unwrap_err(),
            Error::Status(307)
        );
    }

    #[test]
    fn errors_and_admission_debug_hide_credentials() {
        let err = RealtimeKit::envelope::<Value>(HttpReply {
            status: 403,
            retry_after_secs: None,
            body: "test credential".into(),
        })
        .unwrap_err();
        assert_eq!(err, Error::Status(403));
        let admission = Admission {
            participant_id: Uuid::nil(),
            token: "test credential".into(),
        };
        assert!(!format!("{admission:?}").contains(&admission.token));
    }
}
