/* Section tabs on one line (046 FR-007): the ones that do not fit go under «المزيد». Without this
   script they wrap, so nothing is ever out of reach. `nav::tabs` loads it. */
(() => {
  // Phones keep one row that scrolls, as the apps (050 FR-031).
  const phone = matchMedia("(max-width: 599px)");
  const fit = () => document.querySelectorAll("nav.tabs").forEach((nav) => {
    if (phone.matches) return nav.querySelector("[data-selected]")?.scrollIntoView({ block: "nearest", inline: "center" });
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
    const wide = () => [...nav.children].reduce((w, c) => w + c.offsetWidth, 0) > nav.clientWidth;
    for (let i = nav.mbTabs.length - 1; i >= 0 && wide(); i--) {
      if (!nav.mbTabs[i].hasAttribute("data-selected")) more.lastChild.prepend(nav.mbTabs[i]);
    }
    more.hidden = !more.lastChild.childElementCount;
    if (wide()) nav.dataset.fit = "tight";
  });
  // A nav changes height when its text grows, which no resize event says.
  const tabs = new ResizeObserver(fit);
  document.querySelectorAll("nav.tabs").forEach((nav) => tabs.observe(nav));
})();
