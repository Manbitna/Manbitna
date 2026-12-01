//! Adapters from the `app` ports to Cloudflare bindings: `fetch` for the email provider, the
//! `EMAIL_QUEUE` producer, the `LOGOS` R2 bucket and the `CODE_LIMITER` rate limit.
//!
//! The SDK's JavaScript-backed futures are not `Send`; the ports are, because the `app` crate is
//! shared with native code. A Workers isolate runs one thread, so each adapter wraps its future in
//! the SDK's `SendFuture` (the SDK's own documented way, `worker::send`).

use app::http::BoxFuture;
use app::mail::{EmailQueue, HttpClient, HttpReply, QueueError, QueuedInvitation};
use app::services::{LogoStore, RateLimiter, StoreError, StoredObject};
use worker::send::{SendFuture, SendWrapper};
use worker::wasm_bindgen::JsValue;
use worker::{
    Bucket, Fetch, Headers, HttpMetadata, Method, MessageBuilder, Queue, Request, RequestInit,
};

// ---------------------------------------------------------------------------------------------
// HTTP: the Resend adapter's client

/// `HttpClient` over the runtime's `fetch`.
pub struct FetchClient;

impl HttpClient for FetchClient {
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'a str, String)],
        body: String,
    ) -> BoxFuture<'a, Result<HttpReply, String>> {
        Box::pin(SendFuture::new(async move {
            let request_headers = Headers::new();
            for (name, value) in headers {
                request_headers.set(name, value).map_err(|e| e.to_string())?;
            }
            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(request_headers)
                .with_body(Some(JsValue::from_str(&body)));
            let request = Request::new_with_init(url, &init).map_err(|e| e.to_string())?;
            let mut response = Fetch::Request(request).send().await.map_err(|e| e.to_string())?;
            let retry_after_secs = response
                .headers()
                .get("retry-after")
                .ok()
                .flatten()
                .and_then(|v| v.trim().parse::<u32>().ok());
            let status = response.status_code();
            // The body only matters for the log line of a refusal; an unreadable one is empty.
            let body = response.text().await.unwrap_or_default();
            Ok(HttpReply {
                status,
                body,
                retry_after_secs,
            })
        }))
    }
}

// ---------------------------------------------------------------------------------------------
// Queue: EMAIL_QUEUE producer

/// `EmailQueue` over the `EMAIL_QUEUE` producer binding.
pub struct QueueProducer(Queue);

impl QueueProducer {
    pub fn new(queue: Queue) -> Self {
        QueueProducer(queue)
    }
}

impl EmailQueue for QueueProducer {
    fn enqueue<'a>(
        &'a self,
        message: &'a QueuedInvitation,
        delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(SendFuture::new(async move {
            let builder = MessageBuilder::new(message);
            let builder = if delay_secs > 0 {
                builder.delay_seconds(delay_secs)
            } else {
                builder
            };
            self.0
                .send(builder.build())
                .await
                .map_err(|e| QueueError(e.to_string()))
        }))
    }
}

// ---------------------------------------------------------------------------------------------
// R2: LOGOS

/// `LogoStore` over the `LOGOS` bucket.
pub struct R2Logos(SendWrapper<Bucket>);

impl R2Logos {
    pub fn new(bucket: Bucket) -> Self {
        R2Logos(SendWrapper(bucket))
    }
}

fn store_error(e: impl std::fmt::Display) -> StoreError {
    StoreError(e.to_string())
}

impl LogoStore for R2Logos {
    fn put<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        content_type: &'a str,
    ) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(SendFuture::new(async move {
            self.0
                .0
                .put(key, bytes)
                .http_metadata(HttpMetadata {
                    content_type: Some(content_type.to_string()),
                    ..HttpMetadata::default()
                })
                .execute()
                .await
                .map(|_| ())
                .map_err(store_error)
        }))
    }

    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<StoredObject>, StoreError>> {
        Box::pin(SendFuture::new(async move {
            let Some(object) = self.0.0.get(key).execute().await.map_err(store_error)? else {
                return Ok(None);
            };
            let content_type = object
                .http_metadata()
                .content_type
                .unwrap_or_else(|| "application/octet-stream".to_string());
            let Some(body) = object.body() else {
                return Ok(None);
            };
            let bytes = body.bytes().await.map_err(store_error)?;
            Ok(Some(StoredObject {
                bytes,
                content_type,
            }))
        }))
    }

    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(SendFuture::new(async move {
            self.0.0.delete(key).await.map_err(store_error)
        }))
    }
}

// ---------------------------------------------------------------------------------------------
// Rate limit: CODE_LIMITER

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

// ---------------------------------------------------------------------------------------------
// Background work: ctx.wait_until

/// `Background` over the fetch event's `ctx.waitUntil`: the response is not held for the task.
pub struct WaitUntil(std::sync::Arc<worker::Context>);

impl WaitUntil {
    pub fn new(ctx: std::sync::Arc<worker::Context>) -> Self {
        WaitUntil(ctx)
    }
}

impl app::services::Background for WaitUntil {
    fn defer(&self, task: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        self.0.wait_until(task);
        Box::pin(async {})
    }
}
