//! The unread count of the phone bar's الرسائل tab (033 US7, FR-016): announcements plus chat, never
//! suggestions. The bar asks for it once it is on screen, so desktop pages and the API pay nothing.

use axum::extract::Extension;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use db::inbox::NoticeView;

use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::web::no_store;
use crate::Config;

pub(super) fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/messages/badge", get(show))
}

async fn show(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let notices = db::inbox::list_notices(&req, NoticeView::Received, None, None, 1).await.map_err(|e| auth.internal(format!("{e:?}")))?;
    let rooms = db::conversations::rooms::unread_total(&req).await.map_err(|e| auth.internal(format!("{e:?}")))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;

    let count = u32::try_from(notices.unread_count + rooms).unwrap_or(u32::MAX);
    let body = if count == 0 {
        String::new()
    } else {
        let text = crate::ui::badge_text(count);
        format!(
            r#"<span class="badge" aria-hidden="true">{text}</span><span class="visually-hidden">{text} {}</span>"#,
            tr.t("behaviour-feed-summary-unread")
        )
    };
    Ok(no_store(Html(body).into_response()))
}
