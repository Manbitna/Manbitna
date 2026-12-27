//! Which schools and teachers a gated feature is released to (055), read through OpenFeature.
//! A release only offers or hides a feature; it never grants access (FR-005).

use std::sync::{Arc, Mutex};

use db::context::Job;
use db::voice_lessons::{self, Refusal};
use open_feature::provider::{FeatureProvider, ProviderMetadata, ResolutionDetails};
use open_feature::{
    Client, EvaluationContext, EvaluationError, EvaluationErrorCode, EvaluationReason,
    EvaluationResult, OpenFeature, StructValue, async_trait,
};
use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::http::BoxFuture;

pub const SCHOOL_FLAG: &str = "voice-lessons";
pub const TEACHER_FLAG: &str = "voice-lessons-teachers";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    On,
    Off,
    /// The service could not answer. Nothing new starts; nothing live is ended (FR-007).
    Unknown,
}

/// The releases of one deployment. The OpenFeature client is built on the first question.
pub struct Releases {
    init: Mutex<Option<BoxFuture<'static, Client>>>,
    client: OnceCell<Client>,
}

/// No provider: every release is unknown.
pub static NONE: Releases = Releases { init: Mutex::new(None), client: OnceCell::const_new() };

impl std::fmt::Debug for Releases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Releases")
    }
}

impl Releases {
    /// Leaked: a deployment has one, for the life of the process.
    pub fn new(provider: impl FeatureProvider) -> &'static Releases {
        let init: BoxFuture<'static, Client> = Box::pin(async move {
            let mut api = OpenFeature::default();
            api.set_provider(provider).await;
            api.create_client()
        });
        Box::leak(Box::new(Releases { init: Mutex::new(Some(init)), client: OnceCell::new() }))
    }

    /// Answers from a function: local development and tests (FR-013).
    pub fn fixed(answer: impl Fn(&str, &EvaluationContext) -> Option<bool> + Send + Sync + 'static) -> &'static Releases {
        Releases::new(Fixed { metadata: ProviderMetadata::new("fixed"), answer: Arc::new(answer) })
    }

    /// `RELEASE_OVERRIDES`, as `voice-lessons=on,voice-lessons-teachers=off`. A flag not named is unknown.
    pub fn overrides(text: &str) -> &'static Releases {
        let pairs: Vec<(String, bool)> = text
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .map(|(flag, value)| (flag.trim().to_string(), value.trim() == "on"))
            .collect();
        Releases::fixed(move |key, _| pairs.iter().find(|(flag, _)| flag == key).map(|(_, value)| *value))
    }

    pub async fn school(&self, school: Uuid) -> Release {
        let context = EvaluationContext::default()
            .with_targeting_key(school.to_string())
            .with_custom_field("schoolId", school.to_string());
        self.ask(SCHOOL_FLAG, context).await
    }

    /// A lesson, or the offer of one, by the teacher membership that hosts it (FR-002, FR-004).
    pub async fn lesson(&self, school: Uuid, host_membership: Uuid) -> Release {
        let by_school = self.school(school).await;
        if by_school == Release::Off {
            return by_school;
        }
        let context = EvaluationContext::default()
            .with_targeting_key(host_membership.to_string())
            .with_custom_field("schoolId", school.to_string())
            .with_custom_field("teacherId", host_membership.to_string());
        match self.ask(TEACHER_FLAG, context).await {
            Release::On => by_school,
            other => other,
        }
    }

    async fn ask(&self, flag: &str, context: EvaluationContext) -> Release {
        // The demo never contacts the flag service (FR-012).
        if cfg!(feature = "demo") {
            return Release::On;
        }
        // The cell makes a second caller wait for the first one's build.
        let build = || async {
            let init = self.init.lock().ok().and_then(|mut init| init.take()).ok_or(())?;
            Ok::<Client, ()>(init.await)
        };
        let Ok(client) = self.client.get_or_try_init(build).await else {
            return Release::Unknown;
        };
        match client.get_bool_details(flag, Some(&context), None).await {
            Ok(details) if details.value => Release::On,
            Ok(_) => Release::Off,
            Err(_) => Release::Unknown,
        }
    }
}

/// 055 FR-007: closes the open lessons of the job's school whose release is explicitly off. The
/// caller's sweep then closes their provider rooms. An unknown release closes nothing.
pub async fn withdraw_lessons(job: &Job<'_>, school: Uuid, releases: &Releases) -> Result<(), Refusal> {
    for (lesson, host) in voice_lessons::open_hosts(job).await? {
        if releases.lesson(school, host).await == Release::Off {
            voice_lessons::withdraw(job, lesson).await?;
        }
    }
    Ok(())
}

type Answer = Arc<dyn Fn(&str, &EvaluationContext) -> Option<bool> + Send + Sync>;

struct Fixed {
    metadata: ProviderMetadata,
    answer: Answer,
}

fn unsupported<T>() -> EvaluationResult<ResolutionDetails<T>> {
    Err(EvaluationError::builder().code(EvaluationErrorCode::TypeMismatch).build())
}

#[async_trait]
impl FeatureProvider for Fixed {
    fn metadata(&self) -> &ProviderMetadata {
        &self.metadata
    }

    async fn resolve_bool_value(&self, key: &str, context: &EvaluationContext) -> EvaluationResult<ResolutionDetails<bool>> {
        match (self.answer)(key, context) {
            Some(value) => Ok(ResolutionDetails::builder().value(value).reason(EvaluationReason::Static).build()),
            None => Err(EvaluationError::builder().code(EvaluationErrorCode::FlagNotFound).build()),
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

/// The text of a context field, for providers that answer by id.
pub fn field<'a>(context: &'a EvaluationContext, name: &str) -> Option<&'a str> {
    match context.custom_fields.get(name) {
        Some(open_feature::EvaluationContextFieldValue::String(value)) => Some(value),
        _ => None,
    }
}

#[cfg(all(test, not(feature = "demo")))]
mod tests {
    use super::*;

    fn run<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(future)
    }

    #[test]
    fn a_lesson_needs_both_flags_and_errors_never_read_as_off() {
        let (school, teacher) = (Uuid::from_u128(1), Uuid::from_u128(2));
        for (by_school, by_teacher, expected) in [
            (Some(true), Some(true), Release::On),
            (Some(true), Some(false), Release::Off),
            (Some(false), Some(true), Release::Off),
            (Some(true), None, Release::Unknown),
            (None, Some(true), Release::Unknown),
            (None, Some(false), Release::Off),
        ] {
            let releases = Releases::fixed(move |key, _| if key == SCHOOL_FLAG { by_school } else { by_teacher });
            assert_eq!(run(releases.lesson(school, teacher)), expected);
        }
        assert_eq!(run(NONE.school(school)), Release::Unknown);
    }

    #[test]
    fn a_second_question_waits_for_the_client_to_be_built() {
        let releases = Releases::fixed(|_, _| Some(true));
        let build = releases.init.lock().unwrap().take().unwrap();
        *releases.init.lock().unwrap() = Some(Box::pin(async move {
            tokio::task::yield_now().await;
            build.await
        }));
        let both = run(async { tokio::join!(releases.school(Uuid::nil()), releases.school(Uuid::nil())) });
        assert_eq!(both, (Release::On, Release::On));
    }

    #[test]
    fn overrides_name_each_flag() {
        let releases = Releases::overrides("voice-lessons=on, voice-lessons-teachers=off");
        assert_eq!(run(releases.school(Uuid::nil())), Release::On);
        assert_eq!(run(releases.lesson(Uuid::nil(), Uuid::nil())), Release::Off);
        assert_eq!(run(Releases::overrides("").school(Uuid::nil())), Release::Unknown);
    }

    #[test]
    fn only_the_two_ids_are_sent() {
        let (school, teacher) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let releases = Releases::fixed(move |key, context| {
            let mut fields: Vec<_> = context.custom_fields.keys().map(String::as_str).collect();
            fields.sort_unstable();
            if key == SCHOOL_FLAG {
                assert_eq!(fields, ["schoolId"]);
                assert_eq!(context.targeting_key.as_deref(), Some(school.to_string().as_str()));
            } else {
                assert_eq!(fields, ["schoolId", "teacherId"]);
                assert_eq!(field(context, "teacherId"), Some(teacher.to_string().as_str()));
            }
            Some(true)
        });
        assert_eq!(run(releases.lesson(school, teacher)), Release::On);
    }
}

#[cfg(all(test, feature = "demo"))]
mod demo_tests {
    use super::*;

    #[test]
    fn a_demo_never_asks_the_provider() {
        let releases = Releases::fixed(|_, _| panic!("the demo must not contact the flag service"));
        let run = tokio::runtime::Builder::new_current_thread().build().unwrap();
        assert_eq!(run.block_on(releases.lesson(Uuid::nil(), Uuid::nil())), Release::On);
    }
}
