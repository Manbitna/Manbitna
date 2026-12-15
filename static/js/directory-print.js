const portraits = [...document.querySelectorAll(".student-card-photo")];
const ready = Promise.all(portraits.map(async photo => {
  try {
    await photo.decode();
  } catch {
    photo.hidden = true;
  }
}));
document.querySelector("[data-directory-print]")?.addEventListener("click", async () => {
  await Promise.race([ready, new Promise(resolve => setTimeout(resolve, 2000))]);
  window.print();
});
