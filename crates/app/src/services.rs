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
    /// `APP_ORIGIN`: production letters link to the sender's school host; other builds use this origin directly.
    pub app_origin: crate::school_host::WebOrigin,
    /// `OTP_PEPPER`: the HMAC key of sign-in codes (research R4).
    pub otp_pepper: String,
    /// `CHECK_IN_SECRET`: the signing key for attendance cards (020 FR-002). Empty when
    /// card printing and scanning are unavailable.
    pub check_in_secret: String,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("app_origin", &self.app_origin)
            .field("otp_pepper", &"<secret>")
            .field("check_in_secret", &"<secret>")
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
    pub inbox: Option<crate::inbox::delivery::Outbound>,
    pub invitations: InvitationSender,
    pub logos: Arc<dyn LogoStore>,
    pub profile_photos: Option<Arc<dyn LogoStore>>,
    pub code_limiter: Arc<dyn RateLimiter>,
    pub background: Arc<dyn Background>,
}

#[cfg(feature = "demo")]
impl Services {
    /// Every port of the services that can send something out of the process, with whether it is the
    /// demo's (feature 010 R6, FR-012). The destructuring names every field, so a later feature that
    /// adds a port (005's push, 004's alerts) does not compile until it is listed here, and the
    /// demo test then fails until a demo implementation is wired for it.
    pub fn outbound(&self) -> Vec<(&'static str, bool)> {
        let Services {
            settings: _,
            mailer,
            inbox,
            invitations,
            logos: _,
            profile_photos: _,
            code_limiter: _,
            background: _,
        } = self;
        vec![
            ("mailer", mailer.is_demo()),
            ("invitation queue", invitations.queue().is_demo()),
            (
                "inbox push",
                inbox.as_ref().is_some_and(|ports| ports.push.is_demo()),
            ),
            (
                "inbox email",
                inbox.as_ref().is_some_and(|ports| ports.email.is_demo()),
            ),
        ]
    }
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

/// A fixed-window limiter kept in memory: the devserver's stand-in for the Worker's `CODE_LIMITER`
/// binding (feature 001 T083). At most `limit` requests per key in each window of `period_ms`; the
/// window of a key starts at its first request. Keys are client addresses, so the map is pruned of
/// windows that have ended each time a new key is seen. The clock is injected, because `std::time`
/// has none on `wasm32-unknown-unknown` and tests need to move it.
#[derive(Clone)]
pub struct MemoryRateLimiter {
    limit: u32,
    period_ms: u64,
    now_ms: fn() -> u64,
    windows: Arc<Mutex<HashMap<String, (u64, u32)>>>,
}

impl MemoryRateLimiter {
    pub fn new(limit: u32, period_ms: u64, now_ms: fn() -> u64) -> Self {
        MemoryRateLimiter {
            limit,
            period_ms,
            now_ms,
            windows: Arc::default(),
        }
    }

    fn admit(&self, key: &str) -> bool {
        let now = (self.now_ms)();
        let Ok(mut windows) = self.windows.lock() else {
            // A poisoned lock must not lock everybody out: the per-email limit in the database
            // still applies (research R4), like a failure of the real binding.
            return true;
        };
        if !windows.contains_key(key) {
            windows.retain(|_, (start, _)| now.saturating_sub(*start) < self.period_ms);
        }
        let entry = windows.entry(key.to_string()).or_insert((now, 0));
        if now.saturating_sub(entry.0) >= self.period_ms {
            *entry = (now, 0);
        }
        if entry.1 >= self.limit {
            return false;
        }
        entry.1 += 1;
        true
    }
}

impl RateLimiter for MemoryRateLimiter {
    fn allow<'a>(&'a self, key: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async move { self.admit(key) })
    }
}

/// A limiter that always allows (tests, and the devserver when `MANBITNA_CODE_LIMIT=0`).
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
    use std::sync::atomic::{AtomicU64, Ordering};

    static CLOCK: AtomicU64 = AtomicU64::new(0);
    fn clock() -> u64 {
        CLOCK.load(Ordering::SeqCst)
    }

    #[test]
    fn the_memory_limiter_allows_a_limit_per_key_and_window() {
        CLOCK.store(1_000, Ordering::SeqCst);
        let limiter = MemoryRateLimiter::new(2, 60_000, clock);
        assert!(limiter.admit("code:a"));
        assert!(limiter.admit("code:a"));
        assert!(
            !limiter.admit("code:a"),
            "the third request in the window is refused"
        );
        assert!(limiter.admit("code:b"), "another client has its own window");
        CLOCK.store(61_000, Ordering::SeqCst);
        assert!(
            limiter.admit("code:a"),
            "a new window starts after the period"
        );
        assert_eq!(limiter.windows.lock().unwrap().len(), 2);
        CLOCK.store(200_000, Ordering::SeqCst);
        assert!(limiter.admit("code:c"));
        assert_eq!(
            limiter.windows.lock().unwrap().len(),
            1,
            "ended windows are pruned"
        );
    }

    #[test]
    fn settings_never_print_the_pepper() {
        let s = Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "super-secret-value".into(),
            check_in_secret: "other-secret-value".into(),
        };
        assert!(!format!("{s:?}").contains("super-secret-value"));
        assert!(!format!("{s:?}").contains("other-secret-value"));
    }

    #[tokio::test]
    async fn memory_logo_store_round_trips() {
        let store = MemoryLogoStore::default();
        assert_eq!(store.get("a").await.unwrap(), None);
        store.put("a", vec![1, 2, 3], "image/png").await.unwrap();
        let got = store.get("a").await.unwrap().unwrap();
        assert_eq!(
            (got.bytes, got.content_type),
            (vec![1, 2, 3], "image/png".to_string())
        );
        store.delete("a").await.unwrap();
        assert_eq!(store.get("a").await.unwrap(), None);
    }
}
