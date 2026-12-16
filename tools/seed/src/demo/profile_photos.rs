//! Fictional sample portraits (024 FR-009). Demo copies have their own rewritten references.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{Rows, SCHOOL};

pub async fn write(tx: &Transaction<'_>, rows: &Rows) -> crate::Result<()> {
    let director = rows
        .personas
        .iter()
        .find(|(role, _, _)| *role == "director")
        .unwrap()
        .1;
    let teacher = rows.teacher_persona.unwrap();
    let teacher_person = rows
        .staff
        .iter()
        .find(|staff| staff.id == teacher)
        .unwrap()
        .person;
    let student = rows
        .students
        .iter()
        .find(|row| Some(row.id) == rows.student_persona)
        .unwrap();
    for (index, person) in [teacher_person, student.person].into_iter().enumerate() {
        let revision = Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0000_0900 + index as u128);
        tx.execute(
            "INSERT INTO profile_photo_revisions (school_id, person_id, id, present, actor_id, reason)
             VALUES ($1, $2, $3, true, $4, 'demo_sample')",
            &[&SCHOOL, &person, &revision, &director],
        ).await?;
    }
    Ok(())
}
