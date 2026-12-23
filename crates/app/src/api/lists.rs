//! The lists of the web as rows for the apps (046, openapi `ListRows`): the same handlers, so the same
//! permissions, views, filters and pages. `web::listing::fragment` answers rows instead of HTML.

use axum::Router;
use axum::extract::Request;
use axum::http::HeaderValue;
use axum::middleware::{Next, from_fn};
use axum::response::Response;
use axum::routing::get;

use crate::Config;
use crate::web::{self, listing};

pub fn routes() -> Router<Config> {
    let l = "/api/v1/m/{membershipId}/lists";
    Router::new()
        .route(&format!("{l}/audit"), get(web::admin::audit::page))
        .route(&format!("{l}/imports"), get(web::students::import::index))
        .route(&format!("{l}/notices"), get(web::inbox::list))
        .route(&format!("{l}/threads"), get(web::inbox::threads::list))
        .route(&format!("{l}/notifications"), get(web::notification_center::show))
        .route(&format!("{l}/behaviour-notes"), get(web::behaviour::feed))
        .route(&format!("{l}/my-absences"), get(web::teacher::attendance::absences::list))
        .route(&format!("{l}/my-attendance"), get(web::family::attendance::my_attendance))
        .route(&format!("{l}/children/{{studentId}}/attendance"), get(web::family::attendance::child_attendance))
        .route(&format!("{l}/sessions/{{sessionId}}/cover"), get(web::office::attendance::cover::history))
        .route(&format!("{l}/students/{{student_id}}/lessons"), get(web::progress::staff_page))
        .route(&format!("{l}/students/{{student_id}}/absences"), get(web::progress::staff_absences))
        .layer(from_fn(as_rows))
}

async fn as_rows(mut request: Request, next: Next) -> Response {
    for name in [listing::ROWS, "hx-request"] {
        request.headers_mut().insert(name, HeaderValue::from_static("1"));
    }
    next.run(request).await
}
