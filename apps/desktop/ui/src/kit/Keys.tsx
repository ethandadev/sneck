import type { KeyCombo } from "@sneck/contracts";
import { useSurroundings } from "../core/system";
import { comboLabel, comboWords } from "../keys/press";

/** A key or a combination, as it is printed on the keyboard. */
export function Keys({ combo }: { combo: KeyCombo }) {
  const { system } = useSurroundings();
  const label = comboLabel(combo, system);
  const words = comboWords(combo, system);
  if (label === words) return <kbd className="keys">{label}</kbd>;
  return (
    <kbd className="keys">
      <span aria-hidden>{label}</span>
      <span className="unseen">{words}</span>
    </kbd>
  );
}
