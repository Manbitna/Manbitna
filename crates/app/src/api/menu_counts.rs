//! `GET /api/v1/m/{membershipId}/menu/counts` (051; `specs/051-simpler-navigation/contracts/openapi.yaml`): the
//! figures of `web::menu_counts` for the apps.

use axum::Router;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use serde_json::{Map, Value, json};

use crate::Config;
use crate::api::reply;
use crate::auth::Auth;
use crate::http::{Db, Problem};

pub fn routes() -> Router<Config> {
    Router::new().route("/api/v1/m/{membershipId}/menu/counts", get(show))
}

async fn show(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let f = crate::web::menu_counts::figures(&req, &config).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let mut out = Map::new();
    out.insert("messages".into(), json!(f.announcements + f.chat));
    if let Some(n) = f.notifications {
        out.insert("notifications".into(), json!(n));
    }
    if let Some(t) = f.today {
        out.insert("today".into(), json!({ "lateRegisters": t.late_registers, "absentToCall": t.absent_to_call, "uncovered": t.uncovered }));
    }
    if let Some(n) = f.behaviour_notes {
        out.insert("behaviourNotes".into(), json!(n));
    }
    if let Some(n) = f.sheets {
        out.insert("sheets".into(), json!(n));
    }
    if let Some(n) = f.my_registers {
        out.insert("myRegisters".into(), json!(n));
    }
    Ok(reply(StatusCode::OK, &Value::Object(out)))
}
