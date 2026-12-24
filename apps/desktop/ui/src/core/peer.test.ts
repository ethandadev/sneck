import { INTERFACE_LIMIT, PROTOCOL } from "@sneck/contracts";
import { describe, expect, test, vi } from "vitest";
import type { Link } from "./link";
import { Peer, problemOf } from "./peer";

function connected(protocol = PROTOCOL) {
  const sent: Record<string, unknown>[] = [];
  let receive: (message: string) => void = () => {};
  const link: Link = {
    open: async (take) => {
      receive = take;
    },
    send: async (message) => {
      const frame = JSON.parse(message) as Record<string, unknown>;
      sent.push(frame);
      if (frame.method === "hello") {
        receive(JSON.stringify({ jsonrpc: "2.0", id: frame.id, result: { protocol } }));
      }
    },
    picture: () => "",
  };
  const answer = (frame: object) => receive(JSON.stringify({ jsonrpc: "2.0", ...frame }));
  return { peer: new Peer(link), sent, answer };
}

describe("the channel to the launcher", () => {
  test("compares versions before anything else", async () => {
    const { peer } = connected(PROTOCOL + 1);
    const error = await peer.start().catch((thrown: unknown) => problemOf(thrown));
    expect(error).toEqual({ code: "wrong-version", ours: PROTOCOL, theirs: PROTOCOL + 1 });
  });

  test("says that it cannot reach the launcher", async () => {
    const link: Link = {
      open: () => Promise.reject(new Error("no such command")),
      send: async () => {},
      picture: () => "",
    };
    const error = await new Peer(link).start().catch((thrown: unknown) => problemOf(thrown));
    expect(error).toMatchObject({ code: "failed", may_have_happened: false });
  });

  test("gives each reply to its request, in any order", async () => {
    const { peer, answer } = connected();
    await peer.start();
    const first = peer.request("settings.read", {});
    const second = peer.request("settings.read", {});
    answer({ id: 3, result: { values: { b: 2 } } });
    answer({ id: 2, error: { code: 1, message: "x", data: { code: "not-found", what: "it" } } });
    await expect(second).resolves.toEqual({ values: { b: 2 } });
    expect(problemOf(await first.catch((thrown: unknown) => thrown))).toMatchObject({
      code: "not-found",
    });
  });

  test("a canceled request still waits for its reply", async () => {
    const { peer, sent, answer } = connected();
    await peer.start();
    const stop = new AbortController();
    const request = peer.request("settings.read", {}, stop.signal);
    stop.abort();
    expect(sent.at(-1)).toEqual({ jsonrpc: "2.0", method: "cancel", params: { id: 2 } });
    answer({ id: 2, result: { values: {} } });
    await expect(request).resolves.toEqual({ values: {} });
    stop.abort();
    expect(sent).toHaveLength(3);
  });

  test("refuses a message that is too large before it is sent", async () => {
    const { peer, sent } = connected();
    await peer.start();
    const value = "ü".repeat(INTERFACE_LIMIT / 2);
    const error = await peer
      .request("settings.change", { key: "sneck.notes-file", value })
      .catch((thrown: unknown) => problemOf(thrown));
    expect(error).toMatchObject({ code: "too-large" });
    expect(sent).toHaveLength(1);
  });

  test("tells every listener of a notice until it stops listening", async () => {
    const { peer, answer } = connected();
    await peer.start();
    const listener = vi.fn();
    const stop = peer.on("operation.sent", listener);
    answer({ method: "operation.sent", params: { operation: 7 } });
    stop();
    answer({ method: "operation.sent", params: { operation: 8 } });
    expect(listener).toHaveBeenCalledExactlyOnceWith({ operation: 7 });
  });
});
