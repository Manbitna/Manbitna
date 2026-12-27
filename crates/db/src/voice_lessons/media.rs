use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preset {
    Host,
    Listener,
    Speaker,
}

#[derive(Debug)]
pub struct Admission {
    pub meeting: Uuid,
    pub generation: i64,
    pub old_participant: Option<Uuid>,
    pub pupil: Option<Uuid>,
    pub preset: Preset,
    pub alias: Uuid,
    operation: Uuid,
    previous_generation: i64,
    session: Uuid,
}

#[derive(Debug)]
pub struct Moderation {
    pub meeting: Uuid,
    pub participants: Vec<Uuid>,
    pub close_meeting: bool,
    operation: Uuid,
}

async fn lock(req: &Request<'_>, id: Uuid) -> Outcome<Row> {
    req.tx
        .query_typed(
            "SELECT provider_meeting_id, media_operation, host_provider_id, host_provider_alias
         FROM voice_lessons WHERE school_id = app.current_school_id() AND id = $1 AND realtime
         FOR UPDATE",
            &[(&id, Type::UUID)],
        )
        .await?
        .into_iter()
        .next()
        .ok_or(Refusal::NotFound)
}

async fn claim(req: &Request<'_>, id: Uuid, row: &Row) -> Outcome<Uuid> {
    if row.try_get::<_, Option<Uuid>>("media_operation")?.is_some() {
        return Err(Refusal::Conflict);
    }
    let operation = req.request_id;
    req.tx
        .query_typed(
            "UPDATE voice_lessons SET media_operation = $2
         WHERE school_id = app.current_school_id() AND id = $1",
            &[(&id, Type::UUID), (&operation, Type::UUID)],
        )
        .await?;
    Ok(operation)
}

fn check_claim(row: &Row, meeting: Uuid, operation: Uuid) -> Outcome<()> {
    if row.try_get::<_, Option<Uuid>>("media_operation")? != Some(operation)
        || row.try_get::<_, Option<Uuid>>("provider_meeting_id")? != Some(meeting)
    {
        return Err(Refusal::Stale);
    }
    Ok(())
}

async fn release(req: &Request<'_>, id: Uuid, operation: Uuid) -> Outcome<()> {
    req.tx
        .query_typed(
            "UPDATE voice_lessons SET media_operation = NULL
         WHERE school_id = app.current_school_id() AND id = $1 AND media_operation = $2",
            &[(&id, Type::UUID), (&operation, Type::UUID)],
        )
        .await?;
    Ok(())
}

async fn current(req: &Request<'_>, id: Uuid, child: Option<Uuid>) -> Outcome<Room> {
    let room = room(req, id, child).await?;
    if room.ended || !room.realtime {
        return Err(Refusal::Unavailable);
    }
    Ok(room)
}

pub async fn host_meeting(req: &Request<'_>, id: Uuid) -> Outcome<Option<Uuid>> {
    if req.actor.role != Role::Teacher || !host_room(req, id, false).await?.realtime {
        return Err(Refusal::NotFound);
    }
    Ok(req
        .tx
        .query_typed(
            "SELECT provider_meeting_id FROM voice_lessons
         WHERE school_id = app.current_school_id() AND id = $1",
            &[(&id, Type::UUID)],
        )
        .await?
        .first()
        .ok_or(Refusal::NotFound)?
        .try_get(0)?)
}

/// A concurrent setup may have stored a different meeting. Keep the winner and let the caller deactivate the unused room.
pub async fn record_meeting(req: &Request<'_>, id: Uuid, meeting: Uuid) -> Outcome<Uuid> {
    if req.actor.role != Role::Teacher {
        return Err(Refusal::NotFound);
    }
    let row = lock(req, id).await?;
    current(req, id, None).await?;
    if let Some(winner) = row.try_get::<_, Option<Uuid>>("provider_meeting_id")? {
        return Ok(winner);
    }
    req.tx
        .query_typed(
            "UPDATE voice_lessons SET provider_meeting_id = $2
         WHERE school_id = app.current_school_id() AND id = $1",
            &[(&id, Type::UUID), (&meeting, Type::UUID)],
        )
        .await?;
    Ok(meeting)
}

pub async fn reserve_admission(
    req: &Request<'_>,
    id: Uuid,
    child: Option<Uuid>,
    action: Action,
    expected_generation: Option<i64>,
) -> Outcome<Admission> {
    let row = lock(req, id).await?;
    let room = current(req, id, child).await?;
    let pupil = room.card.pupil.as_ref().map(|p| p.id);
    let old_participant: Option<Uuid> =
        if let Some(pupil) = pupil {
            req.tx.query_typed(
            "SELECT provider_id FROM voice_invitees WHERE school_id = app.current_school_id()
             AND lesson_id = $1 AND pupil_id = $2",
            &[(&id, Type::UUID), (&pupil, Type::UUID)],
        ).await?.first().ok_or(Refusal::NotFound)?.try_get(0)?
        } else {
            row.try_get("host_provider_id")?
        };
    let preset = match action {
        Action::Join if old_participant.is_some() => {
            return Err(Refusal::TakeoverRequired(room.generation));
        }
        Action::Join => {
            if room.host {
                Preset::Host
            } else {
                Preset::Listener
            }
        }
        Action::Takeover(expected) if expected == room.generation && old_participant.is_some() => {
            if room.host {
                Preset::Host
            } else {
                Preset::Listener
            }
        }
        Action::Takeover(_) => return Err(Refusal::Stale),
        Action::Accept
            if room.joined && room.offered && expected_generation == Some(room.generation) =>
        {
            Preset::Speaker
        }
        Action::Accept => return Err(Refusal::Stale),
        _ => return Err(Refusal::Forbidden),
    };
    let meeting = row
        .try_get::<_, Option<Uuid>>("provider_meeting_id")?
        .ok_or(Refusal::Unavailable)?;
    let operation = claim(req, id, &row).await?;
    let alias = req
        .tx
        .query_typed_one("SELECT gen_random_uuid()", &[])
        .await?
        .try_get(0)?;
    Ok(Admission {
        meeting,
        generation: room.generation + 1,
        old_participant,
        pupil,
        preset,
        alias,
        operation,
        previous_generation: room.generation,
        session: req.actor.session_id,
    })
}

pub async fn finish_admission(
    req: &Request<'_>,
    id: Uuid,
    admission: &Admission,
    participant: Uuid,
) -> Outcome<()> {
    let row = lock(req, id).await?;
    check_claim(&row, admission.meeting, admission.operation)?;
    let room = current(req, id, admission.pupil).await?;
    if room.generation != admission.previous_generation
        || req.actor.session_id != admission.session
        || (admission.preset == Preset::Speaker && !room.offered)
    {
        return Err(Refusal::Stale);
    }
    if let Some(pupil) = admission.pupil {
        let floor = (admission.preset == Preset::Speaker).then_some("speaking");
        req.tx.query_typed(
            "UPDATE voice_invitees SET generation = $3, acting_membership_id = $4, session_id = $5,
                provider_id = $6, provider_alias = $7, floor = $8, hand_at = NULL,
                view_sequence = 0, away_since = NULL, seen_at = statement_timestamp()
             WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2",
            &[(&id, Type::UUID), (&pupil, Type::UUID), (&admission.generation, Type::INT8),
              (&req.actor.membership_id, Type::UUID), (&admission.session, Type::UUID),
              (&participant, Type::UUID), (&admission.alias, Type::UUID), (&floor, Type::TEXT)],
        ).await?;
    } else {
        req.tx
            .query_typed(
                "UPDATE voice_lessons SET host_generation = $2, host_session_id = $3,
                host_provider_id = $4, host_provider_alias = $5, host_muted = true,
                host_view_sequence = 0, host_away_since = NULL, host_seen_at = statement_timestamp()
             WHERE school_id = app.current_school_id() AND id = $1",
                &[
                    (&id, Type::UUID),
                    (&admission.generation, Type::INT8),
                    (&admission.session, Type::UUID),
                    (&participant, Type::UUID),
                    (&admission.alias, Type::UUID),
                ],
            )
            .await?;
    }
    release(req, id, admission.operation).await?;
    log_action(req, id, "admitted", admission.pupil).await
}

/// 052 FR-020–022: the device holding a seat says whether its room is on screen. Server receipt time
/// starts the away interval; older reports, older devices and expired seats change nothing.
pub async fn presence(
    req: &Request<'_>,
    id: Uuid,
    child: Option<Uuid>,
    generation: i64,
    sequence: i64,
    away: bool,
) -> Outcome<()> {
    let room = current(req, id, child).await?;
    if !room.joined || room.generation != generation {
        return Err(Refusal::Stale);
    }
    let expiry = domain::voice_lessons::AWAY_EXPIRES_AFTER.num_seconds() as f64;
    if room.host {
        req.tx.query_typed(
            "UPDATE voice_lessons SET host_view_sequence = $2, host_seen_at = statement_timestamp(),
                host_away_since = CASE WHEN $3 THEN coalesce(host_away_since, statement_timestamp()) END
             WHERE school_id = app.current_school_id() AND id = $1 AND host_view_sequence < $2
               AND (host_away_since IS NULL OR host_away_since > statement_timestamp() - make_interval(secs => $4))",
            &[(&id, Type::UUID), (&sequence, Type::INT8), (&away, Type::BOOL), (&expiry, Type::FLOAT8)],
        ).await?;
    } else {
        let pupil = room.card.pupil.ok_or(Refusal::NotFound)?.id;
        req.tx.query_typed(
            "UPDATE voice_invitees SET view_sequence = $3, seen_at = statement_timestamp(),
                away_since = CASE WHEN $4 THEN coalesce(away_since, statement_timestamp()) END
             WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2
               AND view_sequence < $3
               AND (away_since IS NULL OR away_since > statement_timestamp() - make_interval(secs => $5))",
            &[(&id, Type::UUID), (&pupil, Type::UUID), (&sequence, Type::INT8), (&away, Type::BOOL),
              (&expiry, Type::FLOAT8)],
        ).await?;
    }
    Ok(())
}

pub async fn abort_admission(req: &Request<'_>, id: Uuid, admission: &Admission) -> Outcome<()> {
    if req.actor.session_id != admission.session {
        return Err(Refusal::Forbidden);
    }
    release(req, id, admission.operation).await
}

pub async fn host_admission(req: &Request<'_>, id: Uuid, generation: i64) -> Outcome<(Uuid, Uuid)> {
    let room = current(req, id, None).await?;
    if !room.host || !room.joined || room.generation != generation {
        return Err(Refusal::Stale);
    }
    let row = req.tx.query_typed(
        "SELECT provider_meeting_id, host_provider_alias
         FROM voice_lessons WHERE school_id = app.current_school_id() AND id = $1 AND host_generation = $2",
        &[(&id, Type::UUID), (&generation, Type::INT8)],
    ).await?.into_iter().next().ok_or(Refusal::Stale)?;
    Ok((row.try_get(0)?, row.try_get(1)?))
}

/// The caller checks the current alias in the provider's active session before committing the start.
pub async fn activate(req: &Request<'_>, id: Uuid, generation: i64) -> Outcome<bool> {
    let row = lock(req, id).await?;
    if row.try_get::<_, Option<Uuid>>("media_operation")?.is_some() {
        return Err(Refusal::Stale);
    }
    host_admission(req, id, generation).await?;
    let activated = req
        .tx
        .query_typed(
            "UPDATE voice_lessons l
         SET media_live_at = statement_timestamp(), started_at = statement_timestamp()
         WHERE l.school_id = app.current_school_id() AND l.id = $1 AND l.media_live_at IS NULL
         RETURNING id",
            &[(&id, Type::UUID)],
        )
        .await?;
    if activated.is_empty() {
        return Ok(false);
    }
    log_action(req, id, "teacher_started", None).await?;
    Ok(true)
}

fn moderation_allowed(room: &Room, action: Action, generation: Option<i64>) -> Outcome<()> {
    if !room.joined || generation != Some(room.generation) {
        return Err(Refusal::Stale);
    }
    match (room.host, action) {
        (true, Action::Offer(pupil))
            if room
                .pupils
                .iter()
                .any(|s| s.pupil.id == pupil && s.joined) =>
        {
            Ok(())
        }
        (true, Action::EndTurn(pupil) | Action::Remove(pupil))
            if room.pupils.iter().any(|s| s.pupil.id == pupil) =>
        {
            Ok(())
        }
        (true, Action::ToggleHostMute | Action::End | Action::Leave) => Ok(()),
        (false, Action::Raise) if !room.offered && !room.speaking => Ok(()),
        (false, Action::Mute) if room.speaking => Ok(()),
        (false, Action::Decline) if room.offered => Ok(()),
        (false, Action::Lower | Action::Leave) => Ok(()),
        _ => Err(Refusal::Conflict),
    }
}

pub async fn moderation_targets(
    req: &Request<'_>,
    id: Uuid,
    child: Option<Uuid>,
    action: Action,
    generation: Option<i64>,
) -> Outcome<Moderation> {
    let row = lock(req, id).await?;
    let room = current(req, id, child).await?;
    moderation_allowed(&room, action, generation)?;
    let meeting = row
        .try_get::<_, Option<Uuid>>("provider_meeting_id")?
        .ok_or(Refusal::Unavailable)?;
    let operation = claim(req, id, &row).await?;
    let participants = match action {
        Action::Offer(_) => participants(req, id, None, true).await?,
        Action::EndTurn(target) => participants(req, id, Some(target), true).await?,
        Action::Remove(target) => participants(req, id, Some(target), false).await?,
        Action::Leave if room.host => row
            .try_get::<_, Option<Uuid>>("host_provider_id")?
            .into_iter()
            .collect(),
        Action::Leave | Action::Mute => {
            let pupil = room.card.pupil.ok_or(Refusal::NotFound)?.id;
            participants(req, id, Some(pupil), false).await?
        }
        _ => vec![],
    };
    Ok(Moderation {
        meeting,
        participants,
        close_meeting: matches!(action, Action::End),
        operation,
    })
}

async fn participants(
    req: &Request<'_>,
    id: Uuid,
    pupil: Option<Uuid>,
    speakers_only: bool,
) -> Outcome<Vec<Uuid>> {
    req.tx
        .query_typed(
            "SELECT provider_id FROM voice_invitees WHERE school_id = app.current_school_id()
         AND lesson_id = $1 AND ($2 IS NULL OR pupil_id = $2) AND (NOT $3 OR floor = 'speaking')
         AND provider_id IS NOT NULL",
            &[
                (&id, Type::UUID),
                (&pupil, Type::UUID),
                (&speakers_only, Type::BOOL),
            ],
        )
        .await?
        .iter()
        .map(|row| row.try_get(0).map_err(Into::into))
        .collect()
}

pub async fn apply_moderation(
    req: &Request<'_>,
    id: Uuid,
    child: Option<Uuid>,
    action: Action,
    generation: Option<i64>,
    moderation: &Moderation,
) -> Outcome<()> {
    let row = lock(req, id).await?;
    check_claim(&row, moderation.meeting, moderation.operation)?;
    let room = current(req, id, child).await?;
    moderation_allowed(&room, action, generation)?;
    if !moderation.participants.is_empty() {
        req.tx.query_typed(
            "UPDATE voice_invitees SET provider_id = NULL, provider_alias = NULL,
                session_id = NULL, acting_membership_id = NULL, hand_at = NULL, floor = NULL
             WHERE school_id = app.current_school_id() AND lesson_id = $1 AND provider_id = ANY ($2)",
            &[(&id, Type::UUID), (&moderation.participants, Type::UUID_ARRAY)],
        ).await?;
    }
    match action {
        Action::Offer(pupil) => {
            req.tx.query_typed(
                "UPDATE voice_invitees SET floor = NULL
                 WHERE school_id = app.current_school_id() AND lesson_id = $1 AND floor IS NOT NULL",
                &[(&id, Type::UUID)],
            ).await?;
            update_pupil(req, id, pupil, "floor = 'offered', hand_at = NULL").await?;
        }
        Action::Decline => {
            let pupil = room.card.pupil.ok_or(Refusal::NotFound)?.id;
            update_pupil(req, id, pupil, "floor = NULL").await?;
        }
        Action::EndTurn(pupil) => update_pupil(req, id, pupil, "floor = NULL").await?,
        Action::Remove(pupil) => {
            update_pupil(req, id, pupil, "removed_at = clock_timestamp()").await?
        }
        Action::Raise | Action::Lower => {
            let pupil = room.card.pupil.ok_or(Refusal::NotFound)?.id;
            let fields = if matches!(action, Action::Raise) {
                "hand_at = coalesce(hand_at, clock_timestamp())"
            } else {
                "hand_at = NULL"
            };
            update_pupil(req, id, pupil, fields).await?;
        }
        Action::ToggleHostMute => {
            req.tx
                .query_typed(
                    "UPDATE voice_lessons SET host_muted = NOT host_muted
                 WHERE school_id = app.current_school_id() AND id = $1",
                    &[(&id, Type::UUID)],
                )
                .await?;
        }
        Action::Leave if room.host => {
            req.tx.query_typed(
                "UPDATE voice_lessons SET host_provider_id = NULL, host_provider_alias = NULL, host_session_id = NULL
                 WHERE school_id = app.current_school_id() AND id = $1",
                &[(&id, Type::UUID)],
            ).await?;
        }
        Action::End => {
            clear_real_seats(&req.tx, id).await?;
            req.tx.query_typed(
                "UPDATE voice_lessons SET closed_at = clock_timestamp(), close_reason = 'teacher_ended',
                    media_inactive = true, host_provider_id = NULL, host_provider_alias = NULL, host_session_id = NULL
                 WHERE school_id = app.current_school_id() AND id = $1",
                &[(&id, Type::UUID)],
            ).await?;
        }
        Action::Leave | Action::Mute => {}
        _ => return Err(Refusal::Forbidden),
    }
    release(req, id, moderation.operation).await?;
    match action {
        Action::End => log_action(req, id, "teacher_ended", None).await?,
        Action::Remove(pupil) => log_action(req, id, "removed", Some(pupil)).await?,
        Action::Offer(pupil) => log_action(req, id, "offered_turn", Some(pupil)).await?,
        _ => {}
    }
    Ok(())
}

pub async fn abort_moderation(req: &Request<'_>, id: Uuid, moderation: &Moderation) -> Outcome<()> {
    release(req, id, moderation.operation).await
}

async fn update_pupil(
    req: &Request<'_>,
    id: Uuid,
    pupil: Uuid,
    fields: &'static str,
) -> Outcome<()> {
    let sql = format!(
        "UPDATE voice_invitees SET {fields}
         WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2"
    );
    req.tx
        .query_typed(&sql, &[(&id, Type::UUID), (&pupil, Type::UUID)])
        .await?;
    Ok(())
}

async fn clear_real_seats(tx: &impl GenericClient, id: Uuid) -> Outcome<()> {
    tx.query_typed(
        "UPDATE voice_invitees SET session_id = NULL, acting_membership_id = NULL,
            hand_at = NULL, floor = NULL, provider_id = NULL, provider_alias = NULL
         WHERE school_id = app.current_school_id() AND lesson_id = $1 AND provider_id IS NOT NULL",
        &[(&id, Type::UUID)],
    )
    .await?;
    Ok(())
}

macro_rules! nobody_connected {
    () => {
        "l.host_provider_id IS NULL AND NOT EXISTS (SELECT 1 FROM voice_invitees e
           WHERE (e.school_id, e.lesson_id) = (l.school_id, l.id) AND e.provider_id IS NOT NULL)"
    };
}

/// Starts or clears the empty interval of each live room (052 FR-022).
pub async fn mark_empty(job: &Job<'_>) -> Outcome<()> {
    job.tx
        .query_typed(
            concat!(
                "UPDATE voice_lessons l SET empty_since = CASE WHEN ",
                nobody_connected!(),
                " THEN coalesce(l.empty_since, statement_timestamp()) END
                 WHERE l.school_id = app.current_school_id() AND l.realtime
                   AND l.media_live_at IS NOT NULL AND l.closed_at IS NULL"
            ),
            &[],
        )
        .await?;
    Ok(())
}

/// Closed, expired, disabled, abandoned or unauthorised meetings still requiring provider cleanup.
pub async fn due_rooms(job: &Job<'_>, limit: i64, force: bool) -> Outcome<Vec<(Uuid, Uuid)>> {
    let grace = domain::voice_lessons::EMPTY_ROOM_GRACE.num_seconds();
    let empty = nobody_connected!();
    let sql = format!(
        "SELECT l.id, l.provider_meeting_id {ROOM_BASE}
         WHERE l.school_id = app.current_school_id() AND l.realtime
           AND l.provider_meeting_id IS NOT NULL AND NOT l.media_inactive
           AND ($2 OR ({CLOSED}) OR NOT ({HOST_CURRENT})
             OR (l.empty_since <= statement_timestamp() - interval '{grace} seconds' AND {empty}))
         ORDER BY l.deadline, l.id LIMIT $1"
    );
    job.tx
        .query_typed(&sql, &[(&limit, Type::INT8), (&force, Type::BOOL)])
        .await?
        .iter()
        .map(|r| Ok((r.try_get(0)?, r.try_get(1)?)))
        .collect()
}

pub async fn mark_inactive(job: &Job<'_>, id: Uuid, meeting: Uuid) -> Outcome<()> {
    let sql = format!(
        "UPDATE voice_lessons l SET media_inactive = true, media_operation = NULL,
            host_provider_id = NULL, host_provider_alias = NULL, host_session_id = NULL,
            closed_at = coalesce(l.closed_at, statement_timestamp()), close_reason = coalesce(
              l.close_reason, CASE WHEN NOT details.enabled THEN 'opted_out'
                WHEN NOT details.host_current THEN 'authority_lost'
                WHEN l.empty_since IS NOT NULL AND statement_timestamp() < l.deadline THEN 'empty'
                ELSE 'deadline' END)
         FROM (SELECT l.id, policy.enabled, ({HOST_CURRENT}) AS host_current {ROOM_BASE}
               WHERE l.school_id = app.current_school_id() AND l.id = $1
                 AND l.provider_meeting_id = $2) details
         WHERE l.school_id = app.current_school_id() AND l.id = details.id AND NOT l.media_inactive
         RETURNING l.id"
    );
    if !job
        .tx
        .query_typed(&sql, &[(&id, Type::UUID), (&meeting, Type::UUID)])
        .await?
        .is_empty()
    {
        clear_real_seats(&job.tx, id).await?;
        audit(
            &job.tx,
            job,
            job.request_id,
            &AuditEvent::new("voice.lesson_ended", "voice_lesson", id).reason("provider_inactive"),
        )
        .await?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct ExpiredParticipant {
    pub lesson: Uuid,
    pub meeting: Uuid,
    pub participant: Uuid,
}

/// Current provider connections whose authorising guardian or pupil path has ended.
pub async fn expired_participants(job: &Job<'_>, limit: i64) -> Outcome<Vec<ExpiredParticipant>> {
    let away = domain::voice_lessons::AWAY_EXPIRES_AFTER.num_seconds();
    let dead = domain::voice_lessons::DEAD_CLIENT_AFTER.num_seconds();
    let sql = format!(
        "WITH active AS (
           SELECT l.id, l.school_id, l.provider_meeting_id, l.host_provider_id, l.host_away_since,
             l.host_seen_at {ROOM_BASE}
           WHERE l.school_id = app.current_school_id() AND l.provider_meeting_id IS NOT NULL
             AND l.realtime AND NOT l.media_inactive AND NOT ({CLOSED}) AND ({HOST_CURRENT})
         ), current_seats AS (
           SELECT v.lesson_id, v.pupil_id, v.provider_id {ROOM_BASE} {RECIPIENT_JOINS}
           WHERE l.school_id = app.current_school_id() AND v.provider_id IS NOT NULL
             AND r.membership_id = v.acting_membership_id AND ({INVITEE_CURRENT}) AND ({RECIPIENT_CURRENT})
             AND app.inbox_delivery_session(v.acting_membership_id, v.session_id, false)
         )
         SELECT a.id, a.provider_meeting_id, v.provider_id FROM active a
         JOIN voice_invitees v ON (v.school_id, v.lesson_id) = (a.school_id, a.id)
         LEFT JOIN current_seats c ON (c.lesson_id, c.pupil_id, c.provider_id) = (v.lesson_id, v.pupil_id, v.provider_id)
         WHERE v.provider_id IS NOT NULL AND (c.pupil_id IS NULL
           OR v.away_since <= statement_timestamp() - interval '{away} seconds'
           OR (v.away_since IS NULL AND v.seen_at <= statement_timestamp() - interval '{dead} seconds'))
         UNION ALL
         SELECT a.id, a.provider_meeting_id, a.host_provider_id FROM active a
         WHERE a.host_provider_id IS NOT NULL
           AND (a.host_away_since <= statement_timestamp() - interval '{away} seconds'
             OR (a.host_away_since IS NULL AND a.host_seen_at <= statement_timestamp() - interval '{dead} seconds'))
         ORDER BY 1, 3 LIMIT $1"
    );
    job.tx
        .query_typed(&sql, &[(&limit, Type::INT8)])
        .await?
        .iter()
        .map(|r| {
            Ok(ExpiredParticipant {
                lesson: r.try_get(0)?,
                meeting: r.try_get(1)?,
                participant: r.try_get(2)?,
            })
        })
        .collect()
}

pub async fn mark_participant_revoked(job: &Job<'_>, expired: ExpiredParticipant) -> Outcome<()> {
    job.tx
        .query_typed(
            "UPDATE voice_lessons SET host_provider_id = NULL, host_provider_alias = NULL,
                host_session_id = NULL, host_away_since = NULL, host_seen_at = NULL
             WHERE school_id = app.current_school_id() AND id = $1 AND host_provider_id = $2",
            &[(&expired.lesson, Type::UUID), (&expired.participant, Type::UUID)],
        )
        .await?;
    job.tx
        .query_typed(
            "UPDATE voice_invitees SET session_id = NULL, acting_membership_id = NULL,
            hand_at = NULL, floor = NULL, provider_id = NULL, provider_alias = NULL,
            away_since = NULL, seen_at = NULL
         WHERE school_id = app.current_school_id() AND lesson_id = $1 AND provider_id = $2",
            &[
                (&expired.lesson, Type::UUID),
                (&expired.participant, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

pub async fn due_room(job: &Job<'_>, id: Uuid) -> Outcome<Option<Uuid>> {
    let sql = format!(
        "SELECT l.provider_meeting_id {ROOM_BASE}
         WHERE l.school_id = app.current_school_id() AND l.id = $1 AND l.realtime
           AND l.provider_meeting_id IS NOT NULL AND NOT l.media_inactive
           AND (({CLOSED}) OR NOT ({HOST_CURRENT}))"
    );
    job.tx
        .query_typed(&sql, &[(&id, Type::UUID)])
        .await?
        .iter()
        .map(|r| r.try_get(0).map_err(Into::into))
        .next()
        .transpose()
}

#[derive(Clone, Copy, Debug)]
pub struct MediaPeer {
    pub lesson: Uuid,
    pub meeting: Uuid,
    pub participant: Uuid,
    pub alias: Uuid,
    pub host: bool,
}

/// Called within the scheduler's school context. Provider participant and alias values are opaquely generated.
pub async fn connected_peers(job: &Job<'_>, room_limit: i64) -> Outcome<Vec<MediaPeer>> {
    let sql = format!(
        "WITH active AS (
           SELECT l.id, l.school_id, l.provider_meeting_id, l.host_provider_id, l.host_provider_alias
           {ROOM_BASE} WHERE l.school_id = app.current_school_id() AND l.realtime
             AND l.provider_meeting_id IS NOT NULL AND NOT l.media_inactive AND NOT ({CLOSED})
           ORDER BY l.deadline, l.id LIMIT $1
         )
         SELECT a.id, a.provider_meeting_id, a.host_provider_id, a.host_provider_alias, true
           FROM active a WHERE a.host_provider_id IS NOT NULL
         UNION ALL
         SELECT a.id, a.provider_meeting_id, v.provider_id, v.provider_alias, false
           FROM active a JOIN voice_invitees v ON (v.school_id, v.lesson_id) = (a.school_id, a.id)
          WHERE v.provider_id IS NOT NULL"
    );
    job.tx
        .query_typed(&sql, &[(&room_limit, Type::INT8)])
        .await?
        .iter()
        .map(|r| {
            Ok(MediaPeer {
                lesson: r.try_get(0)?,
                meeting: r.try_get(1)?,
                participant: r.try_get(2)?,
                alias: r.try_get(3)?,
                host: r.try_get(4)?,
            })
        })
        .collect()
}

/// Provider deletion is confirmed before clearing the corresponding generation.
pub async fn mark_duplicate_revoked(job: &Job<'_>, peer: MediaPeer) -> Outcome<()> {
    if peer.host {
        job.tx.query_typed(
            "UPDATE voice_lessons SET host_provider_id = NULL, host_provider_alias = NULL, host_session_id = NULL
             WHERE school_id = app.current_school_id() AND id = $1 AND host_provider_id = $2",
            &[(&peer.lesson, Type::UUID), (&peer.participant, Type::UUID)],
        ).await?;
    } else {
        mark_participant_revoked(
            job,
            ExpiredParticipant {
                lesson: peer.lesson,
                meeting: peer.meeting,
                participant: peer.participant,
            },
        )
        .await?;
    }
    Ok(())
}
