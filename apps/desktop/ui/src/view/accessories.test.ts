import type { Accessory } from "@sneck/contracts";
import { expect, test } from "vitest";
import { columnsOf } from "./Accessories";

const plain = (text: string): Accessory => ({ text, is_tag: false });
const tag = (text: string): Accessory => ({ text, is_tag: true });

test("the things at the end of rows get columns, counted from the end", () => {
  const rows = [
    [tag("Open"), plain("7 h")],
    [plain("11 h")],
    [],
    [plain("a"), tag("Closed"), plain("3 d")],
  ];
  expect(columnsOf(rows)).toMatchObject([
    { texts: ["7 h", "11 h", "3 d"], hasTag: false, hasPicture: false },
    { texts: ["Closed"], hasTag: true },
    { texts: ["a"], hasTag: false },
  ]);
});

test("a sentence at the end of a row takes no room from the others", () => {
  const rows = [[plain("Closed by the person who reported it")], [plain("Open")]];
  expect(columnsOf(rows)).toMatchObject([{ texts: ["Open"] }]);
});
