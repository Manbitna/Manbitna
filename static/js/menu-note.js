// The note about the new menu (049 FR-022): once per device, until its date.
{
  const note = document.querySelector("[data-menu-note]");
  const key = "manbitna:menu-note:049";
  const read = () => {
    try { return localStorage.getItem(key); } catch { return null; }
  };
  if (note && !read() && new Date().toISOString().slice(0, 10) <= note.dataset.until) {
    note.hidden = false;
    note.querySelector("[data-menu-note-close]").addEventListener("click", () => {
      note.hidden = true;
      try { localStorage.setItem(key, "seen"); } catch { /* storage is off: closed for this page */ }
    });
  }
}
