(() => {
  const updateButtons = (editor) => {
    const rows = [...editor.querySelectorAll("[data-order-item]")];
    rows.forEach((row, index) => {
      row.querySelector("[data-order-up]").disabled = index === 0;
      row.querySelector("[data-order-down]").disabled = index === rows.length - 1;
    });
  };
  document.addEventListener("toggle", (event) => {
    const editor = event.target;
    if (!editor.matches?.("[data-guardian-order]") || !editor.open) return;
    editor.querySelectorAll("[data-order-item]").forEach((row, index) => {
      if (!row.dataset.original) row.dataset.original = String(index + 1);
    });
    updateButtons(editor);
  }, true);

  document.addEventListener("click", (event) => {
    const control = event.target.closest("[data-order-up], [data-order-down], [data-order-cancel]");
    const editor = control?.closest("[data-guardian-order]");
    if (!editor) return;
    if (control.hasAttribute("data-order-cancel")) {
      editor.querySelector("form").reset();
      const list = editor.querySelector("[data-order-list]");
      [...list.children].sort((a, b) => Number(a.dataset.original) - Number(b.dataset.original)).forEach((row) => list.append(row));
      updateButtons(editor);
      editor.open = false;
      editor.querySelector("summary").focus();
      return;
    }
    const row = control.closest("[data-order-item]");
    if (control.hasAttribute("data-order-up") && row.previousElementSibling) {
      row.parentNode.insertBefore(row, row.previousElementSibling);
    } else if (control.hasAttribute("data-order-down") && row.nextElementSibling) {
      row.parentNode.insertBefore(row.nextElementSibling, row);
    }
    updateButtons(editor);
    if (control.disabled) {
      row.querySelector(control.hasAttribute("data-order-up") ? "[data-order-down]" : "[data-order-up]").focus();
    } else {
      control.focus();
    }
  });
})();
