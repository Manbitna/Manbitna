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

const choices = document.querySelectorAll('input[name="card-design"]');
const sheet = document.querySelector(".student-card-sheet");
const nextForm = document.querySelector('form[action$="/print-cards"]');
if (sheet && choices.length) {
  const selected = sheet.dataset.design;
  const field = nextForm?.querySelector('input[name="card_design"]');
  const updateDesign = value => {
    sheet.dataset.design = value;
    if (field) field.value = value;
  };
  if (selected === "cream") document.querySelector('input[name="card-design"][value="cream"]').checked = true;
  choices.forEach(choice => choice.addEventListener("change", () => updateDesign(choice.value)));
  updateDesign(document.querySelector('input[name="card-design"]:checked').value);
}
