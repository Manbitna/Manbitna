// Call-tracking beacon island (feature 004 US6 T140; research R13; <= 0.5 KB gzip).
// Loaded ONLY on the call sheet and absent-pupils list, never on register pages.
document.addEventListener('click', (e) => {
  const a = e.target && e.target.closest ? e.target.closest('a[data-attempt]') : null;
  if (!a) return;
  const url = a.getAttribute('data-attempt');
  const gid = a.getAttribute('data-guardian') || '';
  const mid = a.getAttribute('data-mark') || '';
  const cid = (crypto.randomUUID ? crypto.randomUUID() : String(Date.now()));
  const body = new URLSearchParams({ client_id: cid, guardian_id: gid, purpose: 'absence_follow_up', ...(mid ? { attendance_mark_id: mid } : {}) });
  if (navigator.sendBeacon) navigator.sendBeacon(url, body);
});
