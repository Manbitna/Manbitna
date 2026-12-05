// Call beacon (004 US6, 015 FR-028): logs the dial under the row's call id, opens its outcome form.
document.addEventListener('click', (e) => {
  const a = e.target.closest && e.target.closest('a[data-attempt]');
  if (!a) return;
  const d = a.dataset;
  const f = document.getElementById('outcome-' + d.guardian);
  if (navigator.sendBeacon) navigator.sendBeacon(d.attempt, new URLSearchParams({ client_id: d.client, guardian_id: d.guardian, purpose: 'absence_follow_up' }));
  if (f) f.open = true;
});
