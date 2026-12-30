/* Section tabs on one line (046 FR-007): the ones that do not fit go under «المزيد». Without this
   script they wrap, so nothing is ever out of reach. `nav::tabs` loads it. */
(() => {
  const fit = () => document.querySelectorAll("nav.tabs").forEach((nav) => {
    const label = nav.closest("[data-more]")?.dataset.more;
    if (!label) return;
    nav.mbTabs ||= [...nav.querySelectorAll(".tab")];
    let more = nav.querySelector(".tab-more");
    if (!more) {
      more = document.createElement("details");
      more.className = "tab-more";
      more.innerHTML = '<summary class="tab"></summary><div></div>';
      more.firstChild.textContent = label;
    }
    nav.dataset.fit = "";
    nav.append(...nav.mbTabs, more);
    more.hidden = false;
    // Unrounded widths: rounded ones can add up to a fit that overflows by part of a pixel.
    const wide = () => [...nav.children].reduce((w, c) => w + c.getBoundingClientRect().width, 0) > nav.getBoundingClientRect().width;
    for (let i = nav.mbTabs.length - 1; i >= 0 && wide(); i--) {
      if (!nav.mbTabs[i].hasAttribute("data-selected")) more.lastChild.prepend(nav.mbTabs[i]);
    }
    more.hidden = !more.lastChild.childElementCount;
    if (wide()) nav.dataset.fit = "tight";
  });
  // A nav changes height when its text grows, which no resize event says.
  // A frame later: moving tabs inside the callback makes the browser raise «ResizeObserver loop».
  const tabs = new ResizeObserver(() => requestAnimationFrame(fit));
  // The tabs too: a count that arrives after the page widens one without resizing the nav.
  document.querySelectorAll("nav.tabs, nav.tabs .tab").forEach((el) => tabs.observe(el));
})();
