/* Manbitna branding picker island (feature 009 T040, component #15). No dependencies.
   Previews a palette or typeface pick instantly, without saving: it sets the colour and font
   custom properties on the preview element only (CSSOM, so a strict CSP is no obstacle).
   Each palette radio carries its light and dark colours as
   "main,main_pressed,main_tint,main_text,second,second_ui,on_main" in data-light and data-dark. */
(() => {
  'use strict';

  const NAMES = ['main', 'main-pressed', 'main-tint', 'main-text', 'second', 'second-ui', 'on-main'];

  const dark = () => {
    const t = document.documentElement.dataset.theme;
    return t === 'dark' || (t !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
  };

  const apply = (form) => {
    const preview = form.querySelector('[data-preview]');
    if (!preview) return;
    const pal = form.querySelector('input[name="palette"]:checked');
    if (pal) {
      const values = (dark() ? pal.dataset.dark : pal.dataset.light).split(',');
      NAMES.forEach((n, i) => preview.style.setProperty('--mb-' + n, values[i]));
    }
    const face = form.querySelector('input[name="typeface"]:checked');
    if (face) {
      preview.style.setProperty('--mb-font', '"' + face.dataset.family + '", "Noto Sans Arabic", system-ui, sans-serif');
    }
  };

  document.querySelectorAll('[data-branding-picker]').forEach((form) => {
    form.addEventListener('change', () => apply(form));
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => apply(form));
    // Only preview what the person changed; the server already rendered the saved look.
  });
})();
