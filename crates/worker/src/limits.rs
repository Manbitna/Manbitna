//! The per-IP rate limit on sign-in code requests (feature 001 T083; research R4).
//!
//! `app::services::RateLimiter` is the port; the sign-in handlers (web and API) ask it
//! `allow("code:<client address>")` before they touch the database, and answer 429 with a
//! `Retry-After` when it says no. Here the port is backed by the Workers rate-limit binding
//! `CODE_LIMITER` (its limit and period are set by the infrastructure code: `infra/` and
//! `wrangler.dev.jsonc`). The devserver backs the same port with `app::services::MemoryRateLimiter`.
//!
//! The limit depends on the client, never on the email address, so it tells nothing about which
//! addresses have an account. The per-address limit (3 codes per 15 minutes) is in the database.

use app::http::BoxFuture;
use app::services::RateLimiter;
use worker::send::{SendFuture, SendWrapper};

/// `RateLimiter` over the `CODE_LIMITER` binding. A failure of the binding allows the request:
/// the per-email limit in the database still applies (research R4).
pub struct BindingLimiter(SendWrapper<worker::RateLimiter>);

impl BindingLimiter {
    pub fn new(limiter: worker::RateLimiter) -> Self {
        BindingLimiter(SendWrapper(limiter))
    }
}

impl RateLimiter for BindingLimiter {
    fn allow<'a>(&'a self, key: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(SendFuture::new(async move {
            self.0
                .0
                .limit(key.to_string())
                .await
                .map_or(true, |outcome| outcome.success)
        }))
    }
}
