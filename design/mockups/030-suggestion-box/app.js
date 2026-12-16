const $ = (s) => document.querySelector(s);
const digits = (n) => n.toLocaleString("ar-EG", { useGrouping: false });
function safe(s) {
  const span = document.createElement("span");
  span.textContent = s;
  return span.innerHTML;
}
let director = 0,
  closed = false;
const ideas = ar.items.map(([text, state, date, answer, fresh]) => ({
  text,
  state,
  date,
  answer,
  fresh,
}));
document.title = $("h1").textContent = ar.title;
$("#school").innerHTML =
  '<img width="29" alt="" src="../../../static/favicon.svg">' + ar.school;
function field(label, hint, button) {
  return `<form><label for="message">${label}</label>${director ? "" : `<p class="privacy"><svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="10" width="16" height="12" rx="3"/><path d="M7 10V7a5 5 0 0 1 10 0v3"/></svg>${ar.privacy}</p>`}
 <textarea dir="auto" required id="message" maxlength="1000" placeholder="${hint}"></textarea>
 ${director ? "" : `<small>${ar.note}</small>`}
 <footer><button>${button}</button><small dir="ltr"></small></footer></form>`;
}
function render(selected, notice = "") {
  $("nav").innerHTML =
    `<div class="wrap"><strong>${ar.people[director]}</strong><aside>${ar.demo}${ar.roles.map((r, i) => `<button aria-pressed="${i === director}">${r}</button>`).join("")}</aside></div>`;
  document.querySelectorAll("nav button").forEach(
    (b, i) =>
      (b.onclick = () => {
        if (i !== director) {
          director = i;
          closed = false;
          render();
        }
      }),
  );
  const list = ideas.filter((i) => !director || i.state >= 2 === closed);
  if (director && !closed) list.reverse();
  const idea =
    selected ?? (director ? list[0] : (list.find((i) => i.fresh) ?? list[0]));
  if (!director && selected) selected.fresh = false;
  const rows = list
    .map(
      (i) => `<details ${i === idea ? "open" : ""}>
 <summary><span class="line"><span class="state s${i.state}">${ar.states[i.state]}</span>${i.fresh && !director ? `<b>${ar.new}</b>` : ""}<small>${director ? ar.people[0] + " · " : ""}${i.date}</small></span><bdi>${safe(i.text)}</bdi></summary>
 ${i.answer ? `<blockquote><strong>${ar.reply}</strong><bdi>${safe(i.answer)}</bdi></blockquote>` : ""}
 ${director && !closed ? `<button class="select" aria-pressed="${i === idea}">${i === idea ? ar.selected : ar.choose}</button>` : ""}</details>`,
    )
    .join("");
  const queue = `<section>${director ? `<aside><button aria-pressed="${!closed}">${ar.open}</button><button aria-pressed="${closed}">${ar.closed}</button></aside>` : `<h2>${ar.mine}</h2>`}${rows || ar.empty}</section>`;
  const action = director
    ? !closed && idea
      ? `<article><strong>${ar.people[0]} · ${ar.roles[0]}</strong><p><bdi>${safe(idea.text)}</bdi></p>
 ${idea.state === 0 ? `<button id="review">${ar.study}</button>` : ""}
 <select aria-label="${ar.decision}"><option value="2">${ar.states[2]}</option><option value="3">${ar.states[3]}</option></select>
 ${field(ar.reply, ar.why, ar.save)}</article>`
      : ""
    : `<article>${field(ar.prompt, ar.hint, ar.send)}</article>`;
  $("main").innerHTML =
    (notice ? `<div role="status">${notice}</div>` : "") +
    (director ? queue + action : action + queue);
  document.querySelectorAll("section button[aria-pressed]").forEach(
    (b, i) =>
      (b.onclick = () => {
        closed = !!i;
        render();
      }),
  );
  document.querySelectorAll("details").forEach((d, i) => {
    d.ontoggle = () => {
      if (!director && d.open) {
        list[i].fresh = false;
        d.querySelector("b")?.remove();
      }
    };
    const pick = d.querySelector("button");
    if (pick) {
      d.after(pick);
      pick.onclick = () => {
        render(list[i]);
        $("select").focus();
      };
    }
  });
  if ($("#review"))
    $("#review").onclick = () => {
      idea.state = 1;
      document.querySelectorAll(".state")[list.indexOf(idea)].textContent =
        ar.states[1];
      $("#review").remove();
    };
  const input = $("textarea");
  if (!input) return;
  input.oninput = () => {
    $("footer small").textContent =
      digits(1000 - input.value.length) + " " + ar.remaining;
    input.setCustomValidity(input.value.trim() ? "" : ar.invalid);
  };
  input.oninput();
  $("form").onsubmit = (e) => {
    e.preventDefault();
    const text = input.value.trim();
    if (director) {
      Object.assign(idea, {
        answer: text,
        state: Number($("select").value),
        fresh: true,
      });
      ideas.splice(ideas.indexOf(idea), 1);
      ideas.unshift(idea);
      closed = true;
      render(idea, ar.saved);
    } else {
      ideas.unshift({ text, state: 0, date: ar.today });
      render(ideas[0], ar.sent);
    }
    window.scrollTo(0, 0);
  };
}
render();
