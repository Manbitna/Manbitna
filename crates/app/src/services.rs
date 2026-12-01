//! The platform services handlers use besides the database (feature 001 T030): email, the email
//! queue, logo storage, the per-IP rate limit on sign-in code requests, and the settings that come
//! from Worker secrets. Handlers receive [`Services`] as `Extension<Services>`, next to
//! `Extension<Db>`; the Worker builds it from its bindings, the devserver from local stand-ins.
//! This crate names no platform: every port here is a trait.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::http::BoxFuture;
use crate::mail::{InvitationSender, Mailer};

/// Values that come from Worker secrets and variables (`.dev.vars.example` lists them). Never
/// from code, never printed.
#[derive(Clone)]
pub struct Settings {
    /// `APP_ORIGIN`: the origin links in emails point to, for example `https://manbitna.com`.
    pub app_origin: String,
    /// `OTP_PEPPER`: the HMAC key of sign-in codes (research R4).
    pub otp_pepper: String,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("app_origin", &self.app_origin)
            .field("otp_pepper", &"<secret>")
            .finish()
    }
}

/// Why a storage operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "storage error: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

/// A stored file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredObject {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// School logos (the `LOGOS` bucket). Keys are chosen by the caller and carry the school id, so a
/// key never crosses schools; the stored value is `schools.logo_object_key`.
pub trait LogoStore: Send + Sync {
    fn put<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        content_type: &'a str,
    ) -> BoxFuture<'a, Result<(), StoreError>>;
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>>;
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), StoreError>>;
}

/// A rate limit by key (the `CODE_LIMITER` binding): the per-IP limit on sign-in code requests.
pub trait RateLimiter: Send + Sync {
    /// Whether one more request for `key` fits in the current window.
    fn allow<'a>(&'a self, key: &'a str) -> BoxFuture<'a, bool>;
}

/// Work that should finish after the response has been sent. The Worker runs it under
/// `ctx.wait_until`, so the person does not wait for it; the devserver and tests run it before
/// answering, so output is in order. Used for the sign-in code email: sending it only for known
/// addresses, inside the response path, would let the response time tell an address that has an
/// account from one that has not.
pub trait Background: Send + Sync {
    /// Takes the task; the returned future is what the handler awaits (immediate for the Worker,
    /// the task itself for [`Inline`]).
    fn defer(&self, task: BoxFuture<'static, ()>) -> BoxFuture<'static, ()>;
}

/// Runs the work in the handler's own request.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inline;

impl Background for Inline {
    fn defer(&self, task: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        task
    }
}

/// Everything handlers need beyond the database.
#[derive(Clone)]
pub struct Services {
    pub settings: Settings,
    pub mailer: Arc<dyn Mailer>,
    pub invitations: InvitationSender,
    pub logos: Arc<dyn LogoStore>,
    pub code_limiter: Arc<dyn RateLimiter>,
    pub background: Arc<dyn Background>,
}

/// Logos kept in memory (devserver and tests).
#[derive(Clone, Default)]
pub struct MemoryLogoStore(Arc<Mutex<HashMap<String, StoredObject>>>);

impl LogoStore for MemoryLogoStore {
    fn put<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        content_type: &'a str,
    ) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            let mut map = self.0.lock().map_err(|_| StoreError("poisoned".into()))?;
            map.insert(
                key.to_string(),
                StoredObject {
                    bytes,
                    content_type: content_type.to_string(),
                },
            );
            Ok(())
        })
    }

    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>> {
        Box::pin(async move {
            let map = self.0.lock().map_err(|_| StoreError("poisoned".into()))?;
            Ok(map.get(key).cloned())
        })
    }

    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            let mut map = self.0.lock().map_err(|_| StoreError("poisoned".into()))?;
            map.remove(key);
            Ok(())
        })
    }
}

/// A limiter that always allows (devserver).
#[derive(Clone, Copy, Debug, Default)]
pub struct Unlimited;

impl RateLimiter for Unlimited {
    fn allow<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async { true })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_never_print_the_pepper() {
        let s = Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "super-secret-value".into(),
        };
        assert!(!format!("{s:?}").contains("super-secret-value"));
    }

    #[tokio::test]
    async fn memory_logo_store_round_trips() {
        let store = MemoryLogoStore::default();
        assert_eq!(store.get("a").await.unwrap(), None);
        store.put("a", vec![1, 2, 3], "image/png").await.unwrap();
        let got = store.get("a").await.unwrap().unwrap();
        assert_eq!((got.bytes, got.content_type), (vec![1, 2, 3], "image/png".to_string()));
        store.delete("a").await.unwrap();
        assert_eq!(store.get("a").await.unwrap(), None);
    }
}
