(() => {
  let room = document.querySelector("#voice-session[data-live-admit]");
  if (!room || room.dataset.ended === "true") return;

  const live = {
    client: null,
    admission: null,
    busy: false,
    epoch: 0,
    message: "",
    reconnect: false,
    playbackBlocked: false,
    takeover: null,
    microphone: false,
    // The admission to restore after an interruption; null once the user or the room ended it.
    wanted: null,
    attempt: 0,
  };
  let retryTimer;
  // 052 FR-021: away means this room is hidden while audio continues. The server holds the deadline;
  // these timers only warn and leave on the same schedule (30 and 32 minutes).
  const AWAY_WARNING = 30 * 60000;
  const AWAY_EXPIRY = 32 * 60000;
  const title = document.title;
  let sequence = Date.now();
  let hiddenSince = 0;
  let warningTimer;
  let expiryTimer;

  function send(path, fields) {
    fetch(path, {
      method: "POST", mode: "same-origin", keepalive: true,
      body: new URLSearchParams({ child: room.dataset.child, generation: String(live.admission.generation), ...fields }),
    }).catch(() => {});
  }

  function report() {
    if (live.admission) send(room.dataset.livePresence, { view: document.hidden ? "away" : "visible", sequence: String(++sequence) });
  }

  function leaveSeat() {
    const action = room.querySelector("form[data-live-controls]")?.action || location.href;
    if (live.admission) send(action, { command: "leave" });
    giveUp();
  }

  function expire() {
    if (!live.admission) return;
    leaveSeat();
    stop("awayExpired");
  }

  function watchAway() {
    clearTimeout(warningTimer);
    clearTimeout(expiryTimer);
    if (!document.hidden || !live.admission) {
      // Timers may not have run while the device slept.
      if (hiddenSince && Date.now() - hiddenSince >= AWAY_EXPIRY) expire();
      hiddenSince = 0;
      document.title = title;
      return;
    }
    hiddenSince ||= Date.now();
    warningTimer = setTimeout(() => {
      document.title = labels.awayWarning;
      live.message = "awayWarning";
      display();
    }, Math.max(0, hiddenSince + AWAY_WARNING - Date.now()));
    expiryTimer = setTimeout(expire, Math.max(0, hiddenSince + AWAY_EXPIRY - Date.now()));
  }

  setInterval(() => { if (!document.hidden) report(); }, 30000);
  const labels = room.querySelector("[data-live-labels]").dataset;
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  let core;
  let audioContext;
  let refreshTimer;
  let meterTimer;
  const meters = new Map();

  function loadCore() {
    if (!core) {
      core = new Promise((resolve, reject) => {
        const script = document.createElement("script");
        script.src = "/js/vendor/realtimekit-2.2.0/browser.js";
        script.integrity = "sha384-Hl7G7VjcCICnlMlizaZVbcB1wLZWgdYYSdAigYnePeHkIntFN2gP7SkDcLF+d0OA";
        script.onload = () => window.RealtimeKitClient ? resolve(window.RealtimeKitClient) : reject();
        script.onerror = () => { script.remove(); reject(); };
        document.head.append(script);
      }).catch(() => { core = null; throw new Error("SDK load failed"); });
    }
    return core;
  }

  function display() {
    const panel = room.querySelector("[data-live-ui]");
    if (!panel) return;
    panel.hidden = false;
    const connected = Boolean(live.admission);
    const status = panel.querySelector("[data-live-status]");
    status.textContent = labels[live.message] || "";
    status.hidden = !status.textContent;
    panel.querySelector("[data-live-join]").hidden = connected || live.reconnect || live.takeover !== null;
    panel.querySelector("[data-live-reconnect]").hidden = connected || !live.reconnect || live.takeover !== null;
    panel.querySelector("[data-live-takeover]").hidden = live.takeover === null;
    panel.querySelector("[data-live-play]").hidden = !connected || !live.playbackBlocked;
    panel.querySelector("[data-live-meter]").hidden = !connected || !audioContext || reducedMotion.matches;
    const hostMic = panel.querySelector("[data-live-host-mic]");
    if (hostMic) {
      hostMic.hidden = !connected;
      hostMic.textContent = live.microphone ? hostMic.dataset.mute : hostMic.dataset.unmute;
    }
    panel.querySelectorAll("button").forEach(button => { button.disabled = live.busy; });
    room.querySelectorAll("[data-live-controls]").forEach(control => { control.hidden = !connected && !live.wanted; });
  }

  function stop(message = "", keepContext = false) {
    const client = live.client;
    live.client = live.admission = null;
    live.microphone = live.playbackBlocked = false;
    live.message = message;
    if (message) live.reconnect = true;
    clearTimeout(meterTimer);
    for (const { source } of meters.values()) source.disconnect();
    meters.clear();
    if (audioContext && !keepContext) {
      audioContext.close().catch(() => {});
      audioContext = null;
    }
    if (client) {
      client.self.audioTrack?.stop();
      client.leave().catch(() => {});
    }
    display();
  }

  // 052 FR-014: retry with bounded backoff while online; recovery asks for the generation this device
  // held, so a newer device answers with a takeover prompt instead of being replaced.
  function retry() {
    clearTimeout(retryTimer);
    if (!live.wanted || !navigator.onLine || live.takeover !== null || room.dataset.ended === "true") return;
    const delay = 1000 * 2 ** Math.min(live.attempt, 4);
    retryTimer = setTimeout(() => {
      if (live.busy) return retry();
      live.attempt++;
      run(() => connect("reconnect", live.wanted));
    }, delay);
  }

  function giveUp() {
    clearTimeout(retryTimer);
    live.wanted = null;
    live.attempt = 0;
  }

  function interrupt() {
    stop("interrupted");
    retry();
  }

  function meter() {
    clearTimeout(meterTimer);
    const client = live.client;
    if (!live.admission || !client || !audioContext || reducedMotion.matches || document.hidden) return;
    const remote = client.participants.audioSubscribed.toArray();
    const tracks = remote.filter(p => p.audioEnabled).map(p => p.audioTrack);
    if (live.microphone) tracks.push(client.self.audioTrack);
    const active = new Set(tracks.filter(track => track?.readyState === "live"));
    for (const [track, { source }] of meters) {
      if (!active.has(track)) {
        source.disconnect();
        meters.delete(track);
      }
    }
    let peak = 0;
    for (const track of active) {
      if (!meters.has(track)) {
        const source = audioContext.createMediaStreamSource(new MediaStream([track]));
        const analyser = audioContext.createAnalyser();
        analyser.fftSize = 256;
        source.connect(analyser);
        meters.set(track, { source, analyser, bytes: new Uint8Array(analyser.fftSize) });
      }
      const { analyser, bytes } = meters.get(track);
      analyser.getByteTimeDomainData(bytes);
      const power = bytes.reduce((sum, byte) => sum + ((byte - 128) / 128) ** 2, 0) / bytes.length;
      peak = Math.max(peak, Math.sqrt(power));
    }
    const canvas = room.querySelector("[data-live-meter]");
    const ctx = canvas?.getContext("2d");
    if (ctx) {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = getComputedStyle(canvas).color;
      for (let index = 0; index < 9; index++) {
        const height = 3 + Math.min(1, peak * 5) * (26 - Math.abs(index - 4) * 4);
        ctx.fillRect(index * 15, (32 - height) / 2, 5, height);
      }
    }
    meterTimer = setTimeout(meter, 100);
  }

  async function playback() {
    const client = live.client;
    if (!client) return;
    try {
      await client.audio.play();
      if (live.client === client) live.playbackBlocked = false;
    } catch {
      if (live.client === client) live.playbackBlocked = true;
    }
    display();
  }

  function replaceRoom(next) {
    if (next.isEqualNode(room)) return;
    const focused = document.activeElement;
    const focusOwned = room.contains(focused);
    const focus = focusOwned && Array.from(next.querySelectorAll("a[href],button")).find(item =>
      item.tagName === focused.tagName && item.name === focused.name && item.value === focused.value
      && item.getAttribute("href") === focused.getAttribute("href")
      && item.form?.elements.pupil?.value === focused.form?.elements.pupil?.value);
    room.replaceWith(next);
    room = next;
    const over = room.dataset.ended === "true";
    if (over) giveUp();
    if (live.admission && (over || room.dataset.joined !== "true"
      || Number(room.dataset.generation) !== live.admission.generation)) {
      giveUp();
      stop(over ? "" : "interrupted");
    } else if (live.admission && room.dataset.host !== "true" && live.admission.maySpeak
      && room.dataset.pupilSpeaking !== "true") {
      interrupt();
    }
    display();
    if (focusOwned) (focus || document.getElementById("main"))?.focus({ preventScroll: true });
  }

  async function updateFrom(response, epoch) {
    if (epoch !== live.epoch) return;
    if (response.redirected && new URL(response.url).pathname !== location.pathname) {
      stop();
      location.assign(response.url);
      return;
    }
    if ([401, 403, 404, 410].includes(response.status)) {
      giveUp();
      stop();
      location.reload();
      return;
    }
    if (!response.ok && response.status !== 409) throw new Error("Room unavailable");
    const page = new DOMParser().parseFromString(await response.text(), "text/html");
    const next = page.querySelector("#voice-session");
    if (!next) throw new Error("Room missing");
    if (epoch === live.epoch && !room.querySelector("dialog[open],dialog:target")) replaceRoom(next);
  }

  async function refresh() {
    clearTimeout(refreshTimer);
    if (room.dataset.ended === "true") return;
    if (!live.busy && !room.querySelector("dialog[open],dialog:target")) {
      const epoch = live.epoch;
      try {
        const response = await fetch(room.dataset.voiceRefresh, {
          cache: "no-store", mode: "same-origin", signal: AbortSignal.timeout(12000),
        });
        if (!live.busy) await updateFrom(response, epoch);
      } catch {
        if (epoch === live.epoch && live.admission) interrupt();
      }
    }
    if (room.dataset.ended !== "true") refreshTimer = setTimeout(refresh, 8000);
  }

  function post(path, body) {
    return fetch(path, {
      method: "POST", cache: "no-store", mode: "same-origin", body,
      signal: AbortSignal.timeout(15000),
    });
  }

  function prepareMeter() {
    if (reducedMotion.matches || !window.AudioContext) return;
    try {
      if (!audioContext) audioContext = new AudioContext();
      audioContext.resume().catch(() => {});
    } catch {
      audioContext = null;
    }
  }

  async function connect(command, held) {
    let candidate;
    const body = new URLSearchParams({
      command, child: room.dataset.child,
      generation: command === "takeover" ? String(live.takeover) : String(held ?? room.dataset.generation),
    });
    try {
      prepareMeter();
      live.message = "connecting";
      display();
      if (room.dataset.host === "true" && room.dataset.state === "preparing") {
        try {
          const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
          stream.getTracks().forEach(track => track.stop());
        } catch {
          live.message = "microphone";
          return;
        }
      }
      const SDK = await loadCore();
      const response = await post(room.dataset.liveAdmit, body);
      if (response.status === 409) {
        const problem = await response.json();
        if (problem.code === "takeover_required" && Number.isSafeInteger(problem.generation)) {
          giveUp();
          live.takeover = problem.generation;
          live.message = "takeover";
          return;
        }
        live.message = "conflict";
        retry();
        return;
      }
      // Access or the broadcast is gone: show the server's answer instead of retrying.
      if ([401, 403, 404, 410].includes(response.status)) {
        giveUp();
        location.reload();
        return;
      }
      if (!response.ok) throw new Error("Admission refused");
      const { token, generation, maySpeak } = await response.json();
      if (typeof token !== "string" || !token || !Number.isSafeInteger(generation)) throw new Error("Invalid admission");
      stop("connecting", true);
      candidate = await SDK.init({
        authToken: token,
        defaults: { audio: false, video: false },
        modules: { chat: false, poll: false, pip: false, stage: false, plugin: false,
          tracing: false, recording: false, livestream: false, connectedMeetings: false },
      });
      live.client = candidate;
      let joined = false;
      const interrupted = () => { if (live.client === candidate) interrupt(); };
      candidate.self.on("roomLeft", interrupted);
      candidate.self.on("autoplayError", () => {
        if (live.client === candidate) { live.playbackBlocked = true; display(); }
      });
      candidate.meta.on("socketConnectionUpdate", state => {
        if (joined && (state.state !== "connected" || state.reconnected)) interrupted();
      });
      await candidate.join();
      joined = true;
      if (live.client !== candidate) return;
      const confirmation = new URLSearchParams({
        child: room.dataset.child, generation: String(generation),
      });
      let confirmed;
      for (let attempt = 0; attempt < 4 && live.client === candidate; attempt++) {
        confirmed = await post(room.dataset.liveConnected, confirmation);
        if (confirmed.status !== 409) break;
        await new Promise(resolve => setTimeout(resolve, 350));
      }
      if (!confirmed?.ok || confirmed.redirected) throw new Error("Connection unconfirmed");
      if (live.client !== candidate) return;
      live.admission = { generation, maySpeak: maySpeak === true };
      live.reconnect = false;
      live.takeover = null;
      live.wanted = generation;
      live.attempt = 0;
      live.message = "connected";
      report();
      watchAway();
      if (command === "accept" && live.admission.maySpeak) {
        try {
          await candidate.self.enableAudio();
          if (live.client === candidate) live.microphone = candidate.self.audioEnabled;
        } catch {
          if (live.client === candidate) live.message = "microphone";
        }
      }
      await playback();
      meter();
    } catch {
      stop("unavailable");
      retry();
    }
  }

  async function run(task) {
    if (live.busy) return;
    live.busy = true;
    ++live.epoch;
    display();
    try {
      await task();
    } finally {
      live.busy = false;
      display();
      refresh();
    }
  }

  document.addEventListener("click", event => {
    const button = event.target.closest("button, a");
    if (!button || !room.contains(button)) return;
    if (button.matches("[data-live-join], [data-live-reconnect]")) {
      clearTimeout(retryTimer);
      run(() => connect(room.dataset.joined === "true" ? "reconnect" : "join"));
    } else if (button.matches("[data-live-takeover]")) {
      run(() => connect("takeover"));
    } else if (button.matches("[data-live-play]")) {
      playback();
    } else if (button.matches("[data-live-host-mic]")) {
      run(async () => {
        const client = live.client;
        if (!client || !live.admission?.maySpeak) return;
        try {
          if (live.microphone) await client.self.disableAudio();
          else await client.self.enableAudio();
          if (live.client === client) live.microphone = client.self.audioEnabled;
        } catch {
          if (live.client === client) live.message = "microphone";
        }
      });
    } else if (button.matches("[data-live-refresh]")) {
      event.preventDefault();
      refresh();
    }
  });

  document.addEventListener("submit", event => {
    if (!room.contains(event.target) || event.target.method !== "post") return;
    event.preventDefault();
    const form = event.target;
    const body = new URLSearchParams(new FormData(form, event.submitter));
    const command = body.get("command");
    if (command === "accept") {
      run(() => connect("accept"));
    } else {
      run(async () => {
        if (command === "leave" || command === "end") { giveUp(); stop(); }
        if (command === "mute" && live.client) {
          live.client.self.audioTrack?.stop();
          live.microphone = false;
          await live.client.self.disableAudio().catch(() => {});
        }
        try {
          const response = await post(form.action, body);
          room.querySelector("dialog[open]")?.close();
          await updateFrom(response, live.epoch);
        } catch {
          live.message = "unavailable";
        }
      });
    }
  });

  window.addEventListener("pagehide", () => { leaveSeat(); stop(); });
  window.addEventListener("offline", () => {
    clearTimeout(retryTimer);
    if (live.admission) stop("interrupted");
  });
  window.addEventListener("online", () => { live.attempt = 0; retry(); });
  document.addEventListener("visibilitychange", () => {
    watchAway();
    report();
    if (live.message === "awayWarning" && !document.hidden) { live.message = "connected"; display(); }
    if (!document.hidden) { refresh(); meter(); }
  });
  reducedMotion.addEventListener("change", () => { display(); meter(); });
  display();
  refreshTimer = setTimeout(refresh, 8000);
})();
