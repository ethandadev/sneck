// Marks the pictures of the first ten rows. A real design writes the marks itself.
const names = [
  "clock", "timer", "tablecells", "cloud.sun", "dot.radiowaves.left.and.right",
  "ticket", "note.text", "trash", "circle", "centsign.circle",
];

const mark = () => {
  for (const [at, picture] of [...document.querySelectorAll(".row-picture")].slice(0, 10).entries()) {
    if (picture.getAttribute("data-symbol") !== names[at]) picture.setAttribute("data-symbol", names[at]);
  }
};

new MutationObserver(mark).observe(document.documentElement, { subtree: true, childList: true });
mark();
