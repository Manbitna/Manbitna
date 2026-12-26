//! One past access by platform support (feature 053 FR-008), so the director's list of accesses has
//! something to show. The account is fictional and no platform operator: nothing signs in with it.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, ID_BASE, Rows, SCHOOL, ts};
use crate::Result;

const fn id(n: u128) -> Uuid {
    Uuid::from_u128(ID_BASE | (0x0530_0000 + n))
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let (account, person, membership, access) = (id(1), id(2), id(3), id(4));
    let opened = ts(ANCHOR - chrono::Duration::days(12), "08:05:00");
    let ended = ts(ANCHOR - chrono::Duration::days(12), "08:40:00");
    // The account outlives a template rewrite, which erases the school's rows only.
    tx.execute(
        "INSERT INTO public.accounts (id, email) VALUES ($1, 'support@demo.manbitna.invalid') ON CONFLICT (id) DO NOTHING",
        &[&account],
    )
    .await?;
    // As `app.open_operator_access` writes "Manbitna support": archived, so no list shows it.
    tx.execute(
        "INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, archived_at) \
         VALUES ($1, $2, 'دعم منبتنا', 'Manbitna support', 'دعم منبتنا manbitna support', $3::text::timestamptz)",
        &[&person, &SCHOOL, &opened],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.memberships (id, school_id, person_id, role, status, starts_on) \
         VALUES ($1, $2, $3, 'support', 'active', $4)",
        &[&membership, &SCHOOL, &person, &(ANCHOR - chrono::Duration::days(12))],
    )
    .await?;
    tx.execute(
        "INSERT INTO public.operator_accesses \
             (id, school_id, operator_account_id, membership_id, level, reason, opened_at, ended_at, ended_by_membership_id) \
         VALUES ($1, $2, $3, $4, 'read', 'التحقّق من خطأ في كشف الغيابات', $5::text::timestamptz, $6::text::timestamptz, $7)",
        &[&access, &SCHOOL, &account, &membership, &opened, &ended, &r.director],
    )
    .await?;
    // The trail a real access leaves. A copy also takes the accounts its audit events name, which is
    // how the operator's account reaches each copy.
    for (n, action, at) in [(5, "support.opened", &opened), (6, "support.ended", &ended)] {
        tx.execute(
            "INSERT INTO public.audit_events (id, school_id, occurred_at, actor_kind, actor_account_id, action, \
                                              entity_type, entity_id, reason, operator_access_id, request_id) \
             VALUES ($1, $2, $3::text::timestamptz, 'operator', $4, $5, 'operator_access', $6, \
                     'التحقّق من خطأ في كشف الغيابات', $6, $1)",
            &[&id(n), &SCHOOL, at, &account, &action, &access],
        )
        .await?;
    }
    Ok(())
}
