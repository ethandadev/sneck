// Runs in a terminal and sends everything that is typed or pasted there to the
// test app, one message after the other. Control+C ends it.
const [address] = process.argv.slice(2);
let held = "";
let queue = Promise.resolve();

function end(message) {
  process.stdout.write(`\r\n${message}\r\n`);
  process.stdin.setRawMode(false);
  process.exit(0);
}

const closed = () => end("The test app is done with this terminal. You can close it.");

function send() {
  const text = held;
  queue = queue
    .then(() => fetch(`${address}text`, { method: "POST", body: text }))
    .then((answer) => answer.text())
    .then((answer) => {
      if (answer === "clear") {
        held = "";
        send();
      }
    })
    .catch(closed);
}

process.stdout.write(
  "Sneck test terminal.\r\n\r\n" +
    "Click into this window, then press the hotkey.\r\n" +
    "If the terminal asks whether to paste, choose to paste. The text is harmless.\r\n\r\n",
);
process.stdin.setRawMode(true);
process.stdin.setEncoding("utf8");
process.stdin.on("data", (text) => {
  if (text.includes("\u0003")) end("Stopped.");
  held += text;
  process.stdout.write(text.replace(/[^\x20-\x7e]/g, ""));
  send();
});
send();
setInterval(() => {
  fetch(`${address}here`).then((answer) => answer.ok || closed(), closed);
}, 2000);
