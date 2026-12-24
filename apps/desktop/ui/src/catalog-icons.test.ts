import { readFileSync } from "node:fs";
import { join } from "node:path";
import icons from "lucide-react/dynamicIconImports";
import { expect, test } from "vitest";

// The tests of the catalog are in Rust and cannot see which icons there are.
test("each of the 100 actions has an icon that exists", () => {
  const path = join(import.meta.dirname, "../../../../crates/actions/catalog.toml");
  const lines = readFileSync(path, "utf8").matchAll(/^icon = "(.*)"$/gm);
  const names = [...lines].map(([, name]) => name ?? "");
  expect(names).toHaveLength(100);
  expect(names.filter((name) => !Object.hasOwn(icons, name))).toEqual([]);
});
