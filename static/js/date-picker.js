/* Manbitna date picker island (feature 009 T048, component #9). No dependencies.
   Upgrades each `.date[data-date-picker]` (a native <input type="date"> per field) into a text
   field in the school's digit style plus a calendar. Without this script, or if it fails, the
   native inputs keep working. The server sets the school's calendar in data attributes:
     data-weekend       weekend days as JavaScript weekdays (0 = Sunday), e.g. "5,6"
     data-first-day     the first column of the week, same numbering
     data-calendar      gregory | hijri | both   (both: the Hijri day under each Gregorian day)
     data-locale        month and weekday names, e.g. ar-DZ (Maghreb names) or ar-SA
     data-digits-style  latn | arab
     data-label-*       Arabic labels for the buttons (open, prev, next, close)
   The grid is always one Gregorian month; in `hijri` mode its cells and title show Hijri dates.
   The submitted value stays ISO (yyyy-mm-dd) in a hidden input of the same name. */
(() => {
  'use strict';

  const pad = (n) => String(n).padStart(2, '0');
  const iso = (y, m, d) => y + '-' + pad(m + 1) + '-' + pad(d);
  const ASCII = (s) => s.replace(/[٠-٩۰-۹]/g, (c) => String(c.charCodeAt(0) & 15));

  const parseIso = (s) => {
    const r = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s || '');
    if (!r) return null;
    const y = +r[1], m = +r[2] - 1, d = +r[3];
    const t = new Date(Date.UTC(y, m, d));
    return t.getUTCFullYear() === y && t.getUTCMonth() === m && t.getUTCDate() === d ? { y, m, d } : null;
  };

  // Typed text in any digit system: dd/mm/yyyy, or yyyy-mm-dd.
  const parseTyped = (s) => {
    let p = ASCII(s).split(/\D+/).filter(Boolean);
    // Phone number pads have no separator: eight digits are day, month, year.
    if (p.length === 1 && p[0].length === 8) p = [p[0].slice(0, 2), p[0].slice(2, 4), p[0].slice(4)];
    if (p.length !== 3) return null;
    const [a, b, c] = p;
    return a.length === 4 ? parseIso(a + '-' + pad(+b) + '-' + pad(+c)) : c.length === 4 ? parseIso(c + '-' + pad(+b) + '-' + pad(+a)) : null;
  };

  const el = (tag, attrs, kids) => {
    const n = document.createElement(tag);
    for (const k in attrs || {}) {
      if (attrs[k] === false || attrs[k] == null) continue;
      if (k === 'text') n.textContent = attrs[k];
      else n.setAttribute(k, attrs[k] === true ? '' : attrs[k]);
    }
    (kids || []).forEach((c) => n.append(c));
    return n;
  };

  const icon = (name) => {
    const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    s.setAttribute('class', 'icon icon-md');
    s.setAttribute('aria-hidden', 'true');
    if (name.indexOf('chevron') === 0) s.setAttribute('data-mirror', 'true');
    const u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    u.setAttribute('href', '#i-' + name);
    s.append(u);
    return s;
  };

  function enhance(root) {
    const d = root.dataset;
    const nu = d.digitsStyle === 'arab' ? 'arab' : 'latn';
    const base = d.locale || 'ar';
    const weekend = new Set((d.weekend || '').split(',').filter(Boolean).map(Number));
    const first = Number(d.firstDay || 0) % 7;
    const mode = d.calendar || 'gregory';
    const range = d.range === 'true';
    const L = (x) => d['label' + x] || '';
    const fmt = (extra, opts) => new Intl.DateTimeFormat(base + '-u-ca-gregory-nu-' + nu + (extra || ''), Object.assign({ timeZone: 'UTC' }, opts));
    const hij = (opts) => new Intl.DateTimeFormat('ar-u-ca-islamic-umalqura-nu-' + nu, Object.assign({ timeZone: 'UTC' }, opts));
    const utc = (y, m, day) => new Date(Date.UTC(y, m, day));

    const fields = [...root.querySelectorAll('.date-input')];
    const hidden = [];
    const values = [];

    const show = (v) => {
      if (!v) return '';
      const parts = Object.fromEntries(fmt('', { year: 'numeric', month: '2-digit', day: '2-digit' }).formatToParts(utc(v.y, v.m, v.d)).map((p) => [p.type, p.value]));
      return parts.day + '/' + parts.month + '/' + parts.year;
    };

    fields.forEach((input, i) => {
      const v = parseIso(input.value);
      values[i] = v;
      const h = el('input', { type: 'hidden', name: input.name, value: v ? iso(v.y, v.m, v.d) : '' });
      if (input.disabled) h.disabled = true;
      input.after(h);
      hidden[i] = h;
      input.removeAttribute('name');
      input.type = 'text';
      input.setAttribute('inputmode', 'numeric');
      input.setAttribute('dir', 'ltr');
      input.setAttribute('autocomplete', 'off');
      input.value = show(v);
      input.addEventListener('change', () => {
        const t = parseTyped(input.value);
        if (input.value.trim() === '') set(i, null);
        else if (t) set(i, t);
        else {
          // Kept as typed, so it can be put right; the form is not sent meanwhile (009 FR-035).
          values[i] = null;
          hidden[i].value = '';
          input.setCustomValidity(document.documentElement.dataset.msgDate || ' ');
        }
      });
    });
    root.dataset.enhanced = 'true';

    const set = (i, v) => {
      values[i] = v;
      fields[i].setCustomValidity('');
      hidden[i].value = v ? iso(v.y, v.m, v.d) : '';
      fields[i].value = show(v);
      hidden[i].dispatchEvent(new Event('change', { bubbles: true }));
    };

    // The calendar.
    const label = (fields[0].labels && fields[0].labels[0] && fields[0].labels[0].textContent) || '';
    const today = new Date();
    const T = { y: today.getFullYear(), m: today.getMonth(), d: today.getDate() };
    let view = { y: (values[0] || T).y, m: (values[0] || T).m };
    let active = 0;
    let opener = null;

    const scrim = el('div', { class: 'date-scrim', hidden: true });
    const pop = el('div', { class: 'date-pop', role: 'dialog', 'aria-label': label, 'data-both': mode === 'both' ? 'true' : null, hidden: true });
    root.append(scrim, pop);

    const cmp = (a, b) => (a.y - b.y) || (a.m - b.m) || (a.d - b.d);
    const same = (a, b) => a && b && cmp(a, b) === 0;

    const title = () => {
      const first1 = utc(view.y, view.m, 1);
      if (mode !== 'hijri') return fmt('', { month: 'long', year: 'numeric' }).format(first1);
      const f = hij({ month: 'long', year: 'numeric' });
      const a = f.format(first1), b = f.format(utc(view.y, view.m + 1, 0));
      return a === b ? a : a + ' – ' + b;
    };

    const render = (focusDay) => {
      pop.replaceChildren();
      const nav = (name, step, text) => el('button', { type: 'button', class: 'cal-nav', 'aria-label': text, 'data-step': step }, [icon(name)]);
      pop.append(el('div', { class: 'cal-head' }, [
        nav('chevron-left', -1, L('Prev')),
        el('div', { class: 'cal-title', 'aria-live': 'polite', text: title() }),
        nav('chevron-right', 1, L('Next')),
      ]));
      const grid = el('div', { class: 'cal-grid', role: 'group', 'aria-label': title() });
      for (let k = 0; k < 7; k++) {
        const wd = (first + k) % 7;
        grid.append(el('span', { class: 'cal-wd', 'aria-hidden': 'true', text: fmt('', { weekday: 'short' }).format(utc(2023, 0, 1 + wd)) }));
      }
      const lead = (utc(view.y, view.m, 1).getUTCDay() - first + 7) % 7;
      for (let k = 0; k < lead; k++) grid.append(el('span', { 'aria-hidden': 'true' }));
      const days = utc(view.y, view.m + 1, 0).getUTCDate();
      const [from, to] = values;
      for (let day = 1; day <= days; day++) {
        const v = { y: view.y, m: view.m, d: day };
        const dt = utc(v.y, v.m, day);
        const sel = same(v, from) || same(v, to);
        const inRange = range && from && to && cmp(v, from) > 0 && cmp(v, to) < 0;
        const main = mode === 'hijri' ? hij({ day: 'numeric' }).format(dt) : fmt('', { day: 'numeric' }).format(dt);
        const kids = [el('span', { class: 'cal-d', text: main })];
        // The Hijri day is painted by CSS from data-h, so the button's text is only the Gregorian day,
        // which the aria-label (full Gregorian and Hijri date) contains (WCAG 2.5.3 label in name).
        if (mode === 'both') kids.push(el('span', { class: 'cal-h', 'aria-hidden': 'true', 'data-h': hij({ day: 'numeric' }).format(dt) }));
        grid.append(el('button', {
          type: 'button', class: 'cal-day', 'data-d': day,
          'data-weekend': weekend.has(dt.getUTCDay()) ? 'true' : null,
          'data-today': same(v, T) ? 'true' : null,
          'data-in-range': inRange ? 'true' : null,
          'aria-pressed': sel ? 'true' : 'false',
          'aria-current': same(v, T) ? 'date' : null,
          // The name always contains the visible day (WCAG 2.5.3): the Hijri date leads in Hijri mode,
          // where the visible number is the Hijri day.
          'aria-label': mode === 'hijri'
            ? hij({ dateStyle: 'full' }).format(dt) + ' – ' + fmt('', { dateStyle: 'full' }).format(dt)
            : fmt('', { dateStyle: 'full' }).format(dt) + (mode === 'both' ? ' – ' + hij({ dateStyle: 'long' }).format(dt) : ''),
          tabindex: day === active ? '0' : '-1',
        }, kids));
      }
      pop.append(grid);
      if (focusDay) {
        const b = pop.querySelector('.cal-day[data-d="' + active + '"]');
        if (b) b.focus();
      }
    };

    const moveBy = (n) => {
      const t = utc(view.y, view.m, active + n);
      view = { y: t.getUTCFullYear(), m: t.getUTCMonth() };
      active = t.getUTCDate();
      render(true);
    };

    const shiftMonth = (n, keepFocus) => {
      const t = utc(view.y, view.m + n, 1);
      view = { y: t.getUTCFullYear(), m: t.getUTCMonth() };
      active = Math.min(active, utc(view.y, view.m + 1, 0).getUTCDate());
      render(false);
      if (keepFocus) {
        const b = pop.querySelector('.cal-nav[data-step="' + n + '"]');
        if (b) b.focus();
      }
    };

    const open = (button) => {
      opener = button;
      const cur = values[0] || T;
      view = { y: cur.y, m: cur.m };
      active = cur.d;
      render(true);
      pop.hidden = false;
      scrim.hidden = false;
      buttons.forEach((b) => b.setAttribute('aria-expanded', b === button ? 'true' : 'false'));
      const b = pop.querySelector('.cal-day[data-d="' + active + '"]');
      if (b) b.focus();
    };

    const close = (restore) => {
      pop.hidden = true;
      scrim.hidden = true;
      buttons.forEach((b) => b.setAttribute('aria-expanded', 'false'));
      if (restore && opener) opener.focus();
    };

    const buttons = fields.map((input, i) => {
      const b = el('button', { type: 'button', class: 'date-open', 'aria-label': L('Open'), 'aria-haspopup': 'dialog', 'aria-expanded': 'false', disabled: input.disabled }, [icon('calendar-days')]);
      input.closest('.field-wrap').append(b);
      b.addEventListener('click', () => (pop.hidden ? open(b) : close(true)));
      return b;
    });

    const pick = (day) => {
      const v = { y: view.y, m: view.m, d: day };
      if (!range) {
        set(0, v);
        close(true);
      } else if (!values[0] || values[1]) {
        set(0, v);
        set(1, null);
        active = day;
        render(true);
      } else if (cmp(v, values[0]) < 0) {
        set(0, v);
        active = day;
        render(true);
      } else {
        set(1, v);
        close(true);
      }
    };

    pop.addEventListener('click', (e) => {
      const day = e.target.closest('.cal-day');
      const step = e.target.closest('.cal-nav');
      if (day) pick(Number(day.dataset.d));
      else if (step) shiftMonth(Number(step.dataset.step), true);
    });

    pop.addEventListener('keydown', (e) => {
      const rtl = getComputedStyle(pop).direction === 'rtl';
      const side = rtl ? -1 : 1;
      const onDay = e.target.closest && e.target.closest('.cal-day');
      if (e.key === 'Escape') {
        e.preventDefault();
        close(true);
      } else if (onDay) {
        active = Number(onDay.dataset.d);
        const move = { ArrowRight: side, ArrowLeft: -side, ArrowDown: 7, ArrowUp: -7 }[e.key];
        if (move) { e.preventDefault(); moveBy(move); }
        else if (e.key === 'PageDown' || e.key === 'PageUp') { e.preventDefault(); shiftMonth(e.key === 'PageDown' ? 1 : -1, false); const b = pop.querySelector('.cal-day[data-d="' + active + '"]'); if (b) b.focus(); }
        else if (e.key === 'Home') { e.preventDefault(); moveBy(-((utc(view.y, view.m, active).getUTCDay() - first + 7) % 7)); }
        else if (e.key === 'End') { e.preventDefault(); moveBy(6 - ((utc(view.y, view.m, active).getUTCDay() - first + 7) % 7)); }
      } else if (e.key === 'Tab') {
        const f = [...pop.querySelectorAll('button:not([tabindex="-1"])')];
        const i = f.indexOf(document.activeElement);
        if (e.shiftKey && i <= 0) { e.preventDefault(); f[f.length - 1].focus(); }
        else if (!e.shiftKey && i === f.length - 1) { e.preventDefault(); f[0].focus(); }
      }
    });

    // Swipe to change month; in right-to-left layouts a swipe to the right goes forward.
    let x0 = null;
    pop.addEventListener('touchstart', (e) => { x0 = e.touches[0].clientX; }, { passive: true });
    pop.addEventListener('touchend', (e) => {
      if (x0 === null) return;
      const dx = e.changedTouches[0].clientX - x0;
      x0 = null;
      if (Math.abs(dx) < 50) return;
      const rtl = getComputedStyle(pop).direction === 'rtl';
      shiftMonth((dx > 0) === rtl ? 1 : -1, false);
    }, { passive: true });

    scrim.addEventListener('click', () => close(true));
    document.addEventListener('click', (e) => {
      if (!pop.hidden && !e.composedPath().includes(root)) close(false);
    });
  }

  const init = () => document.querySelectorAll('.date[data-date-picker]').forEach((r) => {
    try {
      enhance(r);
    } catch (_) {
      /* the native inputs keep working */
    }
  });
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
