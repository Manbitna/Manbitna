const t = ar,
  $ = (s) => document.querySelector(s),
  dialog = $("dialog");
const esc = (s) =>
  String(s)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll('"', "&quot;");
const icon = (id) => `<svg aria-hidden="true"><use href="#i-${id}"/></svg>`;
const btn = (action, label, id, cls = "") =>
  `<button type="button" class="${cls}" data-action="${action}">${id ? icon(id) : ""}${label}</button>`;
const avatar = (name, n = 0) =>
  `<span class="avatar c${n % 5}">${esc(name[0])}</span>`;
const line = (name, text, time, n = 0) => ({ name, text, time, n });
const question = (i, q, a, v, time, by, official) => ({
  ...line(t.names[i], q, time, i + 1),
  v,
  answers: [{ ...line(by, a, i ? "09:36" : "09:12", i ? 4 : 0), official }],
});
const room = (name, id, desc, count, msg, time, unread = 0) => ({
  name,
  id,
  desc,
  count,
  unread,
  time,
  room: true,
  posts: [line(t.names[1], msg, time, 2)],
});
const notice = (name, text, time, both) => ({
  name,
  text,
  time,
  both,
  id: "bell",
  author: t.director,
  role: t.directorRole,
  desc: t.audience,
  posts: [],
  personal: [],
});
const trip = {
  ...notice(t.trip, t.body, "09:36", true),
  posts: [
    question(0, t.q1, t.a1, 12, "09:04", t.director, true),
    question(2, t.q2, t.a2, 5, "09:24", t.names[3], false),
  ],
};
const team = {
  ...room(t.team, "users", t.teamDesc, 14, "", "09:32", 3),
  posts: t.messages.map((m, i) =>
    line(
      [t.names[1], t.names[0], t.me, t.names[2]][i],
      m,
      ["09:12", "09:17", "09:21", "09:32"][i],
      [2, 1, 0, 3][i],
    ),
  ),
  votes: [6, 3],
};
const items = [
  trip,
  team,
  room(t.teachers, "graduation-cap", t.audience, 32, t.teachersMsg, "09:15", 2),
  notice(t.meeting, t.meetingMsg, "08:30", false),
  room(t.library, "book-open", t.types[3], 8, t.libraryMsg, t.yesterday),
  room(t.families, "school", t.types[2], 28, t.familyMsg, t.yesterday),
  room(t.club, "book-open", t.types[3], 12, t.clubMsg, t.yesterday),
];
items[5].posts[0].name = t.guardian;
const workshop = {
  ...notice(t.workshop, t.workshopText, "09:20", true),
  mine: true,
  author: t.me,
  role: t.role,
  desc: t.types[3],
  posts: [{ ...line(t.names[0], t.workshopQ, "09:24", 1), v: 3, answers: [] }],
  personal: [line(t.names[1], t.workshopPrivate, "09:25", 2)],
};
items.splice(2, 0, workshop);
let nextId = 0,
  current = trip,
  filter = 0,
  privateMode = false,
  parent = -1;
const drafts = new Map(),
  key = () => [(current.uid ??= nextId++), privateMode, parent].join("/");
document.title = t.school + " · " + t.title;
$("header").innerHTML =
  `<img src="../../../brand/export/mark.svg" alt=""><strong>${t.school}</strong><span class="divider"></span><b>${t.title}</b><div class="grow"></div>${avatar(t.me)}<div>${t.me}<small>${t.role}</small></div>`;
$("#tools").innerHTML =
  `<div class="row"><h1>${t.title}</h1>${btn("new", t.create, "plus", "primary")}</div><label class="search">${icon("search")}<input type="search" placeholder="${t.find}" aria-label="${t.find}"></label><div class="tabs"></div>`;
const norm = (s) =>
  s
    .normalize("NFD")
    .replace(/[\u064b-\u065fـ]/g, "")
    .replace(/ى/g, "ي")
    .replace(/ة/g, "ه")
    .toLowerCase();
function list() {
  $(".tabs").innerHTML = t.filters
    .map((f, i) => btn("filter-" + i, f, null, i === filter ? "on" : ""))
    .join("");
  const query = norm($("input").value.trim());
  $("nav").innerHTML =
    items
      .map((x, i) => {
        if (filter && filter !== (x.room ? 2 : 1)) return "";
        const match = x.posts.find((p) => norm(p.text).includes(query));
        if (
          !norm(
            x.name + " " + (x.author || "") + " " + (x.text || ""),
          ).includes(query) &&
          !match
        )
          return "";
        const excerpt =
          query && match
            ? match.text
            : x.room
              ? x.posts.at(-1)?.text || x.desc
              : x.mine
                ? t.sent
                : x.role;
        return btn(
          "open-" + i,
          `<span class="tile c${x.room ? (i % 4) + 1 : 5}">${icon(x.id)}</span><span class="grow"><b>${esc(x.name)}</b><small>${esc(excerpt)}</small></span><span class="meta">${x.time}${x.unread ? `<em aria-label="${t.newMsg}">${x.unread}</em>` : ""}</span>`,
          null,
          "entry " + (x === current ? "selected" : ""),
        );
      })
      .join("") || `<p>${t.none}</p>`;
}
$("input").oninput = list;
const author = (p) =>
  `<div class="by">${avatar(p.name, p.n)}<b>${esc(p.name)}</b>${p.official ? `<strong>${icon("shield-check")}${t.official}</strong>` : ""}<small>${p.time}</small></div>`;
function post(p, i) {
  return `<article>${author(p)}<div class="indent"><p>${esc(p.text)}</p><div class="actions">${btn("like-" + i, t.useful + " · " + (p.v + Number(!!p.liked)), "circle-check", p.liked ? "on" : "")}${current.closed ? "" : btn("reply-" + i, t.reply, "reply")}</div>
 ${p.answers.map((a) => `<div class="answer ${a.official ? "verified" : ""}">${author(a)}<p>${esc(a.text)}</p></div>`).join("")}</div></article>`;
}
function bubble(p, i) {
  const own = p.name === t.me;
  return `<div class="bubble ${own ? "own" : ""}">${author(p)}${p.quote ? `<blockquote>${esc(p.quote)}</blockquote>` : ""}<p>${esc(p.text)}</p>${privateMode ? "" : `<div class="actions">${btn("reply-" + i, t.reply, "reply")}${btn("like-" + i, t.react + (p.liked ? " ✓" : ""), null, p.liked ? "on" : "")}</div>`}</div>`;
}
function poll() {
  const total = team.votes.reduce((a, b) => a + b);
  return `<div class="poll"><b>${t.poll}</b>${t.options.map((o, i) => `<button data-action="vote-${i}" style="--pct:${(team.votes[i] / total) * 100}%" class="${i === team.vote ? "chosen" : ""}">${o} ${i === team.vote ? icon("check") : ""}<b>${team.votes[i]}</b></button>`).join("")}<small>${t.votes} · ${total}　${team.vote == null ? t.vote : t.voted}</small></div>`;
}
function render(bottom = false) {
  list();
  const x = current,
    chat = x.room,
    posts = privateMode ? x.personal : x.posts;
  const scroll = $(".stream")?.scrollTop || 0;
  const top = `<div class="bar">${btn("back", icon("arrow-right"), null, "back")}<span class="tile c${chat ? 2 : 5}">${icon(x.id)}</span><div class="grow"><b>${chat ? esc(x.name) : x.author + " · " + x.role}</b><small>${chat ? x.count + " " + t.people + " · " + esc(x.desc) : t.to + " " + esc(x.desc) + " · " + t.today + " " + x.time}</small></div>${chat ? btn("mute", x.muted ? t.unmute : t.mute, "bell", x.muted ? "on" : "") : x.mine && x.both && !x.closed ? btn("stop", t.stop, "lock") : ""}</div>`;
  const hero = chat
    ? x === team
      ? `<div class="pin">${icon("info")}<b>${t.pin}</b> · ${t.pinned}</div>`
      : x.name === t.families
        ? `<div class="pin">${t.familyWarning}</div>`
        : ""
    : `<div class="hero ${x === trip ? "trip" : ""}"><h2>${esc(x.name)}</h2><p>${esc(x.text)}</p>${x === trip ? `<div class="facts">${icon("calendar")}${t.date}　${icon("clock")}<bdi>${t.time}</bdi></div>` : ""}</div>
 <div class="modes">${x.both ? btn("public", t.discussion + " (" + x.posts.reduce((a, p) => a + 1 + p.answers.length, 0) + ")", "message-circle", privateMode ? "" : "active") : ""}${btn("private", x.mine ? t.myReplies : t.private, "lock", privateMode ? "active" : "")}${!x.both ? `<small>${t.privateOnly}</small>` : ""}</div>`;
  const recipient = x.mine
    ? x.personal[0]?.name
    : x.author === t.director
      ? t.office
      : x.author;
  const body =
    privateMode && !recipient
      ? `<p class="empty">${t.emptyPrivate}</p>`
      : privateMode
        ? `<div class="privacy"><b>${icon("lock")} ${t.privateTo} ${recipient}</b><p>${t.review}</p></div>`
        : "";
  const send = chat ? t.chatSend : privateMode ? t.privateSend : t.publicSend;
  const composer =
    privateMode && !recipient
      ? ""
      : x.closed && !privateMode
        ? `<footer>${t.closed}</footer>`
        : `<footer class="${privateMode ? "secret" : ""}">${parent >= 0 ? `<div class="row"><small>${t.replying} ${esc(posts[parent].name)} · ${esc(posts[parent].text.slice(0, 55))}</small>${btn("cancel", t.cancel, "x")}</div>` : ""}
 <form id="send"><textarea rows="1" required maxlength="2000" placeholder="${parent >= 0 ? (x.mine ? t.respond : t.answer) : chat ? t.message : privateMode ? t.whisper : t.ask}">${esc(drafts.get(key()) || "")}</textarea><button class="primary">${icon(privateMode ? "lock" : "send")}${send}</button></form>
 ${chat ? "" : `<small>${icon(privateMode ? "lock" : "eye")}${privateMode ? t.privateTo + " " + recipient : t.visible}</small>`}</footer>`;
  $("section").innerHTML =
    top +
    `<div class="stream ${chat ? "chat" : ""}"><div class="inner">${hero}${body}${posts.map((p, i) => (chat || privateMode ? bubble : post)(p, i) + (x === team && i === 3 ? poll() : "")).join("")}${!posts.length && !privateMode ? `<p class="empty">${chat ? t.first : t.start}</p>` : ""}</div></div>` +
    composer;
  const stream = $(".stream");
  stream.scrollTop = bottom ? stream.scrollHeight : scroll;
  if ($("#send")) {
    $("textarea").oninput = (e) => drafts.set(key(), e.target.value);
    $("#send").onsubmit = (e) => {
      e.preventDefault();
      const text = $("textarea").value.trim();
      if (!text) return;
      const msg = line(t.me, text, t.now);
      if (parent >= 0 && !chat)
        posts[parent].answers.push({ ...msg, official: x.mine });
      else
        posts.push({
          ...msg,
          quote: parent >= 0 ? posts[parent].text : null,
          v: 0,
          answers: [],
        });
      const target = parent;
      drafts.delete(key());
      parent = -1;
      render(true);
      if (target >= 0 && !chat)
        document
          .querySelectorAll("article")
          [target].scrollIntoView({ block: "end" });
    };
  }
}
function openItem(x) {
  current = x;
  x.unread = 0;
  parent = -1;
  privateMode = !x.room && !x.both;
  document.body.classList.add("detail");
  render();
  $(".stream").scrollTop = 0;
}
function modal(title, html) {
  dialog.innerHTML = `<div class="row"><h2>${title}</h2>${btn("dismiss", t.close, "x")}</div>${html}`;
  if (!dialog.open) dialog.showModal();
}
function create(chat) {
  modal(
    chat ? t.group : t.notice,
    `<form id="create"><label>${chat ? t.label : t.subject}<input name="name" required maxlength="65"></label>
 ${chat ? "" : `<label>${t.content}<textarea name="body" required maxlength="1200"></textarea></label>`}
 <b>${t.segments}</b>${t.types.map((v, i) => `<label class="option"><input type="checkbox" name="seg" value="${i}">${v}</label>`).join("")}
 <div class="pin">${t.reach} · <b id="reach">0</b></div>
 ${chat ? `<small>${t.mod} · ${t.me}　${t.hint}</small>` : `<b>${t.policy}</b><label class="option"><input type="radio" name="policy" checked>${t.only}</label><label class="option"><input type="radio" name="policy" value="both">${t.both}</label>`}
 <p role="alert"></p><button class="primary">${chat ? t.make : t.publish}</button></form>
 ${chat ? btn("partner", t.partner + " · " + t.preview, "globe", "future") : ""}`,
  );
  const f = $("#create");
  let count = 0,
    desc = "";
  f.onchange = () => {
    const selected = new FormData(f).getAll("seg");
    desc = selected.map((i) => t.types[i]).join("، ");
    count = new Set(
      selected.flatMap((i) =>
        Array.from(
          { length: [10, 8, 27, 7][i] },
          (_, j) => [0, 6, 14, 41][i] + j,
        ),
      ),
    ).size;
    $("#reach").textContent = count;
  };
  f.onsubmit = (e) => {
    e.preventDefault();
    const data = new FormData(f),
      name = data.get("name").trim(),
      body = data.get("body")?.trim();
    if (!count || !name || (!chat && !body))
      return ($("[role=alert]").textContent = count ? t.required : t.choose);
    const x = chat
      ? { ...room(name, "users", desc, count + 1, "", t.now), posts: [] }
      : {
          ...notice(name, body, t.now, data.get("policy") === "both"),
          mine: true,
          author: t.me,
          role: t.role,
          desc,
        };
    items.unshift(x);
    dialog.close();
    filter = 0;
    $("input").value = "";
    openItem(x);
  };
}
document.addEventListener("click", (e) => {
  const action = e.target.closest("button")?.dataset.action;
  if (!action) return;
  const [a, k] = action.split("-"),
    i = Number(k),
    x = current;
  switch (a) {
    case "new":
      return modal(
        t.newTitle,
        btn("group", t.group, "users", "choice") +
          btn("notice", t.notice, "bell", "choice"),
      );
    case "group":
    case "notice":
      return create(a === "group");
    case "partner":
      return modal(
        t.partner,
        t.steps.map(([h, p]) => `<h3>${h}</h3><p>${p}</p>`).join("") +
          `<div class="pin">${t.unavailable}</div>`,
      );
    case "dismiss":
      return dialog.close();
    case "filter":
      filter = i;
      return list();
    case "back":
      return document.body.classList.remove("detail");
    case "open":
      return openItem(items[i]);
    case "private":
    case "public":
      privateMode = a === "private";
      parent = -1;
      render();
      $(".stream").scrollTop = 0;
      return;
    case "mute":
      x.muted = !x.muted;
      break;
    case "stop":
      x.closed = true;
      parent = -1;
      break;
    case "reply":
    case "cancel":
      parent = a === "reply" ? i : -1;
      render();
      return $("textarea").focus();
    case "like":
      x.posts[i].liked = !x.posts[i].liked;
      break;
    case "vote":
      if (x.vote != null) x.votes[x.vote]--;
      x.vote = i;
      x.votes[i]++;
      break;
  }
  render();
});
render();
