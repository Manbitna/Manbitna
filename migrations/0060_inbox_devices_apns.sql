-- 017 US2: an iOS device is a push destination of its own kind (APNs token). Same constraints as fcm.
ALTER TABLE inbox_devices DROP CONSTRAINT inbox_devices_kind_check;
ALTER TABLE inbox_devices
    ADD CONSTRAINT inbox_devices_kind_check CHECK (kind IN ('fcm', 'web_push', 'apns', 'demo'));
