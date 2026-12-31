(() => {
  document.addEventListener("change", async (event) => {
    const target = event.target;
    if (!(target instanceof HTMLInputElement) || !target.matches("[data-permission-switch]")) return;
    const form = target.closest("[data-inline-permissions]");
    if (!(form instanceof HTMLFormElement) || form.dataset.submitting === "true") return;
    form.dataset.submitting = "true";
    const body = new URLSearchParams(new FormData(form));
    try {
      const res = await fetch(form.action, {
        method: "POST",
        body,
        headers: {
          Accept: "application/json",
          "Content-Type": "application/x-www-form-urlencoded",
        },
        credentials: "same-origin",
      });
      delete form.dataset.submitting;
      if (res.ok) {
        const data = await res.json();
        if (data?.message) window.mbToast?.({ message: data.message });
      } else {
        form.submit();
      }
    } catch {
      target.checked = !target.checked;
      delete form.dataset.submitting;
    }
  });
})();
