// What the tests of both install scripts share: a stand-in for the app, and a
// local server that answers like GitHub and can misbehave.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { after } from "node:test";

const leftovers = [];
after(() => leftovers.forEach((remove) => remove()));

// The name has spaces, so every test also proves that paths with spaces work.
export function temporaryFolder() {
  const folder = mkdtempSync(join(tmpdir(), "sneck install test "));
  leftovers.push(() => rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 }));
  return folder;
}

let program;
export function fakeProgram() {
  if (!program) {
    program = join(temporaryFolder(), process.platform === "win32" ? "fake.exe" : "fake");
    const source = fileURLToPath(new URL("fake-sneck.rs", import.meta.url));
    const result = spawnSync("rustc", ["--edition", "2021", "-o", program, source], { encoding: "utf8" });
    if (result.status !== 0) throw new Error(`rustc: ${result.error ?? result.stderr}`);
  }
  return program;
}

export const releaseWorkflow = "https://github.com/ethandadev/sneck/.github/workflows/release.yml";

// Packs a text the way GitHub stores its records. It uses every kind of piece
// that Snappy has: texts with a short and a long length, and copies that say in
// one, two and four bytes where they start.
export function snappy(text) {
  const input = Buffer.from(text);
  const pieces = [];
  for (let left = input.length; ; left >>>= 7) {
    pieces.push(Buffer.from([left > 127 ? (left & 127) | 128 : left]));
    if (left <= 127) break;
  }
  const addText = (from, to) => {
    const rest = to - from - 1;
    if (rest < 0) return;
    if (rest < 60) pieces.push(Buffer.from([rest << 2]));
    else if (rest < 256) pieces.push(Buffer.from([60 << 2, rest]));
    else pieces.push(Buffer.from([61 << 2, rest & 255, rest >> 8]));
    pieces.push(input.subarray(from, to));
  };
  const seen = new Map();
  let done = 0;
  let copies = 0;
  for (let at = 0; at + 4 <= input.length;) {
    const key = input.readUInt32LE(at);
    const from = seen.get(key);
    seen.set(key, at);
    if (from === undefined) {
      at += 1;
      continue;
    }
    let length = 4;
    while (length < 64 && at + length < input.length && input[from + length] === input[at + length]) length += 1;
    addText(done, at);
    const back = at - from;
    copies += 1;
    if (copies % 3 === 0) {
      const piece = Buffer.from([((length - 1) << 2) | 3, 0, 0, 0, 0]);
      piece.writeUInt32LE(back, 1);
      pieces.push(piece);
    } else if (length < 12 && back < 2048) {
      pieces.push(Buffer.from([((back >> 8) << 5) | ((length - 4) << 2) | 1, back & 255]));
    } else {
      pieces.push(Buffer.from([((length - 1) << 2) | 2, back & 255, back >> 8]));
    }
    at += length;
    done = at;
  }
  addText(done, input.length);
  return Buffer.concat(pieces);
}

// A record with the parts of a real one that the scripts read. The certificate
// is not a real one, but holds the workflow's address in the same form.
export function buildRecord({ digest, signer }) {
  const address = Buffer.concat([Buffer.from([0x30, signer.length + 2, 0x86, signer.length]), Buffer.from(signer)]);
  const certificate = Buffer.concat([Buffer.from([0x30, 0x82, 0, 0, 0xff]), address, Buffer.from([0x30, 0x81, 0])]);
  const statement = {
    _type: "https://in-toto.io/Statement/v1",
    subject: [{ name: "another file", digest: { sha256: "1".repeat(64) } }, { name: "a file", digest: { sha256: digest } }],
    predicateType: "https://slsa.dev/provenance/v1",
  };
  return JSON.stringify({
    mediaType: "application/vnd.dev.sigstore.bundle.v0.3+json",
    verificationMaterial: {
      certificate: { rawBytes: certificate.toString("base64") },
      // Real records also hold a character that is not ASCII, and repeat a lot.
      tlogEntries: [{ checkpoint: "\u2192 rekor.sigstore.dev", body: "ab".repeat(400) }],
    },
    dsseEnvelope: {
      payload: Buffer.from(JSON.stringify(statement)).toString("base64"),
      payloadType: "application/vnd.in-toto+json",
      signatures: [{ sig: "MEUCIQ==" }],
    },
  });
}

// releases: { "0.2.0": { name, file, cut, wrongSum, noSum, records } }
//
// records says what GitHub answers when it is asked who built a file: the status
// of an error, or a list that names what differs from a good record: its signer,
// its digest, that it is damaged, that it breaks off, or the status of an error.
// By default there is a good one.
export async function startServer(releases) {
  const requests = [];
  const sumOf = (release) => release.wrongSum ? "0".repeat(64)
    : createHash("sha256").update(readFileSync(release.file)).digest("hex");
  const recordQuery = `se=2026&sig=${"a".repeat(80)}%2B%3D`;

  const answerWithList = (digest, response) => {
    const [version, release] = Object.entries(releases).find(([, one]) => sumOf(one) === digest) ?? [];
    const records = release?.records ?? [{}];
    // GitHub answers 404 for a repository without any record.
    if (!release || typeof records === "number") {
      response.writeHead(release ? records : 404, { "retry-after": 3600 }).end("{}");
      return;
    }
    const attestations = records.map((_, index) => ({
      repository_id: 1, bundle_url: `${address}/records/${version}/${index}?${recordQuery}`, initiator: "user", bundle: null,
    }));
    response.end(JSON.stringify({ attestations }).replaceAll("&", "\\u0026"));
  };

  const send = (response, content, breaksOff) => {
    response.writeHead(200, { "content-length": content.length });
    if (breaksOff) response.write(content.subarray(0, content.length >> 1), () => response.destroy());
    else response.end(content);
  };

  const server = createServer((request, response) => {
    requests.push(request.url);
    if (request.url === "/releases") {
      const list = Object.keys(releases).map((version) => ({ tag_name: `v${version}`, prerelease: true }));
      response.end(JSON.stringify([{ tag_name: "nightly" }, ...list], null, 2));
      return;
    }
    const digest = /^\/attestations\/sha256:([0-9a-f]{64})\?predicate_type=provenance$/.exec(request.url)?.[1];
    if (digest) {
      answerWithList(digest, response);
      return;
    }
    const [, kind, version, file] = /^\/(download|records)\/v?([^/]+)\/(.+)$/.exec(request.url) ?? [];
    const release = releases[version];
    const record = kind === "records" && (release.records ?? [{}])[file.replace(`?${recordQuery}`, "")];
    if (record?.status) {
      response.writeHead(record.status).end();
    } else if (record) {
      const packed = snappy(buildRecord({ digest: sumOf(release), signer: `${releaseWorkflow}@refs/heads/main`, ...record }));
      send(response, record.damaged ? packed.subarray(0, -7) : packed, record.cut);
    } else if (release && file === "SHA256SUMS") {
      response.end(`${"1".repeat(64)}  another-file\n${release.noSum ? "" : `${sumOf(release)}  ${release.name}\n`}`);
    } else if (release && file === release.name) {
      send(response, readFileSync(release.file), release.cut);
    } else {
      response.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  leftovers.push(() => server.close());
  const address = `http://127.0.0.1:${server.address().port}`;
  return { address, requests };
}

// Waits for the script itself and not for its output to close, because the app
// that it starts may keep that open.
export function start(command, args, options) {
  const child = spawn(command, args, { stdio: ["ignore", "pipe", "pipe"], ...options });
  let output = "";
  child.stdout.on("data", (data) => { output += data; });
  child.stderr.on("data", (data) => { output += data; });
  const ended = new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("exit", (status, signal) => setTimeout(() => {
      child.stdout.destroy();
      child.stderr.destroy();
      resolve({ status, signal, output });
    }, 50));
  });
  return { child, ended };
}

export async function until(check) {
  const end = Date.now() + 60_000;
  while (!check()) {
    if (Date.now() > end) throw new Error(`This never came true: ${check}`);
    await new Promise((done) => setTimeout(done, 20));
  }
}

export function stateFolder(folder) {
  const state = join(folder, "state");
  if (!existsSync(state)) mkdirSync(state);
  return state;
}
