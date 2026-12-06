use app::http::BoxFuture;
use app::inbox::delivery::{
    DESTINATION_EXPIRED, Push, PushAlert, PushDestination, valid_apns_token, valid_fcm_token,
    valid_web_push,
};
use app::mail::MailError;
use wasm_bindgen::prelude::*;
use worker::{Env, js_sys::Promise, send::SendFuture, wasm_bindgen_futures::JsFuture};

use crate::runtime::setting;

#[wasm_bindgen(module = "/src/push.js")]
extern "C" {
    #[wasm_bindgen(js_name = sendInboxFcm)]
    fn send_fcm(
        project: &str,
        email: &str,
        pem: &str,
        token: &str,
        ttl: u32,
        payload: &str,
    ) -> Promise;

    #[wasm_bindgen(js_name = sendInboxApns)]
    fn send_apns(
        team_id: &str,
        key_id: &str,
        pem: &str,
        topic: &str,
        host: &str,
        token: &str,
        ttl: u32,
        collapse_id: &str,
        payload: &str,
    ) -> Promise;

    #[wasm_bindgen(js_name = sendInboxWebPush)]
    fn send_web_push(
        jwk: &str,
        public_key: &str,
        subject: &str,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        ttl: u32,
        payload: &str,
    ) -> Promise;
}

struct Fcm {
    project: String,
    email: String,
    pem: String,
}

struct Apns {
    team_id: String,
    key_id: String,
    pem: String,
    topic: String,
    host: String,
}

struct WebPush {
    jwk: String,
    public_key: String,
    subject: String,
}

pub struct Providers {
    fcm: Option<Fcm>,
    apns: Option<Apns>,
    web_push: Option<WebPush>,
}

impl Providers {
    pub fn from_env(env: &Env) -> Self {
        let fcm = (|| {
            Some(Fcm {
                project: setting(env, "INBOX_FCM_PROJECT").ok()?,
                email: setting(env, "INBOX_FCM_CLIENT_EMAIL").ok()?,
                pem: setting(env, "INBOX_FCM_PRIVATE_KEY").ok()?,
            })
        })();
        let apns = (|| {
            Some(Apns {
                team_id: setting(env, "INBOX_APNS_TEAM_ID").ok()?,
                key_id: setting(env, "INBOX_APNS_KEY_ID").ok()?,
                pem: setting(env, "INBOX_APNS_PRIVATE_KEY").ok()?,
                topic: setting(env, "INBOX_APNS_TOPIC").ok()?,
                host: setting(env, "INBOX_APNS_HOST").ok()?,
            })
        })();
        let web_push = (|| {
            Some(WebPush {
                jwk: setting(env, "INBOX_VAPID_JWK").ok()?,
                public_key: setting(env, "INBOX_VAPID_PUBLIC_KEY").ok()?,
                subject: setting(env, "INBOX_VAPID_SUBJECT").ok()?,
            })
        })();
        Self {
            fcm,
            apns,
            web_push,
        }
    }
}

impl Push for Providers {
    fn send<'a>(&'a self, alert: &'a PushAlert<'_>) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(SendFuture::new(async move {
            let payload = serde_json::json!({
                "id": alert.dispatch_id, "title": alert.title, "prompt": alert.prompt, "path": alert.path,
            }).to_string();
            let request = match alert.destination {
                PushDestination::Fcm(token) if valid_fcm_token(token) => {
                    let fcm = self.fcm.as_ref().ok_or_else(unavailable)?;
                    send_fcm(
                        &fcm.project,
                        &fcm.email,
                        &fcm.pem,
                        token,
                        alert.ttl_seconds,
                        &payload,
                    )
                }
                PushDestination::Apns(token) if valid_apns_token(token) => {
                    let apns = self.apns.as_ref().ok_or_else(unavailable)?;
                    send_apns(
                        &apns.team_id,
                        &apns.key_id,
                        &apns.pem,
                        &apns.topic,
                        &apns.host,
                        token,
                        alert.ttl_seconds,
                        &alert.dispatch_id.to_string(),
                        &payload,
                    )
                }
                PushDestination::WebPush {
                    endpoint,
                    p256dh,
                    auth,
                } if valid_web_push(endpoint, p256dh, auth) => {
                    let web = self.web_push.as_ref().ok_or_else(unavailable)?;
                    send_web_push(
                        &web.jwk,
                        &web.public_key,
                        &web.subject,
                        endpoint,
                        p256dh,
                        auth,
                        alert.ttl_seconds,
                        &payload,
                    )
                }
                _ => return Err(MailError::Permanent("invalid push destination".into())),
            };
            let response = JsFuture::from(request).await.map_err(|_| unavailable())?;
            match response.as_string().as_deref() {
                Some("accepted") => Ok(()),
                Some("gone") => Err(MailError::Permanent(DESTINATION_EXPIRED.into())),
                Some("refused") => Err(MailError::Permanent("push provider refused".into())),
                Some(value) => Err(MailError::Transient {
                    retry_after_secs: value
                        .strip_prefix("retry:")
                        .and_then(|secs| secs.parse().ok()),
                    detail: "push provider unavailable".into(),
                }),
                None => Err(unavailable()),
            }
        }))
    }
}

fn unavailable() -> MailError {
    MailError::Transient {
        retry_after_secs: None,
        detail: "push provider unavailable".into(),
    }
}
