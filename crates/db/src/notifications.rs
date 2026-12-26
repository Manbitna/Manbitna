//! Membership-scoped optional notification preferences (037 FR-002).

use domain::notifications::Category;
use tokio_postgres::types::Type;

use crate::context::Request;
use crate::inbox::Refusal;

/// Returns saved values only; missing categories use the domain default.
pub async fn preferences(req: &Request<'_>) -> Result<Vec<(Category, bool)>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT category, enabled FROM notification_preferences \
         WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()",
            &[],
        )
        .await?;
    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let code: String = row.get(0);
        let category = Category::parse(&code).ok_or(Refusal::Invalid)?;
        result.push((category, row.get(1)));
    }
    Ok(result)
}

/// A caller may change only its current membership's optional categories.
pub async fn set_preference(
    req: &Request<'_>,
    category: Category,
    enabled: bool,
) -> Result<(), Refusal> {
    if category.mandatory() {
        return Err(Refusal::Invalid);
    }
    req.tx
        .execute_typed(
            "INSERT INTO notification_preferences (school_id, membership_id, category, enabled) \
         VALUES (app.current_school_id(), app.current_membership_id(), $1, $2) \
         ON CONFLICT (school_id, membership_id, category) DO UPDATE \
         SET enabled = EXCLUDED.enabled, updated_at = now()",
            &[(&category.code(), Type::TEXT), (&enabled, Type::BOOL)],
        )
        .await?;
    Ok(())
}

/// Saved email switches only; a missing category is off (050 FR-004).
pub async fn email_preferences(req: &Request<'_>) -> Result<Vec<(Category, bool)>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT category, enabled FROM notification_email_preferences \
             WHERE school_id = app.current_school_id() AND membership_id = app.current_membership_id()",
            &[],
        )
        .await?;
    rows.iter()
        .map(|row| Ok((Category::parse(row.get(0)).ok_or(Refusal::Invalid)?, row.get(1))))
        .collect()
}

/// Every category can be switched, the mandatory push ones included (050 FR-004).
pub async fn set_email_preference(req: &Request<'_>, category: Category, enabled: bool) -> Result<(), Refusal> {
    req.tx
        .execute_typed(
            "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled) \
             VALUES (app.current_school_id(), app.current_membership_id(), $1, $2) \
             ON CONFLICT (school_id, membership_id, category) DO UPDATE \
             SET enabled = EXCLUDED.enabled, updated_at = now()",
            &[(&category.code(), Type::TEXT), (&enabled, Type::BOOL)],
        )
        .await?;
    Ok(())
}
