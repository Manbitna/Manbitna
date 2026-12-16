//! Reading the staff directory (feature 003 T041; FR-004). A directory row carries the person's
//! names, the stint's kind, title and dates, the person's active system roles (001 `memberships`)
//! and, for a list, the groups the staff member teaches today (`teaching_assignments`).
//!
//! **No query in this module selects a phone number** (FR-005): lists and records never join
//! `contact_numbers`. The number is read in `contact.rs`, through `app.reveal_contact_number`.

use std::collections::HashMap;

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// A group a staff member is assigned to (a reference: id and label).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRef {
    pub id: Uuid,
    pub label: String,
}

/// One stint of one person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffRow {
    pub id: Uuid,
    pub person_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// `regular`, `occasional` or `external`.
    pub kind: String,
    pub title: Option<String>,
    pub starts_on: NaiveDate,
    /// Exclusive: the first day the stint does not cover.
    pub ends_on: Option<NaiveDate>,
    pub ended_reason: Option<String>,
    /// The person has a membership with an account (they can sign in).
    pub has_account: bool,
    /// The person's active roles in this school, sorted.
    pub roles: Vec<String>,
    pub teaching: bool,
}

impl StaffRow {
    /// The name to show: Arabic first, then Latin.
    pub fn name(&self) -> String {
        self.name_ar
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .or(self.name_latin.as_deref())
            .unwrap_or_default()
            .to_string()
    }

    /// Whether the stint covers `on` (half-open).
    pub fn active_on(&self, on: NaiveDate) -> bool {
        domain::staff::active_on(self.starts_on, self.ends_on, on)
    }
}

/// A teaching assignment of a staff member (data-model.md `Teaching assignment`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub staff_id: Uuid,
    pub staff_name: String,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub ended_reason: Option<String>,
}

/// The two complementary office directories (018 FR-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Directory {
    Teachers,
    Employees,
}

impl Directory {
    pub const ALL: [Self; 2] = [Self::Teachers, Self::Employees];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Teachers => "teachers",
            Self::Employees => "employees",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|directory| directory.as_str() == raw)
    }

    pub fn teaching(self) -> bool {
        self == Self::Teachers
    }
}

// The same predicate drives listing, counts and record navigation. A historical teaching
// assignment belongs to its original stint, even after it ends.
pub(crate) const TEACHING: &str = "s.teaching OR EXISTS (SELECT 1 FROM teaching_assignments a \
    WHERE a.school_id = s.school_id AND a.staff_id = s.id) OR EXISTS (SELECT 1 FROM memberships m \
    WHERE m.school_id = s.school_id AND m.person_id = s.person_id AND m.role = 'teacher' AND m.status = 'active')";

/// What a directory list asks for.
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// What was typed in the search box (normalised here, Arabic without diacritics).
    pub q: Option<String>,
    /// `regular`, `occasional` or `external`.
    pub kind: Option<String>,
    /// Only stints active on this date.
    pub active_on: Option<NaiveDate>,
    pub directory: Option<Directory>,
    pub limit: i64,
    pub offset: i64,
}

/// The columns of a [`StaffRow`], over `staff s` joined to `persons p`. No contact data.
const COLUMNS: &str = "s.id, s.person_id, p.name_ar, p.name_latin, s.kind::text, s.title, s.starts_on, s.ends_on, s.ended_reason, \
    EXISTS (SELECT 1 FROM memberships m WHERE m.school_id = s.school_id AND m.person_id = s.person_id \
             AND m.account_id IS NOT NULL AND m.status = 'active'), \
    ARRAY (SELECT m.role::text FROM memberships m WHERE m.school_id = s.school_id AND m.person_id = s.person_id \
            AND m.status = 'active' ORDER BY m.role::text)";

fn from_row(r: &tokio_postgres::Row) -> Result<StaffRow> {
    Ok(StaffRow {
        id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        name_ar: r.try_get(2)?,
        name_latin: r.try_get(3)?,
        kind: r.try_get(4)?,
        title: r.try_get(5)?,
        starts_on: r.try_get(6)?,
        ends_on: r.try_get(7)?,
        ended_reason: r.try_get(8)?,
        has_account: r.try_get(9)?,
        roles: r.try_get(10)?,
        teaching: r.try_get(11)?,
    })
}

/// The directory: current and future stints first, then ended ones, each by name. `today` is the
/// school-local date that decides "ended".
pub async fn list(
    tx: &impl GenericClient,
    query: &Query,
    today: NaiveDate,
) -> Result<Vec<StaffRow>> {
    let pattern = query.q.as_deref().and_then(crate::persons::search_pattern);
    let kind = query.kind.as_deref();
    let teaching = query.directory.map(Directory::teaching);
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS}, ({TEACHING}) FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                  WHERE ($1::text IS NULL OR p.name_search ILIKE $1) \
                    AND ($2::text IS NULL OR s.kind = $2::text::staff_kind) \
                    AND ($3::date IS NULL OR (s.starts_on <= $3 AND (s.ends_on IS NULL OR $3 < s.ends_on))) \
                    AND ($7::boolean IS NULL OR ({TEACHING}) = $7) \
                  ORDER BY (s.ends_on IS NOT NULL AND s.ends_on <= $4), p.name_search, s.starts_on, s.id \
                  LIMIT $5 OFFSET $6"
            ),
            &[
                (&pattern, Type::TEXT),
                (&kind, Type::TEXT),
                (&query.active_on, Type::DATE),
                (&today, Type::DATE),
                (&query.limit, Type::INT8),
                (&query.offset, Type::INT8),
                (&teaching, Type::BOOL),
            ],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// One staff record of the school.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<StaffRow>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS}, ({TEACHING}) FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// The stint of a person that is active on `on`, or else their latest one: the record a teacher
/// sees as their own.
pub async fn of_person(
    tx: &impl GenericClient,
    person_id: Uuid,
    on: NaiveDate,
) -> Result<Option<StaffRow>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS}, ({TEACHING}) FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                  WHERE s.person_id = $1 \
                  ORDER BY (s.starts_on <= $2 AND (s.ends_on IS NULL OR $2 < s.ends_on)) DESC, s.starts_on DESC LIMIT 1"
            ),
            &[(&person_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// The groups each of `staff_ids` is assigned to on `on` (assignments current that day).
pub async fn current_groups(
    tx: &impl GenericClient,
    staff_ids: &[Uuid],
    on: NaiveDate,
) -> Result<HashMap<Uuid, Vec<GroupRef>>> {
    let mut map: HashMap<Uuid, Vec<GroupRef>> = HashMap::new();
    if staff_ids.is_empty() {
        return Ok(map);
    }
    let rows = tx
        .query_typed(
            "SELECT a.staff_id, g.id, g.label FROM teaching_assignments a \
               JOIN groups g ON g.school_id = a.school_id AND g.id = a.group_id \
              WHERE a.staff_id = ANY ($1) AND a.starts_on <= $2 AND (a.ends_on IS NULL OR $2 < a.ends_on) \
              ORDER BY g.label, g.id",
            &[(&staff_ids, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in &rows {
        map.entry(r.try_get(0)?).or_default().push(GroupRef {
            id: r.try_get(1)?,
            label: r.try_get(2)?,
        });
    }
    Ok(map)
}

/// Every teaching assignment of a staff member, newest first, with the group's label.
pub async fn assignments(tx: &impl GenericClient, staff_id: Uuid) -> Result<Vec<Assignment>> {
    let rows = tx
        .query_typed(
            "SELECT a.id, a.group_id, g.label, a.staff_id, p.name_ar, p.name_latin, a.starts_on, a.ends_on, a.ended_reason \
               FROM teaching_assignments a \
               JOIN groups g ON g.school_id = a.school_id AND g.id = a.group_id \
               JOIN staff s ON s.school_id = a.school_id AND s.id = a.staff_id \
               JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE a.staff_id = $1 ORDER BY a.starts_on DESC, g.label, a.id",
            &[(&staff_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let name_ar: Option<String> = r.try_get(4)?;
            let name_latin: Option<String> = r.try_get(5)?;
            Ok(Assignment {
                id: r.try_get(0)?,
                group_id: r.try_get(1)?,
                group_label: r.try_get(2)?,
                staff_id: r.try_get(3)?,
                staff_name: name_ar
                    .filter(|n| !n.trim().is_empty())
                    .or(name_latin)
                    .unwrap_or_default(),
                starts_on: r.try_get(6)?,
                ends_on: r.try_get(7)?,
                ended_reason: r.try_get(8)?,
            })
        })
        .collect()
}
