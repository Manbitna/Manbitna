/* The class recitation sheet (029 FR-033): a saved pupil gives the focus to the next one's mark, a refused one
   to the field to put right. */
document.addEventListener('htmx:afterSettle', (e) => {
  const row = e.target;
  if (!row.matches?.('[data-pupil]')) return;
  const wrong = row.querySelector('[aria-invalid="true"]');
  if (wrong) return wrong.focus();
  if (!row.hasAttribute('data-saved')) return;
  let next = row.nextElementSibling;
  while (next && !next.matches('[data-open]')) next = next.nextElementSibling;
  next?.querySelector('[name="mark"]').focus();
});
