//! Private school portraits (024 FR-001–FR-007).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use db::context::{Actor, Request};
use db::profile_photos::{self as revisions, Change};
use domain::{Action, Role};
use uuid::Uuid;

use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::services::Services;
use crate::{Config, forms::Form, multipart, page, school_host::school_path, web};

const MAX_BYTES: usize = 96 * 1024;
const MAX_DIMENSION: u16 = 384;
const MIME: &str = "image/jpeg";

#[derive(Clone, Copy)]
pub(crate) enum Subject {
    Student(Uuid),
    Staff(Uuid),
    Own(Uuid),
}

impl Subject {
    fn parse(params: &HashMap<String, String>, auth: &Auth) -> Result<Self, Problem> {
        let missing = || auth.problem(ProblemCode::NotFound);
        let id = params
            .get("id")
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(missing)?;
        match params.get("kind").map(String::as_str) {
            Some("student") => Ok(Self::Student(id)),
            Some("staff") => Ok(Self::Staff(id)),
            Some("self") => Ok(Self::Own(id)),
            _ => Err(missing()),
        }
    }

    fn relative_path(self) -> String {
        match self {
            Self::Student(id) => format!("profile-photos/student/{id}"),
            Self::Staff(id) => format!("profile-photos/staff/{id}"),
            Self::Own(id) => format!("profile-photos/self/{id}"),
        }
    }
}

pub(crate) fn photo_path(actor: &Actor, subject: Subject) -> String {
    format!(
        "{}{}",
        page::home_path(&actor.school.slug, actor.role),
        subject.relative_path()
    )
}

pub(crate) async fn photo_url(
    req: &Request<'_>,
    subject: Subject,
    person: Uuid,
) -> db::Result<Option<String>> {
    Ok(photo_url_of(
        &req.actor,
        subject,
        revisions::current(req, person).await?,
    ))
}

pub(crate) fn photo_url_of(
    actor: &Actor,
    subject: Subject,
    revision: Option<Uuid>,
) -> Option<String> {
    revision.map(|revision| format!("{}?revision={revision}", photo_path(actor, subject)))
}

pub(crate) fn eligible_role(role: Role) -> bool {
    matches!(
        role,
        Role::Student | Role::Teacher | Role::Director | Role::Administrator | Role::FinanceOfficer
    )
}

async fn person(req: &Request<'_>, subject: Subject, write: bool) -> db::Result<Option<Uuid>> {
    match subject {
        Subject::Student(_) if write && !page::may(&req.actor, Action::WriteStudents) => Ok(None),
        Subject::Student(id) => match req.actor.role {
            Role::Guardian => Ok(crate::family::load_child(req, id)
                .await?
                .ok()
                .filter(|child| child.record.photo.is_some())
                .map(|child| child.record.person_id)),
            Role::Student => Ok(crate::family::load_own(req)
                .await?
                .filter(|own| own.record.student_id == id)
                .map(|own| own.record.person_id)),
            _ => Ok(crate::students::load(req, id)
                .await?
                .ok()
                .map(|loaded| loaded.record.person_id)),
        },
        Subject::Staff(id) => {
            let Some(row) = db::staff::directory::get(&req.tx, id).await? else {
                return Ok(None);
            };
            let allowed = if write {
                page::may(&req.actor, Action::ManageStaff)
            } else {
                crate::staff::may_on_record(&req.actor, Action::ViewStaffRecord, row.person_id)
            };
            Ok(allowed.then_some(row.person_id))
        }
        Subject::Own(id) => Ok((!write
            && id == req.actor.person_id
            && eligible_role(req.actor.role))
        .then_some(id)),
    }
}

fn object_key(school: Uuid, person: Uuid, revision: Uuid) -> String {
    format!("{school}_{person}_{revision}.jpg")
}

pub(crate) fn invalid(auth: &Auth) -> Problem {
    let mut problem = auth
        .problem(ProblemCode::ValidationFailed)
        .with_page_body("profile-photo-invalid");
    problem
        .errors
        .insert("photo".into(), auth.translator.t("profile-photo-invalid"));
    problem
}

pub(crate) fn decode_json(value: Option<&str>, auth: &Auth) -> Result<Option<Vec<u8>>, Problem> {
    let Some(value) = value else { return Ok(None) };
    if value.len() > MAX_BYTES.div_ceil(3) * 4 {
        return Err(invalid(auth));
    }
    STANDARD
        .decode(value)
        .ok()
        .and_then(|bytes| clean_jpeg(&bytes))
        .map(Some)
        .ok_or_else(|| invalid(auth))
}

/// Card media is optional. Its caller has already checked that this is the pupil's own card.
pub(crate) async fn own_card_photo(
    req: &Request<'_>,
    services: &Services,
) -> db::Result<Option<String>> {
    inline_photo(req, services, req.actor.person_id).await
}

/// A bounded portrait for a response that has already authorised the person's profile.
pub(crate) async fn inline_photo(
    req: &Request<'_>,
    services: &Services,
    person: Uuid,
) -> db::Result<Option<String>> {
    let media = revisions::current_media(req, person).await?;
    Ok(inline_media(&req.actor, services, person, media).await)
}

pub(crate) async fn inline_media(
    actor: &Actor,
    services: &Services,
    person: Uuid,
    media: Option<(Uuid, bool)>,
) -> Option<String> {
    let (revision, sample) = media?;
    read_image(services, actor.school_id, person, revision, sample)
        .await
        .ok()
        .flatten()
        .map(|bytes| STANDARD.encode(bytes))
}

async fn read_image(
    services: &Services,
    school: Uuid,
    person: Uuid,
    revision: Uuid,
    _sample: bool,
) -> Result<Option<Vec<u8>>, crate::services::StoreError> {
    let Some(store) = services.profile_photos.as_ref() else {
        return Ok(None);
    };
    let key = object_key(school, person, revision);
    if let Some(object) = store.get(&key).await? {
        return Ok(Some(object.bytes));
    }
    #[cfg(feature = "demo")]
    if _sample {
        let bytes = sample_photo()
            .ok_or_else(|| crate::services::StoreError("invalid demo portrait".into()))?;
        store.put(&key, bytes.clone(), MIME).await?;
        return Ok(Some(bytes));
    }
    Ok(None)
}

/// Bound the work to one small, baseline still image and remove application data and comments.
pub(crate) fn clean_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() > MAX_BYTES || !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut jpeg = vec![0xff, 0xd8];
    let mut rest = bytes.get(2..)?;
    let mut components = None;
    let (mut quantization, mut huffman) = (false, false);
    loop {
        if rest.first() != Some(&0xff) {
            return None;
        }
        let marker = *rest.get(1)?;
        let length = usize::from(u16::from_be_bytes(rest.get(2..4)?.try_into().ok()?));
        if length < 2 {
            return None;
        }
        let segment = rest.get(..length + 2)?;
        let data = segment.get(4..)?;
        rest = rest.get(length + 2..)?;
        match marker {
            0xe0..=0xef | 0xfe => continue,
            0xc0 if components.is_none() => {
                let height = u16::from_be_bytes(data.get(1..3)?.try_into().ok()?);
                let width = u16::from_be_bytes(data.get(3..5)?.try_into().ok()?);
                let count = usize::from(*data.get(5)?);
                if data.first() != Some(&8)
                    || !(1..=MAX_DIMENSION).contains(&width)
                    || !(1..=MAX_DIMENSION).contains(&height)
                    || !matches!(count, 1 | 3)
                    || data.len() != 6 + 3 * count
                {
                    return None;
                }
                components = Some(count);
            }
            0xdb if !data.is_empty() => quantization = true,
            0xc4 if !data.is_empty() => huffman = true,
            0xdd if data.len() == 2 => {}
            0xda if quantization && huffman => {
                let count = components?;
                if usize::from(*data.first()?) != count
                    || data.len() != 4 + 2 * count
                    || !data.ends_with(&[0, 63, 0])
                {
                    return None;
                }
                // A baseline scan may contain escaped bytes and restart markers. EOI must
                // terminate the whole image so no appended image or metadata survives.
                let mut scan = rest.iter().copied();
                while let Some(byte) = scan.next() {
                    if byte != 0xff {
                        continue;
                    }
                    match scan.next()? {
                        0 | 0xd0..=0xd7 => {}
                        0xd9 if scan.len() == 0 && rest.len() > 2 => {
                            jpeg.extend_from_slice(segment);
                            jpeg.extend_from_slice(rest);
                            return Some(jpeg);
                        }
                        _ => return None,
                    }
                }
                return None;
            }
            _ => return None,
        }
        jpeg.extend_from_slice(segment);
    }
}

pub(crate) fn form(
    headers: &HeaderMap,
    body: &[u8],
    auth: &Auth,
) -> Result<(Form, Option<Vec<u8>>), Problem> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("multipart/form-data"))
    {
        return Ok((Form::parse(body), None));
    }
    if body.len() > MAX_BYTES + 32 * 1024 {
        return Err(invalid(auth));
    }
    let parts = multipart::boundary(content_type)
        .and_then(|boundary| multipart::parse(&boundary, body))
        .ok_or_else(|| invalid(auth))?;
    let mut fields = Vec::new();
    let mut photo = None;
    for part in parts {
        if part.name == "photo" {
            if part.filename.as_deref() == Some("") && part.data.is_empty() {
                continue;
            }
            if photo.is_some() {
                return Err(invalid(auth));
            }
            photo = Some(clean_jpeg(&part.data).ok_or_else(|| invalid(auth))?);
        } else if part.filename.is_none() {
            fields.push((
                part.name,
                String::from_utf8(part.data).map_err(|_| invalid(auth))?,
            ));
        }
    }
    Ok((Form::from_fields(fields), photo))
}

pub(crate) async fn set(
    req: &Request<'_>,
    auth: &Auth,
    services: &Services,
    person: Uuid,
    bytes: Vec<u8>,
    change: Change,
    now_ms: u64,
) -> Result<(), Problem> {
    let store = services
        .profile_photos
        .as_ref()
        .ok_or_else(|| storage_error(auth, "portrait store unavailable"))?;
    let revision = uuid_v7(now_ms);
    revisions::lock(req, person)
        .await
        .map_err(|error| auth.internal(error))?;
    revisions::append(req, person, revision, change)
        .await
        .map_err(|error| auth.internal(error))?;
    let key = object_key(req.actor.school_id, person, revision);
    store
        .put(&key, bytes, MIME)
        .await
        .map_err(|error| storage_error(auth, error))
}

fn storage_error(auth: &Auth, cause: impl std::fmt::Display) -> Problem {
    let mut problem = auth
        .problem(ProblemCode::ProfilePhotoUnavailable)
        .with_cause(cause);
    problem.errors.insert(
        "photo".into(),
        auth.translator.t("profile-photo-unavailable"),
    );
    problem
}

pub(crate) fn web_routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/profile-photos/{kind}/{id}",
            get(read).post(save_form),
        )
        .layer(DefaultBodyLimit::max(MAX_BYTES + 32 * 1024))
}

pub(crate) fn api_routes() -> Router<Config> {
    Router::new()
        .route(
            "/api/v1/m/{membershipId}/profile-photos/{kind}/{id}",
            get(read).put(put).delete(delete),
        )
        .layer(DefaultBodyLimit::max(MAX_BYTES.div_ceil(3) * 4 + 1024))
}

async fn read(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let subject = Subject::parse(&params, &auth)?;
    let missing = || auth.problem(ProblemCode::NotFound);
    let revision = query
        .get("revision")
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(missing)?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let req = auth.begin(&mut conn).await?;
    let id = person(&req, subject, false)
        .await
        .map_err(|error| auth.internal(error))?
        .ok_or_else(missing)?;
    let Some((current, sample)) = revisions::current_media(&req, id)
        .await
        .map_err(|error| auth.internal(error))?
    else {
        return Err(missing());
    };
    if current != revision {
        return Err(missing());
    }
    let school = req.actor.school_id;
    req.commit().await.map_err(|error| auth.internal(error))?;
    drop(conn);
    let bytes = read_image(&services, school, id, revision, sample)
        .await
        .map_err(|error| storage_error(&auth, error))?
        .ok_or_else(missing)?;
    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(MIME));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    Ok(response)
}

async fn update(
    auth: &Auth,
    db: &Db,
    services: &Services,
    subject: Subject,
    photo: Option<Vec<u8>>,
    now_ms: u64,
) -> Result<Actor, Problem> {
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let req = auth.begin(&mut conn).await?;
    let id = person(&req, subject, true)
        .await
        .map_err(|error| auth.internal(error))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if let Some(photo) = photo {
        set(
            &req,
            auth,
            services,
            id,
            photo,
            Change::ProfileUpdate,
            now_ms,
        )
        .await?;
    } else {
        revisions::lock(&req, id)
            .await
            .map_err(|error| auth.internal(error))?;
        if revisions::current(&req, id)
            .await
            .map_err(|error| auth.internal(error))?
            .is_some()
        {
            revisions::append(&req, id, uuid_v7(now_ms), Change::ProfileRemove)
                .await
                .map_err(|error| auth.internal(error))?;
        }
    }
    let actor = req.actor.clone();
    req.commit().await.map_err(|error| auth.internal(error))?;
    Ok(actor)
}

async fn save_form(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let subject = Subject::parse(&params, &auth)?;
    let (form, photo) = form(&headers, &body, &auth)?;
    let photo = match (form.get("remove"), photo) {
        (Some("1"), None) => None,
        (None, Some(photo)) => Some(photo),
        _ => return Err(invalid(&auth)),
    };
    let actor = update(&auth, &db, &services, subject, photo, (config.now_ms)()).await?;
    let path = match subject {
        Subject::Student(id) => format!("students/{id}"),
        Subject::Staff(id) => format!("office/staff/{id}"),
        Subject::Own(_) => return Err(auth.problem(ProblemCode::NotFound)),
    };
    Ok(web::see_other(&school_path(
        &actor.school.slug,
        format_args!("/{}/{path}", actor.role.as_str()),
    )))
}

async fn put(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, Problem> {
    let subject = Subject::parse(&params, &auth)?;
    let photo = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        Some(MIME) => clean_jpeg(&body),
        Some("application/json" | "application/json; charset=utf-8") => {
            #[derive(serde::Deserialize)]
            struct Input {
                photo: String,
            }
            let input: Input = serde_json::from_slice(&body).map_err(|_| invalid(&auth))?;
            decode_json(Some(&input.photo), &auth)?
        }
        _ => None,
    }
    .ok_or_else(|| invalid(&auth))?;
    update(
        &auth,
        &db,
        &services,
        subject,
        Some(photo),
        (config.now_ms)(),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<StatusCode, Problem> {
    update(
        &auth,
        &db,
        &services,
        Subject::parse(&params, &auth)?,
        None,
        (config.now_ms)(),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(any(test, feature = "demo"))]
fn sample_photo() -> Option<Vec<u8>> {
    clean_jpeg(include_bytes!(
        "../../../tools/seed/src/demo/profile_portrait.jpg"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_application_metadata_and_rejects_trailing_data() {
        let sample = sample_photo().unwrap();
        let mut with_metadata = sample[..2].to_vec();
        with_metadata.extend_from_slice(b"\xff\xe1\x00\x06GPS!");
        with_metadata.extend_from_slice(&sample[2..]);
        assert_eq!(clean_jpeg(&with_metadata), Some(sample.clone()));
        with_metadata.extend_from_slice(b"GPS!");
        assert_eq!(clean_jpeg(&with_metadata), None);
        assert_eq!(clean_jpeg(b"GIF89a"), None);
        assert_eq!(clean_jpeg(&sample[..sample.len() - 3]), None);
    }

    #[test]
    fn rejects_a_jpeg_with_an_oversized_frame() {
        let mut sample = sample_photo().unwrap();
        let sof = sample
            .windows(2)
            .position(|bytes| bytes == [0xff, 0xc0])
            .unwrap();
        sample[sof + 5..sof + 7].copy_from_slice(&1024_u16.to_be_bytes());
        assert_eq!(clean_jpeg(&sample), None);
    }
}
