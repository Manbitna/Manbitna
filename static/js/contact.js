// Call-tracking beacon island (feature 004 US6 T140; research R13; <= 0.5 KB gzip).
// Loaded ONLY on the call sheet, never on register pages. The page gives each call an id
// (`data-client`) that its outcome form carries too, so a dial that is logged twice is one attempt and
// the outcome chosen afterwards is recorded on it (015 FR-028). Tapping Call also opens that form.
document.addEventListener('click', (e) => {
  const a = e.target && e.target.closest ? e.target.closest('a[data-attempt]') : null;
  if (!a) return;
  const url = a.getAttribute('data-attempt');
  const gid = a.getAttribute('data-guardian') || '';
  const mid = a.getAttribute('data-mark') || '';
  const cid = a.getAttribute('data-client') || (crypto.randomUUID ? crypto.randomUUID() : String(Date.now()));
  const body = new URLSearchParams({ client_id: cid, guardian_id: gid, purpose: 'absence_follow_up', ...(mid ? { attendance_mark_id: mid } : {}) });
  if (navigator.sendBeacon) navigator.sendBeacon(url, body);
  const form = document.getElementById('outcome-' + gid);
  if (form) form.open = true;
});
