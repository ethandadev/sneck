const line = (section, name, words, marks) => {
  const all = document.createElement("p");
  const symbol = document.createElement("span");
  symbol.setAttribute("data-symbol", name);
  for (const [key, value] of Object.entries(marks)) symbol.setAttribute(`data-symbol-${key}`, value);
  all.append(symbol, words);
  if (marks.size) all.style.fontSize = `${marks.size}px`;
  document.getElementById(section).append(all);
};

const names = ["clock", "timer", "doc", "cloud.sun", "ticket", "trash", "magnifyingglass", "lock.shield"];
for (const size of [13, 15, 17, 20]) {
  for (const name of names) line("sizes", name, size === 20 ? "Ag" : "Apple", { size });
}
for (const weight of ["ultralight", "thin", "light", "regular", "medium", "semibold", "bold", "heavy", "black"]) {
  line("weights", "clock", weight, { size: 15, weight });
}
for (const scale of ["small", "medium", "large"]) {
  for (const name of names.slice(0, 5)) line("scales", name, scale, { size: 15, scale });
}
