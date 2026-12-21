// 040 FR-003 (static/sw/behaviour.js)
(() => {
  const q = document.querySelector('[data-bn-queue]');
  const sw = navigator.serviceWorker;
  if (!q || !sw) return;
  sw.addEventListener('message', ({ data }) => {
    if (data?.type !== 'behaviour-changed') return;
    const mine = data.notes.filter((n) => n.session === q.dataset.session);
    for (const n of mine) for (const id of n.students) document.getElementById(`bn-note-${id}`)?.setAttribute('data-bn-state', n.problem ? 'refused' : 'waiting');
    q.hidden = !mine.length;
    q.textContent = mine.map((n) => (n.problem ? `${q.dataset.refused} ${n.problem}` : q.dataset.queued)).join(' ');
  });
  sw.ready.then((r) => r.active?.postMessage({ type: 'behaviour-flush' }));
})();
