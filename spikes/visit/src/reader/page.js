// Sends what the field holds to the test app, one message after the other.
const field = document.getElementById("field");
const state = document.getElementById("state");
let queue = Promise.resolve();

function send(path, body) {
  queue = queue
    .then(() => fetch(path, { method: "POST", body }))
    .then((answer) => answer.text())
    .then((answer) => {
      if (answer !== "clear") return;
      field.value = "";
      send("text", "");
    })
    .catch(() => {
      state.textContent = "The test app is closed. You can close this page.";
    });
}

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
