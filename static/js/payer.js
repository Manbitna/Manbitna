/* Who pays sees the charges (002): ticking «الدافع» ticks «يرى الرسوم», which stays free to untick. */
document.addEventListener('change', (e) => {
  if (!e.target.checked || !/(^|_)payer$/.test(e.target.name)) return;
  const charges = e.target.form?.elements.namedItem(e.target.name.replace(/payer$/, 'charges'));
  if (charges) charges.checked = true;
});
