// Prints the receipt: on the desk's print button (the server has already recorded the print) and
// on the plain view's button.
const print = () => window.print();
document.querySelector("[data-receipt-print]")?.addEventListener("click", print);
if (document.querySelector("[data-auto-print]")) {
  addEventListener("load", () => setTimeout(print, 200), { once: true });
}
