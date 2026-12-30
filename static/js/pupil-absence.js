// 059: without a connection a report is not sent, and the form says so instead of leaving the page.
document.addEventListener('submit', (e) => {
  const lost = e.target.querySelector('[data-lost]');
  if (!lost) return;
  lost.hidden = navigator.onLine;
  if (!navigator.onLine) e.preventDefault();
});
