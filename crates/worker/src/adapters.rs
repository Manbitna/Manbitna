//! Adapters from the `app` ports to Cloudflare bindings: `fetch` for the email provider, the
//! `EMAIL_QUEUE` producer and the `LOGOS` R2 bucket (the `CODE_LIMITER` rate limit is in `limits`).
//!
//! The SDK's JavaScript-backed futures are not `Send`; the ports are, because the `app` crate is
//! shared with native code. A Workers isolate runs one thread, so each adapter wraps its future in
//! the SDK's `SendFuture` (the SDK's own documented way, `worker::send`).

use app::http::BoxFuture;
use app::mail::{EmailQueue, HttpClient, HttpReply, QueueError, QueuedInvitation};
use app::services::{LogoStore, StoreError, StoredObject};
use worker::send::{SendFuture, SendWrapper};
use worker::wasm_bindgen::JsValue;
use worker::{
    Bucket, Fetch, Headers, HttpMetadata, BatchMessageBuilder, MessageBuilder, Method, Queue, Request, RequestInit,
};

// ---------------------------------------------------------------------------------------------
// HTTP: the Resend adapter's client

/// `HttpClient` over the runtime's `fetch`.
#[cfg_attr(feature = "demo", allow(dead_code))]
pub struct FetchClient;

impl HttpClient for FetchClient {
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'a str, String)],
        body: String,
    ) -> BoxFuture<'a, Result<HttpReply, String>> {
        fetch_json(Method::Post, url, headers, Some(body), true)
    }
}

#[cfg(not(feature = "demo"))]
impl app::realtimekit::Transport for FetchClient {
    fn request<'a>(
        &'a self,
        method: app::realtimekit::Method,
        url: &'a str,
        authorization: &'a str,
        body: Option<String>,
    ) -> BoxFuture<'a, Result<HttpReply, app::realtimekit::Error>> {
        use app::realtimekit::Method as Verb;

        Box::pin(async move {
            let method = match method {
                Verb::Get => Method::Get,
                Verb::Post => Method::Post,
                Verb::Patch => Method::Patch,
                Verb::Delete => Method::Delete,
            };
            let headers = [
                ("Authorization", authorization.to_string()),
                ("Content-Type", "application/json".to_string()),
            ];
            fetch_json(method, url, &headers, body, false)
                .await
                .map_err(|_| app::realtimekit::Error::Transport)
        })
    }
}

fn fetch_json<'a>(
    method: Method,
    url: &'a str,
    headers: &'a [(&'a str, String)],
    body: Option<String>,
    follow_redirects: bool,
) -> BoxFuture<'a, Result<HttpReply, String>> {
    Box::pin(SendFuture::new(async move {
        app::obs::subrequest();
        let request_headers = Headers::new();
        for (name, value) in headers {
            request_headers.set(name, value).map_err(|e| e.to_string())?;
        }
        let mut init = RequestInit::new();
        init.with_method(method).with_headers(request_headers);
        if !follow_redirects {
            // The Worker compatibility date predates support for redirect: error.
            init.with_redirect(worker::RequestRedirect::Manual);
        }
        if let Some(body) = &body {
            init.with_body(Some(JsValue::from_str(body)));
        }
        let request = Request::new_with_init(url, &init).map_err(|e| e.to_string())?;
        let mut response = Fetch::Request(request).send().await.map_err(|e| e.to_string())?;
        let retry_after_secs = response
            .headers()
            .get("retry-after")
            .ok()
            .flatten()
            .and_then(|v| v.trim().parse::<u32>().ok());
        let status = response.status_code();
        let body = response.text().await.unwrap_or_default();
        Ok(HttpReply { status, body, retry_after_secs })
    }))
}

// ---------------------------------------------------------------------------------------------
// Queue: EMAIL_QUEUE producer

/// `EmailQueue` over the `EMAIL_QUEUE` producer binding. The demo deployment has no email queue
/// (feature 010 FR-012), so a demo build never makes one.
#[cfg_attr(feature = "demo", allow(dead_code))]
pub struct QueueProducer(Queue);

#[cfg_attr(feature = "demo", allow(dead_code))]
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
            app::obs::subrequest();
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

    /// One subrequest for the whole batch: a bulk invitation is at most 50 messages of about 1 KB, under the
    /// queue's 100 messages and 256 KB.
    fn enqueue_many<'a>(
        &'a self,
        messages: &'a [QueuedInvitation],
        delay_secs: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(SendFuture::new(async move {
            app::obs::subrequest();
            let builder = BatchMessageBuilder::new().messages(messages.to_vec());
            let builder = if delay_secs > 0 { builder.delay_seconds(delay_secs) } else { builder };
            self.0.send_batch(builder.build()).await.map_err(|e| QueueError(e.to_string()))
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
