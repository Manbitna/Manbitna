//! 049 (FR-012): two students and staff in three are insured; the rest show as not insured.

use tokio_postgres::Transaction;

use super::{ANCHOR, Rows, SCHOOL, ts};
use crate::Result;

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let at = ts(ANCHOR - chrono::Duration::days(30), "09:00:00");
    tx.execute(
        "INSERT INTO public.insurance_marks (id, school_id, person_id, insured, set_by, set_at) \
         SELECT app.uuid_v7(), $1, x.person_id, true, $2, $3::text::timestamptz \
           FROM (SELECT person_id, row_number() OVER (ORDER BY person_id) AS n \
                   FROM (SELECT person_id FROM public.students WHERE school_id = $1 \
                         UNION SELECT person_id FROM public.staff WHERE school_id = $1) p) x \
          WHERE x.n % 3 <> 0",
        &[&SCHOOL, &r.director, &at],
    )
    .await?;
    Ok(())
}
