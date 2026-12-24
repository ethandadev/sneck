import type { OverlayRequest } from "@sneck/contracts";

/** Which part of the time is over, from 0 to 1. It always comes from the
 * clock, so a slow frame never makes the drawing late. */
export function progress(request: OverlayRequest, passed: number): number {
  const { motion, length_ms } = request;
  if (length_ms <= 0) return 1;
  const time = Math.min(length_ms, Math.max(0, passed));
  if (motion.kind === "still") return 0.5;
  if (motion.kind === "smooth") return time / length_ms;
  const steps = Math.max(1, motion.every_ms);
  return (Math.floor(time / steps) * steps) / length_ms;
}

/** How far to the right something of this width is while it crosses. It starts
 * and ends just outside the screen. */
export function crossingPlace(part: number, screen: number, width: number): number {
  return part * (screen + width) - width;
}
