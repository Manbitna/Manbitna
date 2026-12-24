//! Cloudflare Browser Run as the PDF renderer (feature 045): the `BROWSER` binding's `pdf` quick
//! action, so there is no API token. The page runs no script and may load nothing from the network.

use app::http::BoxFuture;
use app::pdf::{PdfError, PdfRenderer, Rendered};
use serde_json::json;
use wasm_bindgen::prelude::wasm_bindgen;
use worker::Env;
use worker::js_sys::{JSON, Promise, Reflect};
use worker::send::SendFuture;
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;

// The binding is an RPC stub: every property read on it is a remote method name, so
// `quickAction.call(…)` (what `Function::call2` emits) asks for a method that does not exist. An
// extern method compiles to `binding.quickAction(…)`, and checks no `instanceof Promise` on the
// thenable it returns.
#[wasm_bindgen]
extern "C" {
    type Binding;

    #[wasm_bindgen(method, catch, js_name = quickAction)]
    fn quick_action(this: &Binding, action: &str, options: &JsValue) -> Result<Promise, JsValue>;
}

pub struct BrowserRun {
    env: Env,
}

impl BrowserRun {
    pub fn new(env: Env) -> Self {
        BrowserRun { env }
    }

    async fn call(&self, html: &str) -> Result<Rendered, JsValue> {
        let options = json!({
            "html": html,
            "setJavaScriptEnabled": false,
            "rejectRequestPattern": ["^https?://"],
            "pdfOptions": { "printBackground": true, "preferCSSPageSize": true },
        });
        let browser: Binding = Reflect::get(self.env.as_ref(), &"BROWSER".into())?.unchecked_into();
        let promise = browser.quick_action("pdf", &JSON::parse(&options.to_string())?)?;
        let response: web_sys::Response = JsFuture::from(promise).await?.dyn_into()?;
        let status = response.status();
        if status == 429 {
            return Err(JsValue::from_f64(429.0));
        }
        if status != 200 {
            return Err(JsValue::from_str(&format!("browser run answered {status}")));
        }
        let browser_ms = response.headers().get("x-browser-ms-used")?.and_then(|v| v.parse().ok()).unwrap_or(0);
        let buffer = JsFuture::from(response.array_buffer()?).await?;
        Ok(Rendered { bytes: worker::js_sys::Uint8Array::new(&buffer).to_vec(), browser_ms })
    }
}

impl PdfRenderer for BrowserRun {
    fn render<'a>(&'a self, html: &'a str) -> BoxFuture<'a, Result<Rendered, PdfError>> {
        Box::pin(SendFuture::new(async move {
            self.call(html).await.map_err(|e| {
                let text = format!("{e:?}");
                // The daily allowance can also arrive as a thrown error naming the rate limit.
                if e.as_f64() == Some(429.0) || text.contains("429") || text.contains("Rate limit") {
                    PdfError::Busy
                } else {
                    PdfError::Failed(text)
                }
            })
        }))
    }
}
