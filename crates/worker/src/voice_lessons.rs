use app::http::Db;
use app::realtimekit::RealtimeKit;
use app::release::{Releases, withdraw_lessons};
use db::context::{active_school_ids, begin_job};
use db::voice_lessons::media;
use uuid::Uuid;

type Failure = &'static str;

pub async fn expire(
    db: &Db,
    provider: &RealtimeKit,
    school: Uuid,
    lesson: Uuid,
    now: u64,
) -> Result<(), Failure> {
    let mut conn = db.lease().await.map_err(|_| "database")?;
    let job = begin_job(&mut conn, school, app::http::uuid_v7(now))
        .await
        .map_err(|_| "school context")?;
    let meeting = media::due_room(&job, lesson)
        .await
        .map_err(|_| "voice deadline")?;
    job.commit().await.map_err(|_| "database")?;
    drop(conn);
    if let Some(meeting) = meeting {
        close(db, provider, school, lesson, meeting, now).await?;
    }
    Ok(())
}

async fn close(
    db: &Db,
    provider: &RealtimeKit,
    school: Uuid,
    lesson: Uuid,
    meeting: Uuid,
    now: u64,
) -> Result<(), Failure> {
    provider
        .end(meeting)
        .await
        .map_err(|_| "voice provider closure")?;
    let mut conn = db.lease().await.map_err(|_| "database")?;
    let job = begin_job(&mut conn, school, app::http::uuid_v7(now))
        .await
        .map_err(|_| "school context")?;
    media::mark_inactive(&job, lesson, meeting)
        .await
        .map_err(|_| "voice cleanup")?;
    job.commit().await.map_err(|_| "database")
}

pub async fn sweep(
    db: &Db,
    provider: &RealtimeKit,
    releases: &Releases,
    now: u64,
) -> Result<(), Failure> {
    let conn = db.lease().await.map_err(|_| "database")?;
    let schools = active_school_ids(&*conn).await.map_err(|_| "schools")?;
    drop(conn);
    let mut result = Ok(());
    for school in app::jobs::sweep_schools(&schools, now) {
        if let Err(error) = sweep_school(db, provider, school, releases, now).await {
            result = Err(error);
        }
    }
    result
}

async fn sweep_school(
    db: &Db,
    provider: &RealtimeKit,
    school: Uuid,
    releases: &Releases,
    now: u64,
) -> Result<(), Failure> {
    let mut conn = db.lease().await.map_err(|_| "database")?;
    let job = begin_job(&mut conn, school, app::http::uuid_v7(now))
        .await
        .map_err(|_| "school context")?;
    media::mark_empty(&job).await.map_err(|_| "voice empty rooms")?;
    // 055 FR-007: an explicit off closes the lesson here; its room is then due below.
    withdraw_lessons(&job, school, releases).await.map_err(|_| "voice withdrawal")?;
    let due = media::due_rooms(&job, 4)
        .await
        .map_err(|_| "voice deadlines")?;
    let expired = media::expired_participants(&job, 8)
        .await
        .map_err(|_| "voice access")?;
    let peers = media::connected_peers(&job, 3)
        .await
        .map_err(|_| "voice peers")?;
    job.commit().await.map_err(|_| "database")?;
    drop(conn);
    let mut result = Ok(());
    for (lesson, meeting) in due {
        if let Err(error) = close(db, provider, school, lesson, meeting, now).await {
            result = Err(error);
        }
    }
    for peer in expired {
        if provider
            .revoke(peer.meeting, peer.participant)
            .await
            .is_err()
        {
            result = Err("voice participant cleanup");
            continue;
        }
        let mut conn = db.lease().await.map_err(|_| "database")?;
        let job = begin_job(&mut conn, school, app::http::uuid_v7(now))
            .await
            .map_err(|_| "school context")?;
        media::mark_participant_revoked(&job, peer)
            .await
            .map_err(|_| "voice cleanup")?;
        job.commit().await.map_err(|_| "database")?;
    }
    let mut rooms = std::collections::BTreeMap::<Uuid, Vec<media::MediaPeer>>::new();
    for peer in peers {
        rooms.entry(peer.meeting).or_default().push(peer);
    }
    for (meeting, peers) in rooms {
        let Ok(aliases) = provider.duplicate_aliases(meeting).await else {
            result = Err("voice peer reconciliation");
            continue;
        };
        for peer in peers
            .into_iter()
            .filter(|peer| aliases.contains(&peer.alias))
        {
            if provider
                .revoke(peer.meeting, peer.participant)
                .await
                .is_err()
            {
                result = Err("voice duplicate revocation");
                continue;
            }
            let mut conn = db.lease().await.map_err(|_| "database")?;
            let job = begin_job(&mut conn, school, app::http::uuid_v7(now))
                .await
                .map_err(|_| "school context")?;
            media::mark_duplicate_revoked(&job, peer)
                .await
                .map_err(|_| "voice cleanup")?;
            job.commit().await.map_err(|_| "database")?;
        }
    }
    result
}
