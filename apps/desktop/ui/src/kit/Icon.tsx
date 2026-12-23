import type { LucideIcon } from "lucide-react";

/** An icon next to words. One without words needs a name on what it sits in. */
export function Icon({ of: Shape, spins = false }: { of: LucideIcon; spins?: boolean }) {
  return <Shape aria-hidden className={spins ? "icon icon-spins" : "icon"} />;
}
