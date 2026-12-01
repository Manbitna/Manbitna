, office_duties AS (
    SELECT ctx.school_id, chosen_primary.id AS primary_id, chosen_backup.id AS backup_id
    FROM context ctx LEFT JOIN inbox_settings settings ON settings.school_id = ctx.school_id
    LEFT JOIN LATERAL (
        SELECT m.id FROM memberships m
        WHERE m.school_id = ctx.school_id AND m.status = 'active' AND m.account_id IS NOT NULL
          AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
          AND (m.id = settings.office_primary_id OR
               (m.role = 'administrator' AND m.id IS DISTINCT FROM settings.office_backup_id))
        ORDER BY (m.id IS NOT DISTINCT FROM settings.office_primary_id) DESC, m.starts_on, m.id LIMIT 1
    ) chosen_primary ON true
    LEFT JOIN LATERAL (
        SELECT m.id FROM memberships m
        WHERE m.school_id = ctx.school_id AND m.status = 'active' AND m.account_id IS NOT NULL
          AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
          AND m.id IS DISTINCT FROM chosen_primary.id
          AND (m.id = settings.office_backup_id OR m.role = 'director')
        ORDER BY (m.id IS NOT DISTINCT FROM settings.office_backup_id) DESC, m.starts_on, m.id LIMIT 1
    ) chosen_backup ON true
)
