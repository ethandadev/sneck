// Sends what the field holds to the test app, one message after the other, and says
// when the test is over. The browser may cover the test app then.
const field = document.getElementById("field");
const heading = document.getElementById("heading");
const state = document.getElementById("state");
let queue = Promise.resolve();

function end() {
  clearInterval(watch);
  field.readOnly = true;
  heading.textContent = document.body.dataset.over;
  state.textContent = "You can close this page.";
}

function send(path, body) {
  queue = queue.then(() => fetch(path, { method: "POST", body })).catch(end);
}

const watch = setInterval(() => void fetch("here").catch(end), 2000);

field.addEventListener("input", () => send("text", field.value));
field.addEventListener("focus", () => {
  send("focus", "yes");
  send("text", field.value);
});
field.addEventListener("blur", () => send("focus", "no"));
if (document.activeElement === field && document.hasFocus()) {
  send("focus", "yes");
}
send("text", field.value);
