//! The equipment of the demo school (feature 021): pupil tables, computers and boards in the rooms,
//! spares with no room, one computer to repair and one retired table, each with its history.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Item {
    pub id: Uuid,
    /// The ids of the "added" and "retired" history entries.
    events: (Uuid, Uuid),
    pub number: i32,
    pub kind: &'static str,
    pub room: Option<(Uuid, &'static str)>,
    pub needs_repair: bool,
    pub note: Option<&'static str>,
    /// The reason, when it is retired.
    pub retired: Option<&'static str>,
}

pub fn build(r: &Rows, ids: &mut Ids) -> Vec<Item> {
    let room = |i: usize| Some(r.rooms[i]);
    // (how many, type, room, note), numbered from 1 in this order.
    let batches = [
        (10, "طاولة", room(0), None),
        (10, "طاولة", room(1), None),
        (10, "طاولة", room(2), None),
        (1, "سبورة", room(0), None),
        (1, "سبورة", room(1), None),
        (1, "سبورة", room(2), None),
        (5, "حاسوب", room(5), None),
        (1, "جهاز عرض", room(3), Some("مع كابل التوصيل")),
        (2, "طاولة", None, Some("احتياط في المخزن")),
    ];
    let mut items = Vec::new();
    for (count, kind, place, note) in batches {
        for _ in 0..count {
            let number = i32::try_from(items.len()).unwrap_or_default() + 1;
            let (id, events) = (ids.id(), (ids.id(), ids.id()));
            items.push(Item {
                id,
                events,
                number,
                kind,
                room: place,
                needs_repair: false,
                note,
                retired: None,
            });
        }
    }
    items[34].needs_repair = true;
    items[34].note = Some("الشاشة لا تعمل");
    items[9].retired = Some("انكسرت إحدى أرجلها");
    items
}

/// Written as the owner, in the template's transaction.
pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let account = r
        .memberships
        .iter()
        .find(|m| m.id == r.director)
        .and_then(|m| m.account);
    let added = ts(ANCHOR - chrono::Duration::days(80), "09:15:00");
    let retired = ts(ANCHOR - chrono::Duration::days(12), "14:00:00");
    for i in &r.inventory {
        let room = i.room.map(|room| room.0);
        let retired_at = i.retired.map(|_| retired.clone());
        tx.execute(
            "INSERT INTO public.inventory_items (id, school_id, number, kind, room_id, needs_repair, note, retired_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::timestamptz)",
            &[&i.id, &SCHOOL, &i.number, &i.kind, &room, &i.needs_repair, &i.note, &retired_at],
        )
        .await?;
        let name = i.room.map(|room| room.1);
        tx.execute(
            "INSERT INTO public.audit_events (id, school_id, occurred_at, actor_kind, actor_account_id, actor_membership_id, \
                 action, entity_type, entity_id, changes, request_id) \
             VALUES ($1, $2, $3::text::timestamptz, 'user', $4, $5, 'inventory_item.created', 'inventory_item', $6, \
                 jsonb_build_object('item_number', jsonb_build_array(NULL, $7::int), 'type', jsonb_build_array(NULL, $8::text), \
                     'room', jsonb_build_array(NULL, $9::text), 'needs_repair', jsonb_build_array(NULL, $10::bool), \
                     'note', jsonb_build_array(NULL, $11::text)), $1)",
            &[&i.events.0, &SCHOOL, &added, &account, &r.director, &i.id, &i.number, &i.kind, &name, &i.needs_repair, &i.note],
        )
        .await?;
        if let Some(reason) = i.retired {
            tx.execute(
                "INSERT INTO public.audit_events (id, school_id, occurred_at, actor_kind, actor_account_id, actor_membership_id, \
                     action, entity_type, entity_id, reason, request_id) \
                 VALUES ($1, $2, $3::text::timestamptz, 'user', $4, $5, 'inventory_item.retired', 'inventory_item', $6, $7, $1)",
                &[&i.events.1, &SCHOOL, &retired, &account, &r.director, &i.id, &reason],
            )
            .await?;
        }
    }
    Ok(())
}
