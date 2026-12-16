//! Global search (012 FR-016, FR-054): the three searches that already exist, each only when the role
//! may run it, so it never returns anyone the viewer could not already find. The web rail box
//! (`web::search`) and the apps' `GET /api/v1/m/{membershipId}/search` both call [`run`] and only
//! shape its answer.
//!
//! - students (`ListStudents`, through [`crate::students::directory`]: a teacher is not offered the
//!   search, a finance officer sees no guardians, numbers only with `contact_visibility`);
//! - guardians (`SearchGuardians`, through [`crate::students::guardian_directory`]);
//! - staff (`ViewStaffDirectory`, by name only; the directory never reads a number).

use db::context::Request;
use domain::{Action, Role};
use uuid::Uuid;

use crate::page::may;

/// People listed per kind (research R10).
pub const PER_KIND: i64 = 5;
/// Shorter queries list nothing.
pub const MIN_CHARS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Students,
    Guardians,
    Staff(db::staff::Directory),
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Students => "students",
            Kind::Guardians => "guardians",
            Kind::Staff(d) => d.as_str(),
        }
    }
}

/// What a hit shows under its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    SchoolNumber(String),
    /// E.164, only where the viewer may already see numbers.
    Phone(Option<String>),
    /// A staff member's job title, or their kind (`regular`, `occasional`, `external`) without one.
    Title(Option<String>, String),
}

#[derive(Clone, Debug)]
pub struct Found {
    pub id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub detail: Detail,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub kind: Kind,
    /// At most [`PER_KIND`].
    pub hits: Vec<Found>,
    /// More people match than `hits` shows.
    pub has_more: bool,
}

/// Whether the role may search anything, so a client shows its search box (FR-014, FR-016).
pub fn offered(actor: &db::context::Actor) -> bool {
    (may(actor, Action::ListStudents) && actor.role != Role::Teacher)
        || may(actor, Action::SearchGuardians)
        || may(actor, Action::ViewStaffDirectory)
}

/// The groups for `q`, in the order students, guardians, teachers, employees. A kind the role may not
/// search is absent; a query under [`MIN_CHARS`] gives none.
pub async fn run(req: &Request<'_>, q: &str) -> db::Result<Vec<Group>> {
    let mut groups = Vec::new();
    if q.chars().count() < MIN_CHARS {
        return Ok(groups);
    }
    let actor = &req.actor;
    if actor.role != Role::Teacher
        && let Some(page) = crate::students::directory(
            req,
            &crate::students::DirectoryQuery {
                q: q.to_string(),
                statuses: Vec::new(),
                attention: None,
                cursor: None,
                limit: Some(PER_KIND),
            },
        )
        .await?
    {
        groups.push(Group {
            kind: Kind::Students,
            has_more: page.next.is_some() || page.hits.len() > PER_KIND as usize,
            hits: page
                .hits
                .into_iter()
                .take(PER_KIND as usize)
                .map(|h| Found {
                    id: h.student_id,
                    name_ar: h.name_ar,
                    name_latin: h.name_latin,
                    detail: Detail::SchoolNumber(h.school_number),
                })
                .collect(),
        });
    }
    if let Some(page) = crate::students::guardian_directory(req, q, None, Some(PER_KIND)).await? {
        groups.push(Group {
            kind: Kind::Guardians,
            has_more: page.next.is_some() || page.hits.len() > PER_KIND as usize,
            hits: page
                .hits
                .into_iter()
                .take(PER_KIND as usize)
                .map(|h| Found {
                    id: h.guardian_id,
                    name_ar: h.name_ar,
                    name_latin: h.name_latin,
                    detail: Detail::Phone(h.number.map(|n| n.number_e164)),
                })
                .collect(),
        });
    }
    if may(actor, Action::ViewStaffDirectory) {
        for directory in db::staff::Directory::ALL {
            // One more than shown, to know whether "view all" has more to open.
            let mut rows = db::staff::directory::list(
                &req.tx,
                &db::staff::Query {
                    q: Some(q.to_string()),
                    kind: None,
                    active_on: None,
                    directory: Some(directory),
                    limit: PER_KIND + 1,
                    offset: 0,
                },
                actor.school.today,
            )
            .await?;
            let has_more = rows.len() > PER_KIND as usize;
            rows.truncate(PER_KIND as usize);
            groups.push(Group {
                kind: Kind::Staff(directory),
                has_more,
                hits: rows
                    .into_iter()
                    .map(|r| Found {
                        id: r.id,
                        name_ar: r.name_ar,
                        name_latin: r.name_latin,
                        detail: Detail::Title(r.title, r.kind),
                    })
                    .collect(),
            });
        }
    }
    Ok(groups)
}
