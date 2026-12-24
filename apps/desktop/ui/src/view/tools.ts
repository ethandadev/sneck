import type { Effect, HandlerId, NodeId, Reach } from "@sneck/contracts";
import { createContext, use, useSyncExternalStore } from "react";
import type { ViewModel } from "./model";
import { type NodeOf, walk } from "./tree";

/** What the parts of a view need from around them. */
export interface ViewTools {
  model: ViewModel;
  /** The root of the page that is on top. */
  root: NodeId;
  openLink(url: string): void;
}

const ViewContext = createContext<ViewTools | undefined>(undefined);
export const ViewProvider = ViewContext.Provider;

/** Draws again after every change of the view. */
export function useView(): ViewTools {
  const tools = use(ViewContext);
  if (!tools) throw new Error("A part of a view stands outside of one");
  useSyncExternalStore(tools.model.subscribe, tools.model.version);
  return tools;
}

/** What a handler does. Sneck sees nothing of what an extension does. */
export function effectOf(model: ViewModel, handler: HandlerId): Effect {
  return (
    model.effects.get(handler) ?? {
      reach: "unseen" satisfies Reach,
      does: "This extension connects on its own. Sneck cannot see where.",
      leaves: [],
    }
  );
}

/** Runs an action of a panel, with the values of the form if it submits them. */
export function runAction({ model, root }: ViewTools, action: NodeOf<"panel-action">): void {
  if (model.working.has(action.on_run)) return;
  if (action.submits && !model.checkForm(root)) return;
  model.use(
    action.on_run,
    action.submits ? { kind: "form", values: model.formValues(root) } : { kind: "none" },
  );
}

/** The names of the fields whose content leaves when the page runs. */
export function leavingFields(model: ViewModel, root: NodeId): ReadonlySet<string> {
  const names = new Set<string>();
  for (const node of walk(model.nodes, root)) {
    if (node.kind !== "panel-action") continue;
    const effect = model.effects.get(node.on_run);
    if (effect?.reach === "outside") for (const name of effect.leaves) names.add(name);
  }
  return names;
}
