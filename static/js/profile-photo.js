// Resize and orient the selected portrait before posting the form.
const processingPhotos = new WeakMap();
const waitingForPhoto = new WeakSet();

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
  const scale = Math.min(1, 384 / Math.max(image.naturalWidth, image.naturalHeight));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
  canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
  const context = canvas.getContext("2d", { alpha: false });
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  const jpeg = await new Promise(resolve => canvas.toBlob(resolve, "image/jpeg", 0.82));
  if (!jpeg || jpeg.size > 96 * 1024 || jpeg.type !== "image/jpeg") throw new Error();
  return new File([jpeg], "portrait.jpg", { type: jpeg.type });
}

document.addEventListener("change", event => {
  const field = event.target;
  if (!(field instanceof HTMLInputElement) || !field.matches("[data-profile-photo]")) return;
  field.setCustomValidity("");
  const file = field.files[0];
  if (!file) {
    processingPhotos.delete(field);
    return;
  }
  const pending = prepareProfilePhoto(file).then(photo => {
    if (processingPhotos.get(field) !== pending) return;
    const selection = new DataTransfer();
    selection.items.add(photo);
    field.files = selection.files;
  }).catch(() => {
    if (processingPhotos.get(field) !== pending) return;
    field.setCustomValidity(field.dataset.invalid);
    field.reportValidity();
  }).finally(() => {
    if (processingPhotos.get(field) === pending) processingPhotos.delete(field);
  });
  processingPhotos.set(field, pending);
});

document.addEventListener("submit", async event => {
  const form = event.target;
  const field = form.querySelector("[data-profile-photo]");
  if (!field || event.submitter?.getAttribute("formmethod") === "get") return;
  const pending = processingPhotos.get(field);
  if (pending) {
    event.preventDefault();
    if (waitingForPhoto.has(form)) return;
    waitingForPhoto.add(form);
    await pending;
    waitingForPhoto.delete(form);
    if (form.isConnected && field.reportValidity()) form.requestSubmit(event.submitter ?? undefined);
  } else if (!field.reportValidity()) {
    event.preventDefault();
  }
});

function updateInvitationPhoto(form) {
  const field = form.querySelector("[data-profile-photo]");
  field.disabled = form.elements.role.value === "guardian";
  field.closest("label").hidden = field.disabled;
}

for (const form of document.querySelectorAll("[data-profile-photo-invite]")) {
  updateInvitationPhoto(form);
  form.elements.role.addEventListener("change", () => updateInvitationPhoto(form));
}
