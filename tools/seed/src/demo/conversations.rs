//! Demo school conversations seed (feature 031, FR-001–FR-011).
//! Fictional Arabic data only; populates every 031 tenant table so `demo_template` coverage passes
//! with zero pending delivery rows.

use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, ts};
use crate::Result;

pub struct Data {
    pub discussion_id: Uuid,
    pub team_room_id: Uuid,
    pub guardians_room_id: Uuid,
    pub seg_all_staff_id: Uuid,
    pub seg_guardians_id: Uuid,
    pub q1_id: Uuid,
    pub a1_id: Uuid,
    pub msg1_id: Uuid,
    pub msg2_id: Uuid,
    pub poll_id: Uuid,
    pub poll_opt1_id: Uuid,
    pub poll_opt2_id: Uuid,
    pub guard_msg_id: Uuid,
    pub report_id: Uuid,
    pub mod_event_id: Uuid,
    pub outbox_id: Uuid,
    pub receipt_client_id: Uuid,
    pub direct_staff_id: Uuid,
    pub direct_guardian_id: Uuid,
    pub dm1_id: Uuid,
    pub dm2_id: Uuid,
    pub dm3_id: Uuid,
    pub dm_report_id: Uuid,
    pub review_id: Uuid,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            discussion_id: Uuid::nil(),
            team_room_id: Uuid::nil(),
            guardians_room_id: Uuid::nil(),
            seg_all_staff_id: Uuid::nil(),
            seg_guardians_id: Uuid::nil(),
            q1_id: Uuid::nil(),
            a1_id: Uuid::nil(),
            msg1_id: Uuid::nil(),
            msg2_id: Uuid::nil(),
            poll_id: Uuid::nil(),
            poll_opt1_id: Uuid::nil(),
            poll_opt2_id: Uuid::nil(),
            guard_msg_id: Uuid::nil(),
            report_id: Uuid::nil(),
            mod_event_id: Uuid::nil(),
            outbox_id: Uuid::nil(),
            receipt_client_id: Uuid::nil(),
            direct_staff_id: Uuid::nil(),
            direct_guardian_id: Uuid::nil(),
            dm1_id: Uuid::nil(),
            dm2_id: Uuid::nil(),
            dm3_id: Uuid::nil(),
            dm_report_id: Uuid::nil(),
            review_id: Uuid::nil(),
        }
    }
}

pub fn build(ids: &mut Ids) -> Data {
    Data {
        discussion_id: ids.id(),
        team_room_id: ids.id(),
        guardians_room_id: ids.id(),
        seg_all_staff_id: ids.id(),
        seg_guardians_id: ids.id(),
        q1_id: ids.id(),
        a1_id: ids.id(),
        msg1_id: ids.id(),
        msg2_id: ids.id(),
        poll_id: ids.id(),
        poll_opt1_id: ids.id(),
        poll_opt2_id: ids.id(),
        guard_msg_id: ids.id(),
        report_id: ids.id(),
        mod_event_id: ids.id(),
        outbox_id: ids.id(),
        receipt_client_id: ids.id(),
        direct_staff_id: ids.id(),
        direct_guardian_id: ids.id(),
        dm1_id: ids.id(),
        dm2_id: ids.id(),
        dm3_id: ids.id(),
        dm_report_id: ids.id(),
        review_id: ids.id(),
    }
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let d = &r.conversations;
    let t0 = ts(ANCHOR, "08:30:00");
    let t1 = ts(ANCHOR, "09:04:00");
    let t2 = ts(ANCHOR, "09:12:00");
    let t3 = ts(ANCHOR, "09:20:00");

    // 1. Enable both opt-in features for the demo school so visitors can try every journey.
    tx.execute(
        "INSERT INTO public.conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled, updated_at)
         VALUES ($1, true, true, $2::text::timestamptz)",
        &[&SCHOOL, &t0],
    )
    .await?;

    let teacher_mid = r
        .personas
        .iter()
        .find(|(k, _, _)| *k == "teacher")
        .map(|(_, m, _)| *m)
        .unwrap_or(r.director);
    let guardian_mid = r
        .personas
        .iter()
        .find(|(k, _, _)| *k == "guardian")
        .map(|(_, m, _)| *m);

    // 2. Attach an opt-in discussion to the first seeded general notice.
    let first_notice: Option<Uuid> = tx
        .query_opt(
            "SELECT id FROM public.inbox_notices
             WHERE school_id = $1 AND audience_kind NOT IN ('attendance', 'pupils')
             ORDER BY published_at ASC, id ASC LIMIT 1",
            &[&SCHOOL],
        )
        .await?
        .map(|row| row.get(0));

    if let Some(notice_id) = first_notice {
        tx.execute(
            "UPDATE public.inbox_notices SET discussion_enabled = true WHERE school_id = $1 AND id = $2",
            &[&SCHOOL, &notice_id],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversations (
                id, school_id, kind, notice_id, name, purpose,
                created_by_membership_id, moderator_membership_id, state,
                last_change_pos, last_post_pos, created_at, updated_at
             )
             VALUES ($1, $2, 'notice_discussion', $3, $4, '', $5, $5, 'active', 2, 2,
                     $6::text::timestamptz, $7::text::timestamptz)",
            &[
                &d.discussion_id,
                &SCHOOL,
                &notice_id,
                &"رحلة إلى الحديقة النباتية",
                &r.director,
                &t0,
                &t2,
            ],
        )
        .await?;

        let q1 = "هل تغادر الحافلة عند الثامنة أم هذا وقت التجمّع؟";
        let q1_norm = arabic::normalise(q1);
        let a1 = "الثامنة للتجمّع، وتنطلق الحافلة في الثامنة والربع من الباب الرئيسي.";
        let a1_norm = arabic::normalise(a1);

        tx.execute(
            "INSERT INTO public.conversation_posts (
                id, school_id, conversation_id, post_pos, kind,
                author_membership_id, author_role, author_name_snapshot,
                body, body_norm, created_at
             )
             VALUES ($1, $2, $3, 1, 'question', $4, 'teacher', $5, $6, $7, $8::text::timestamptz)",
            &[&d.q1_id, &SCHOOL, &d.discussion_id, &teacher_mid, &"سلمى مراد", &q1, &q1_norm, &t1],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_posts (
                id, school_id, conversation_id, post_pos, kind,
                author_membership_id, author_role, author_name_snapshot,
                parent_post_id, is_official_answer, body, body_norm, created_at
             )
             VALUES ($1, $2, $3, 2, 'answer', $4, 'director', $5, $6, true, $7, $8, $9::text::timestamptz)",
            &[
                &d.a1_id,
                &SCHOOL,
                &d.discussion_id,
                &r.director,
                &"مدير المدرسة",
                &d.q1_id,
                &a1,
                &a1_norm,
                &t2,
            ],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_votes (
                school_id, conversation_id, post_id, membership_id, vote_kind, active, updated_at
             )
             VALUES ($1, $2, $3, $4, 'useful', true, $5::text::timestamptz)",
            &[&SCHOOL, &d.discussion_id, &d.q1_id, &r.administrator, &t2],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id, recorded_at)
             VALUES ($1, $2, 1, 'post_created', $3, $4::text::timestamptz),
                    ($1, $2, 2, 'post_created', $5, $6::text::timestamptz)",
            &[&SCHOOL, &d.discussion_id, &d.q1_id, &t1, &d.a1_id, &t2],
        )
        .await?;
    }

    // 3. Group room: "فريق الرحلة" (all_staff) with pinned message, quote, like, poll, report, moderation event.
    let m1 = "نلتقي عند الباب الرئيسي قبل وصول التلاميذ.";
    let m1_norm = arabic::normalise(m1);
    let m2 = "سأتولّى توزيع بطاقات أسماء الأفواج عند الباب.";
    let m2_norm = arabic::normalise(m2);
    let poll_q = "متى نلتقي لتوزيع المهام؟";
    let poll_norm = arabic::normalise(poll_q);

    tx.execute(
        "INSERT INTO public.conversations (
            id, school_id, kind, notice_id, name, purpose,
            created_by_membership_id, moderator_membership_id, state,
            last_change_pos, last_post_pos, pinned_post_id, pinned_text, created_at, updated_at
         )
         VALUES ($1, $2, 'group_room', NULL, $3, $4, $5, $5, 'active', 3, 3, $6, $7,
                 $8::text::timestamptz, $9::text::timestamptz)",
        &[
            &d.team_room_id,
            &SCHOOL,
            &"فريق الرحلة",
            &"تنسيق طاقم المدرسة للرحلة المدرسية",
            &r.director,
            &d.msg1_id,
            &m1,
            &t0,
            &t3,
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_segments (
            id, school_id, conversation_id, segment_kind, starts_on, added_by_membership_id, created_at
         )
         VALUES ($1, $2, $3, 'all_staff', $4, $5, $6::text::timestamptz)",
        &[&d.seg_all_staff_id, &SCHOOL, &d.team_room_id, &ANCHOR, &r.director, &t0],
    )
    .await?;

    for mid in [r.director, r.administrator, teacher_mid] {
        tx.execute(
            "INSERT INTO public.conversation_member_windows (
                school_id, conversation_id, membership_id, joined_at, history_from_pos, last_verified_at
             )
             VALUES ($1, $2, $3, $4::text::timestamptz, 0, $4::text::timestamptz)
             ON CONFLICT (school_id, conversation_id, membership_id) DO NOTHING",
            &[&SCHOOL, &d.team_room_id, &mid, &t0],
        )
        .await?;
    }

    tx.execute(
        "INSERT INTO public.conversation_posts (
            id, school_id, conversation_id, post_pos, kind,
            author_membership_id, author_role, author_name_snapshot,
            body, body_norm, created_at
         )
         VALUES ($1, $2, $3, 1, 'message', $4, 'director', $5, $6, $7, $8::text::timestamptz)",
        &[&d.msg1_id, &SCHOOL, &d.team_room_id, &r.director, &"مدير المدرسة", &m1, &m1_norm, &t1],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_posts (
            id, school_id, conversation_id, post_pos, kind,
            author_membership_id, author_role, author_name_snapshot,
            quoted_post_id, body, body_norm, created_at
         )
         VALUES ($1, $2, $3, 2, 'message', $4, 'teacher', $5, $6, $7, $8, $9::text::timestamptz)",
        &[
            &d.msg2_id,
            &SCHOOL,
            &d.team_room_id,
            &teacher_mid,
            &"سلمى مراد",
            &d.msg1_id,
            &m2,
            &m2_norm,
            &t2,
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_posts (
            id, school_id, conversation_id, post_pos, kind,
            author_membership_id, author_role, author_name_snapshot,
            body, body_norm, created_at
         )
         VALUES ($1, $2, $3, 3, 'poll', $4, 'administrator', $5, $6, $7, $8::text::timestamptz)",
        &[
            &d.poll_id,
            &SCHOOL,
            &d.team_room_id,
            &r.administrator,
            &"الإدارة",
            &poll_q,
            &poll_norm,
            &t3,
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_poll_options (id, school_id, post_id, option_index, label)
         VALUES ($1, $2, $3, 0, $4), ($5, $2, $3, 1, $6)",
        &[
            &d.poll_opt1_id,
            &SCHOOL,
            &d.poll_id,
            &"اليوم بعد الدوام",
            &d.poll_opt2_id,
            &"غدًا قبل الحصّة الأولى",
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_votes (
            school_id, conversation_id, post_id, membership_id, vote_kind, poll_option_id, active, updated_at
         )
         VALUES ($1, $2, $3, $4, 'like', NULL, true, $5::text::timestamptz),
                ($1, $2, $6, $4, 'poll', $7, true, $5::text::timestamptz)",
        &[
            &SCHOOL,
            &d.team_room_id,
            &d.msg2_id,
            &r.director,
            &t3,
            &d.poll_id,
            &d.poll_opt1_id,
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id, recorded_at)
         VALUES ($1, $2, 1, 'post_created', $3, $4::text::timestamptz),
                ($1, $2, 2, 'post_created', $5, $6::text::timestamptz),
                ($1, $2, 3, 'post_created', $7, $8::text::timestamptz)",
        &[&SCHOOL, &d.team_room_id, &d.msg1_id, &t1, &d.msg2_id, &t2, &d.poll_id, &t3],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_participation (school_id, conversation_id, membership_id, last_read_pos, muted, updated_at)
         VALUES ($1, $2, $3, 3, false, $4::text::timestamptz)",
        &[&SCHOOL, &d.team_room_id, &r.director, &t3],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_reports (
            id, school_id, conversation_id, post_id, reporter_membership_id, reason, status,
            reviewed_by_membership_id, review_note, created_at, reviewed_at
         )
         VALUES ($1, $2, $3, $4, $5, $6, 'reviewed', $7, $8, $9::text::timestamptz, $9::text::timestamptz)",
        &[
            &d.report_id,
            &SCHOOL,
            &d.team_room_id,
            &d.msg2_id,
            &r.administrator,
            &"التحقق من تنسيق الموعد",
            &r.director,
            &"تمت المراجعة",
            &t3,
        ],
    )
    .await?;

    tx.execute(
        "INSERT INTO public.conversation_moderation_events (
            id, school_id, conversation_id, action, target_post_id, actor_membership_id, reason, recorded_at
         )
         VALUES ($1, $2, $3, 'pin_post', $4, $5, $6, $7::text::timestamptz)",
        &[
            &d.mod_event_id,
            &SCHOOL,
            &d.team_room_id,
            &d.msg1_id,
            &r.director,
            &"تثبيت وقت التجمع",
            &t1,
        ],
    )
    .await?;

    let digest: Vec<u8> = Sha256::digest(b"demo-seed-receipt").to_vec();
    tx.execute(
        "INSERT INTO public.conversation_write_receipts (
            school_id, membership_id, client_id, operation, conversation_id, payload_digest, result_id, result_pos, created_at
         )
         VALUES ($1, $2, $3, 'conversations.create_post', $4, $5, $6, 1, $7::text::timestamptz)",
        &[
            &SCHOOL,
            &r.director,
            &d.receipt_client_id,
            &d.team_room_id,
            &digest,
            &d.msg1_id,
            &t1,
        ],
    )
    .await?;

    // Seed one completed delivery outbox row so demo_template coverage passes without leaving pending work.
    tx.execute(
        "INSERT INTO public.conversation_delivery_outbox (
            id, school_id, conversation_id, change_pos, channel, attempts, complete, created_at
         )
         VALUES ($1, $2, $3, 1, 'live', 1, true, $4::text::timestamptz)",
        &[&d.outbox_id, &SCHOOL, &d.team_room_id, &t1],
    )
    .await?;

    // 4. Guardian room for the first demo group (demonstrates guardian role-only attribution).
    if let (Some(group), Some(g_mid)) = (r.groups.first(), guardian_mid) {
        let gm = "هل يحضر التلاميذ دفاتر الرسم غدًا؟";
        let gm_norm = arabic::normalise(gm);
        tx.execute(
            "INSERT INTO public.conversations (
                id, school_id, kind, notice_id, name, purpose,
                created_by_membership_id, moderator_membership_id, state,
                last_change_pos, last_post_pos, created_at, updated_at
             )
             VALUES ($1, $2, 'group_room', NULL, $3, $4, $5, $5, 'active', 1, 1,
                     $6::text::timestamptz, $7::text::timestamptz)",
            &[
                &d.guardians_room_id,
                &SCHOOL,
                &format!("أولياء {}", group.label),
                &"أسئلة عامة مشتركة لأولياء الفوج",
                &r.director,
                &t0,
                &t2,
            ],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_segments (
                id, school_id, conversation_id, segment_kind, group_id, starts_on, added_by_membership_id, created_at
             )
             VALUES ($1, $2, $3, 'group_guardians', $4, $5, $6, $7::text::timestamptz)",
            &[&d.seg_guardians_id, &SCHOOL, &d.guardians_room_id, &group.id, &ANCHOR, &r.director, &t0],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_member_windows (
                school_id, conversation_id, membership_id, joined_at, history_from_pos, last_verified_at
             )
             VALUES ($1, $2, $3, $4::text::timestamptz, 0, $4::text::timestamptz),
                    ($1, $2, $5, $4::text::timestamptz, 0, $4::text::timestamptz)",
            &[&SCHOOL, &d.guardians_room_id, &r.director, &t0, &g_mid],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_posts (
                id, school_id, conversation_id, post_pos, kind,
                author_membership_id, author_role, author_name_snapshot,
                body, body_norm, created_at
             )
             VALUES ($1, $2, $3, 1, 'message', $4, 'guardian', $5, $6, $7, $8::text::timestamptz)",
            &[&d.guard_msg_id, &SCHOOL, &d.guardians_room_id, &g_mid, &"ولي أمر", &gm, &gm_norm, &t2],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id, recorded_at)
             VALUES ($1, $2, 1, 'post_created', $3, $4::text::timestamptz)",
            &[&SCHOOL, &d.guardians_room_id, &d.guard_msg_id, &t2],
        )
        .await?;
    }

    // 5. 054 direct messages: the director and a teacher, the teacher and a guardian. The guardian reported
    // one message and the administration read the conversation once.
    if let Some(g_mid) = guardian_mid {
        for (conversation, other, posts) in [
            (d.direct_staff_id, r.director, vec![(d.dm1_id, r.director, "director", "هل يمكنكِ المرور بالمكتب بعد الحصّة؟")]),
            (
                d.direct_guardian_id,
                g_mid,
                vec![
                    (d.dm2_id, teacher_mid, "teacher", "أحضر التلميذ دفتر الرسم اليوم، شكرًا."),
                    (d.dm3_id, g_mid, "guardian", "شكرًا، سنحضر البقيّة غدًا."),
                ],
            ),
        ] {
            let count = posts.len() as i64;
            tx.execute(
                "INSERT INTO public.conversations (
                    id, school_id, kind, created_by_membership_id, direct_low, direct_high, state,
                    last_change_pos, last_post_pos, created_at, updated_at
                 )
                 VALUES ($1, $2, 'direct', $3, least($3::uuid, $4::uuid), greatest($3::uuid, $4::uuid), 'active', $5, $5,
                         $6::text::timestamptz, $7::text::timestamptz)",
                &[&conversation, &SCHOOL, &teacher_mid, &other, &count, &t0, &t3],
            )
            .await?;
            for (pos, (post, author, role, body)) in (1_i64..).zip(posts) {
                tx.execute(
                    "INSERT INTO public.conversation_posts (
                        id, school_id, conversation_id, post_pos, kind,
                        author_membership_id, author_role, author_name_snapshot,
                        body, body_norm, created_at
                     )
                     VALUES ($1, $2, $3, $4, 'message', $5, $6::text::role,
                             (SELECT coalesce(p.name_ar, p.name_latin, '') FROM public.memberships m
                              JOIN public.persons p ON p.id = m.person_id WHERE m.id = $5),
                             $7, $8, $9::text::timestamptz)",
                    &[&post, &SCHOOL, &conversation, &pos, &author, &role, &body, &arabic::normalise(body), &t2],
                )
                .await?;
                tx.execute(
                    "INSERT INTO public.conversation_changes (school_id, conversation_id, change_pos, change_kind, post_id, recorded_at)
                     VALUES ($1, $2, $3, 'post_created', $4, $5::text::timestamptz)",
                    &[&SCHOOL, &conversation, &pos, &post, &t2],
                )
                .await?;
            }
        }
        tx.execute(
            "INSERT INTO public.conversation_reports (id, school_id, conversation_id, post_id, reporter_membership_id, reason, status, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, 'open', $7::text::timestamptz)",
            &[&d.dm_report_id, &SCHOOL, &d.direct_guardian_id, &d.dm2_id, &g_mid, &"أرجو الاطّلاع على هذه الرسالة", &t3],
        )
        .await?;
        tx.execute(
            "INSERT INTO public.conversation_reviews (id, school_id, conversation_id, actor_membership_id, reason, up_to_post_pos, recorded_at)
             VALUES ($1, $2, $3, $4, $5, 2, $6::text::timestamptz)",
            &[&d.review_id, &SCHOOL, &d.direct_guardian_id, &r.administrator, &"متابعة بلاغ وليّ الأمر", &t3],
        )
        .await?;
    }

    Ok(())
}
