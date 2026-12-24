import { expect, test } from "vitest";
import type { Kind } from "../view/tree";
import { views } from "./samples";
import type { Draft } from "./views";

// The compiler notices here when the contracts get another kind of node.
const kinds: Record<Kind, true> = {
  "action-panel": true,
  checkbox: true,
  "date-field": true,
  detail: true,
  divider: true,
  drawing: true,
  dropdown: true,
  "dropdown-item": true,
  empty: true,
  "exact-text": true,
  "file-picker": true,
  form: true,
  "form-text": true,
  grid: true,
  "grid-item": true,
  list: true,
  "list-item": true,
  metadata: true,
  "metadata-link": true,
  "metadata-tags": true,
  "metadata-text": true,
  notice: true,
  "panel-action": true,
  "panel-menu": true,
  "panel-section": true,
  section: true,
  tag: true,
  "tag-picker": true,
  "text-field": true,
};

test("the samples show every kind of node", () => {
  const used = new Set<Kind>();
  const look = ({ kind, children }: Draft) => {
    used.add(kind);
    children.forEach(look);
  };
  for (const { pages } of Object.values(views)) pages.forEach(look);
  const missing = Object.keys(kinds).filter((kind) => !used.has(kind as Kind));
  expect(missing).toEqual([]);
});
