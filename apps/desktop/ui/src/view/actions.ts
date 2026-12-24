import type { Reach } from "@sneck/contracts";
import type { ViewModel } from "./model";
import { effectOf } from "./tools";
import { childOf, type ItemNode, type NodeOf, panelLines } from "./tree";

/** What Enter does, for the row and for the bar at the bottom. */
export interface Primary {
  action: NodeOf<"panel-action"> | NodeOf<"panel-menu">;
  title: string;
  reach: Reach;
  does: string;
  isDanger: boolean;
  isWorking: boolean;
}

/** The first entry of a panel. */
export function primaryOf(
  model: ViewModel,
  panel: NodeOf<"action-panel"> | undefined,
  position = 0,
): Primary | undefined {
  const entries = panelLines(model.nodes, panel).flatMap((line) =>
    line.kind === "entry" ? [line.node] : [],
  );
  const action = entries[position];
  if (!action) return undefined;
  if (action.kind === "panel-menu") {
    const does = "Shows more actions.";
    const { title } = action;
    return { action, title, reach: "here", does, isDanger: false, isWorking: false };
  }
  const { reach, does } = effectOf(model, action.on_run);
  return {
    action,
    title: action.title,
    reach,
    does,
    isDanger: action.style === "danger",
    isWorking: model.working.has(action.on_run),
  };
}

/** The panel of an item, or that of its page where it has none. */
export function panelOfItem(
  model: ViewModel,
  item: ItemNode,
): NodeOf<"action-panel"> | undefined {
  return (
    childOf(model.nodes, item, "action-panel") ?? childOf(model.nodes, model.page, "action-panel")
  );
}
