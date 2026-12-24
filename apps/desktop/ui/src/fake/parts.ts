import type { Effect } from "@sneck/contracts";
import type { Draft, SampleView } from "./views";

export const extension = { kind: "extension", extension: "sample-tickets", command: "list" } as const;
export const action = (name: string) => ({ kind: "action", action: name }) as const;

export const here = (does: string): Effect => ({ reach: "here", does, leaves: [] });
export const computer = (does: string): Effect => ({ reach: "computer", does, leaves: [] });
export const outside = (does: string, leaves: string[]): Effect => ({ reach: "outside", does, leaves });

/** A view of a built-in action. */
export const own = (title: string, page: Draft, effects: { [handler: string]: Effect }): SampleView => ({
  title,
  owner: action("sample"),
  pages: [page],
  effects,
});
