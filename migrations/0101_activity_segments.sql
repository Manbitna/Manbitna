-- 047 US5 (research R5): two 031 segment kinds that follow an activity's supervisors and the
-- families of its participants. Membership is evaluated live, as every other segment.
ALTER TABLE conversation_segments ADD COLUMN activity_id uuid;
ALTER TABLE conversation_segments
    ADD FOREIGN KEY (school_id, activity_id) REFERENCES activities (school_id, id);
ALTER TABLE conversation_segments DROP CONSTRAINT conversation_segments_segment_kind_check;
ALTER TABLE conversation_segments ADD CONSTRAINT conversation_segments_segment_kind_check CHECK (segment_kind IN (
    'all_staff', 'teachers_only', 'group_teachers', 'group_guardians', 'committee_member',
    'activity_supervisors', 'activity_guardians'
));
ALTER TABLE conversation_segments DROP CONSTRAINT conversation_segments_check1;
ALTER TABLE conversation_segments ADD CONSTRAINT conversation_segments_check1 CHECK (
    (segment_kind IN ('group_teachers', 'group_guardians') AND group_id IS NOT NULL AND membership_id IS NULL AND activity_id IS NULL)
    OR (segment_kind = 'committee_member' AND membership_id IS NOT NULL AND group_id IS NULL AND activity_id IS NULL)
    OR (segment_kind IN ('all_staff', 'teachers_only') AND group_id IS NULL AND membership_id IS NULL AND activity_id IS NULL)
    OR (segment_kind IN ('activity_supervisors', 'activity_guardians') AND activity_id IS NOT NULL AND group_id IS NULL AND membership_id IS NULL)
);
-- One group of each kind per activity.
CREATE UNIQUE INDEX conversation_segments_activity ON conversation_segments (school_id, activity_id, segment_kind)
    WHERE activity_id IS NOT NULL;
