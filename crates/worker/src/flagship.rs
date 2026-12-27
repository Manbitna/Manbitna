//! The OpenFeature provider over the Workers Flagship binding `env.FLAGS` (055). A release flag's
//! variations are the strings `on` and `off` (infra/modules/flagship), read here as a boolean.
//! `cloudflare-flagship` talks HTTP and does not build for wasm32 (research.md).

use app::obs::{Entry, ErrorClass, Logger};
use app::release::field;
use open_feature::provider::{FeatureProvider, ProviderMetadata, ResolutionDetails};
use open_feature::{
    EvaluationContext, EvaluationError, EvaluationErrorCode, EvaluationResult, StructValue, async_trait,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use worker::Env;
use worker::send::{SendFuture, SendWrapper};

const BINDING: &str = "FLAGS";

#[wasm_bindgen]
extern "C" {
    type Flagship;

    #[wasm_bindgen(method, catch, js_name = getStringDetails)]
    fn get_string_details(this: &Flagship, key: &str, default: &str, context: &JsValue) -> Result<js_sys::Promise, JsValue>;
}

pub struct FlagshipProvider {
    metadata: ProviderMetadata,
    binding: Option<SendWrapper<Flagship>>,
    log: Logger,
}

impl FlagshipProvider {
    /// A deployment without the binding answers every question with an error, so releases are unknown.
    pub fn new(env: &Env) -> Self {
        let binding = js_sys::Reflect::get(env.as_ref(), &BINDING.into())
            .ok()
            .filter(|value| value.is_object())
            .map(|value| SendWrapper::new(value.unchecked_into::<Flagship>()));
        let log = crate::runtime::logger(env);
        FlagshipProvider { metadata: ProviderMetadata::new("cloudflare-flagship-binding"), binding, log }
    }
}

fn error(code: EvaluationErrorCode) -> EvaluationError {
    EvaluationError::builder().code(code).build()
}

fn context_object(context: &EvaluationContext) -> Result<JsValue, JsValue> {
    let object = js_sys::Object::new();
    if let Some(key) = &context.targeting_key {
        js_sys::Reflect::set(&object, &"targetingKey".into(), &key.into())?;
    }
    for name in context.custom_fields.keys() {
        if let Some(value) = field(context, name) {
            js_sys::Reflect::set(&object, &name.into(), &value.into())?;
        }
    }
    Ok(object.into())
}

/// `{ value, errorCode? }`. An error code means the value is the default, not an answer.
async fn evaluate(binding: &Flagship, key: &str, context: &EvaluationContext) -> Option<bool> {
    let context = context_object(context).ok()?;
    let promise = binding.get_string_details(key, "off", &context).ok()?;
    let details = JsFuture::from(promise).await.ok()?;
    let read = |name: &str| js_sys::Reflect::get(&details, &name.into()).ok();
    if read("errorCode").is_some_and(|code| !code.is_undefined() && !code.is_null()) {
        return None;
    }
    match read("value")?.as_string()?.as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

fn unsupported<T>() -> EvaluationResult<ResolutionDetails<T>> {
    Err(error(EvaluationErrorCode::TypeMismatch))
}

#[async_trait]
impl FeatureProvider for FlagshipProvider {
    fn metadata(&self) -> &ProviderMetadata {
        &self.metadata
    }

    async fn resolve_bool_value(&self, key: &str, context: &EvaluationContext) -> EvaluationResult<ResolutionDetails<bool>> {
        let Some(binding) = &self.binding else {
            return Err(error(EvaluationErrorCode::ProviderNotReady));
        };
        match SendFuture::new(evaluate(binding, key, context)).await {
            Some(value) => Ok(ResolutionDetails::new(value)),
            None => {
                // Otherwise a failing flag service looks like a feature nobody released.
                self.log.emit(&Entry::error(ErrorClass::ProviderRefused).what("flagship"));
                Err(error(EvaluationErrorCode::General("flagship".into())))
            }
        }
    }

    async fn resolve_int_value(&self, _: &str, _: &EvaluationContext) -> EvaluationResult<ResolutionDetails<i64>> {
        unsupported()
    }

    async fn resolve_float_value(&self, _: &str, _: &EvaluationContext) -> EvaluationResult<ResolutionDetails<f64>> {
        unsupported()
    }

    async fn resolve_string_value(&self, _: &str, _: &EvaluationContext) -> EvaluationResult<ResolutionDetails<String>> {
        unsupported()
    }

    async fn resolve_struct_value(&self, _: &str, _: &EvaluationContext) -> EvaluationResult<ResolutionDetails<StructValue>> {
        unsupported()
    }
}
