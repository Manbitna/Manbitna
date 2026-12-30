(() => {
  document.addEventListener("click", (event) => {
    const target = event.target;
    if (!(target instanceof Element)) return;
    const form = target.closest("[data-inline-permissions]");
    if (!(form instanceof HTMLFormElement)) return;
    const edit = target.closest("[data-permission-edit]");
    const cancel = target.closest("[data-permission-cancel]");
    const save = target.closest("[data-permission-save]");
    const dismiss = target.closest("[data-permission-confirm-cancel]");
    const dialog = form.querySelector("[data-permission-confirm]");
    if (!(dialog instanceof HTMLDialogElement)) return;
    if (edit || cancel) {
      event.preventDefault();
      if (cancel) form.reset();
      form.querySelectorAll("[data-permission-value]").forEach((value) => { value.hidden = Boolean(edit); });
      form.querySelectorAll("[data-permission-control]").forEach((control) => { control.hidden = !edit; });
      form.querySelector("[data-permission-edit]").hidden = Boolean(edit);
      (edit ? form.querySelector("select") : form.querySelector("[data-permission-edit]"))?.focus();
    } else if (save) {
      dialog.showModal();
    } else if (dismiss) {
      dialog.close();
      form.querySelector("[data-permission-save]")?.focus();
    }
  });
})();
