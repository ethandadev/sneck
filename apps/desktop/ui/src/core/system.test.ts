import type { Look } from "@sneck/contracts";
import { expect, test } from "vitest";
import { FakeCore } from "../fake/core";
import { Peer } from "./peer";
import { followLauncher, isCalm, isDark } from "./system";

const dark: Look = { theme: "dark", scheduled: false, reduced_motion: true, more_contrast: false };
const light: Look = { ...dark, theme: "light", reduced_motion: false };

test.each(["settings-window", "approval-window", "strip-window", "overlay-window"] as const)(
  "the %s takes the look that the launcher tells it",
  async (window) => {
    const core = new FakeCore(window);
    const peer = new Peer(core);
    followLauncher(peer);
    await peer.start();
    core.notify("window.shown", { system: "macos", system_version: [26, 5], look: dark });
    expect([isDark(), isCalm()]).toEqual([true, true]);
    core.notify("window.look-changed", { look: light });
    expect([isDark(), isCalm()]).toEqual([false, false]);
  },
);
