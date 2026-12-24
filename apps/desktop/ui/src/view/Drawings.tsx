import type { ReactNode } from "react";
import type { Value } from "@sneck/contracts";

export interface DrawingProps {
  values: { [name: string]: Value | undefined };
  /** Reports what the person did in it. Missing where nobody listens. */
  onResult?: ((value: Value) => void) | undefined;
}

type Draw = (props: DrawingProps) => ReactNode;

const drawings = new Map<string, Draw>();

/** Makes one of our own drawings known under its name. */
export function addDrawing(name: string, draw: Draw): void {
  drawings.set(name, draw);
}

/** One of our own drawings. One that this version does not have draws nothing,
 * and the words beside it say the same thing. */
export function Drawing({
  name,
  values = {},
  onResult,
}: { name: string } & Partial<DrawingProps>) {
  const Draw = drawings.get(name);
  return Draw ? <Draw values={values} onResult={onResult} /> : null;
}

export function hasDrawing(name: string): boolean {
  return drawings.has(name);
}
