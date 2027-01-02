// Resize and orient portraits (file or camera) before posting the form.
const processingPhotos = new WeakMap();
const waitingForPhoto = new WeakSet();
const activeStreams = new WeakMap();
const initedPickers = new WeakSet();
const initedInvites = new WeakSet();

const isMobile = () =>
  matchMedia("(pointer: coarse)").matches || (navigator.maxTouchPoints > 0 && innerWidth < 900);

async function encodeSource(source, width, height) {
  if (!width || !height) throw new Error();
  const scale = Math.min(1, 384 / Math.max(width, height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext("2d", { alpha: false });
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(source, 0, 0, canvas.width, canvas.height);
  const jpeg = await new Promise(resolve => canvas.toBlob(resolve, "image/jpeg", 0.82));
  if (!jpeg || jpeg.size > 96 * 1024 || jpeg.type !== "image/jpeg") throw new Error();
  return {
    file: new File([jpeg], "portrait.jpg", { type: jpeg.type }),
    dataUrl: canvas.toDataURL("image/jpeg", 0.82),
  };
}

async function prepareProfilePhoto(file) {
  if (file.size > 20 * 1024 * 1024) throw new Error();
  const image = new Image();
  image.src = await new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
  await image.decode();
  return encodeSource(image, image.naturalWidth, image.naturalHeight);
}

function showError(picker, message) {
  const el = picker.querySelector("[data-photo-error]");
  if (!el) return;
  el.textContent = message || "";
  el.hidden = !message;
}

function showPreview(picker, dataUrl) {
  const wrap = picker.querySelector("[data-photo-preview]");
  const img = wrap?.querySelector("img");
  if (!wrap || !img) return;
  if (dataUrl) {
    img.src = dataUrl;
    wrap.hidden = false;
  } else {
    img.removeAttribute("src");
    wrap.hidden = true;
  }
}

function stopCamera(picker) {
  const stream = activeStreams.get(picker);
  if (stream) {
    for (const track of stream.getTracks()) track.stop();
    activeStreams.delete(picker);
  }
  const stage = picker.querySelector("[data-photo-stage]");
  const video = stage?.querySelector("video");
  if (video) video.srcObject = null;
  if (stage) stage.hidden = true;
}

function applyPhoto(picker, field, file) {
  field.setCustomValidity("");
  showError(picker, "");
  if (!file) {
    processingPhotos.delete(field);
    showPreview(picker, "");
    return;
  }
  const pending = prepareProfilePhoto(file).then(({ file: photo, dataUrl }) => {
    if (processingPhotos.get(field) !== pending) return;
    const selection = new DataTransfer();
    selection.items.add(photo);
    field.files = selection.files;
    showPreview(picker, dataUrl);
  }).catch(() => {
    if (processingPhotos.get(field) !== pending) return;
    showPreview(picker, "");
    field.setCustomValidity(field.dataset.invalid);
    showError(picker, field.dataset.invalid);
  }).finally(() => {
    if (processingPhotos.get(field) === pending) processingPhotos.delete(field);
  });
  processingPhotos.set(field, pending);
}

function updateInvitationPhoto(form) {
  const field = form.querySelector("[data-profile-photo]");
  if (!field) return;
  field.disabled = form.elements.role.value === "guardian";
  const box = field.closest("[data-photo-picker]") || field.closest("label");
  if (box) box.hidden = field.disabled;
  if (field.disabled && box) stopCamera(box);
}

function initPickers(root) {
  const scope = root || document;
  const pickers = scope.matches?.("[data-photo-picker]")
    ? [scope]
    : scope.querySelectorAll?.("[data-photo-picker]") || [];
  for (const picker of pickers) {
    if (initedPickers.has(picker)) continue;
    const field = picker.querySelector("[data-profile-photo]");
    const actions = picker.querySelector("[data-photo-actions]");
    if (!field || !actions) continue;
    initedPickers.add(picker);
    field.classList.add("visually-hidden");
    actions.hidden = false;
    const camBtn = picker.querySelector("[data-photo-camera]");
    if (camBtn && !isMobile() && !(navigator.mediaDevices && navigator.mediaDevices.getUserMedia)) {
      camBtn.hidden = true;
    }
    const dialog = picker.closest("dialog");
    if (dialog) dialog.addEventListener("close", () => stopCamera(picker));
  }
  const invites = scope.matches?.("[data-profile-photo-invite]")
    ? [scope]
    : scope.querySelectorAll?.("[data-profile-photo-invite]") || [];
  for (const form of invites) {
    updateInvitationPhoto(form);
    if (!initedInvites.has(form)) {
      initedInvites.add(form);
      form.elements.role.addEventListener("change", () => updateInvitationPhoto(form));
    }
  }
}

document.addEventListener("click", async event => {
  const btn = event.target.closest?.("[data-photo-choose],[data-photo-camera],[data-photo-snap],[data-photo-cam-close]");
  if (!btn) return;
  const picker = btn.closest("[data-photo-picker]");
  const field = picker?.querySelector("[data-profile-photo]");
  if (!picker || !field) return;

  if (btn.matches("[data-photo-choose]")) {
    showError(picker, "");
    stopCamera(picker);
    field.click();
  } else if (btn.matches("[data-photo-camera]")) {
    showError(picker, "");
    if (isMobile()) {
      picker.querySelector("[data-photo-capture]")?.click();
      return;
    }
    const stage = picker.querySelector("[data-photo-stage]");
    const video = stage?.querySelector("video");
    if (!stage || !video || !navigator.mediaDevices?.getUserMedia) {
      showError(picker, field.dataset.camUnavailable);
      return;
    }
    stopCamera(picker);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" }, audio: false });
      activeStreams.set(picker, stream);
      video.srcObject = stream;
      stage.hidden = false;
      video.play().catch(() => {});
    } catch (err) {
      const denied = err?.name === "NotAllowedError" || err?.name === "PermissionDeniedError";
      showError(picker, denied ? field.dataset.camDenied : field.dataset.camUnavailable);
    }
  } else if (btn.matches("[data-photo-snap]")) {
    const video = picker.querySelector("[data-photo-stage] video");
    if (!video) return;
    try {
      const { file, dataUrl } = await encodeSource(video, video.videoWidth, video.videoHeight);
      const selection = new DataTransfer();
      selection.items.add(file);
      field.files = selection.files;
      field.setCustomValidity("");
      showError(picker, "");
      showPreview(picker, dataUrl);
    } catch {
      field.setCustomValidity(field.dataset.invalid);
      showError(picker, field.dataset.invalid);
    } finally {
      stopCamera(picker);
    }
  } else if (btn.matches("[data-photo-cam-close]")) {
    stopCamera(picker);
  }
});

document.addEventListener("change", event => {
  const input = event.target;
  if (!(input instanceof HTMLInputElement)) return;
  const picker = input.closest("[data-photo-picker]");
  if (input.matches("[data-photo-capture]") && picker) {
    const field = picker.querySelector("[data-profile-photo]");
    const file = input.files?.[0];
    input.value = "";
    if (field && file) applyPhoto(picker, field, file);
    return;
  }
  if (!input.matches("[data-profile-photo]")) return;
  if (picker) {
    applyPhoto(picker, input, input.files?.[0]);
  }
});

document.addEventListener("submit", async event => {
  const form = event.target;
  const field = form.querySelector("[data-profile-photo]");
  if (!field || event.submitter?.getAttribute("formmethod") === "get" || event.submitter?.hasAttribute("formnovalidate")) return;
  const pending = processingPhotos.get(field);
  if (pending) {
    event.preventDefault();
    if (waitingForPhoto.has(form)) return;
    waitingForPhoto.add(form);
    await pending;
    waitingForPhoto.delete(form);
    if (form.isConnected && field.reportValidity()) form.requestSubmit(event.submitter ?? undefined);
  } else if (!field.reportValidity()) {
    const picker = field.closest("[data-photo-picker]");
    if (picker) showError(picker, field.validationMessage);
    event.preventDefault();
  }
});

document.addEventListener("htmx:afterSwap", event => initPickers(event.target));
initPickers(document);
