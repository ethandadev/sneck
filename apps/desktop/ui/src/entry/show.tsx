import "../style/index.css";
import "../kit/index.css";
import { type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { followSystemLook } from "../core/system";

/** Puts a page on the screen. */
export function show(page: ReactNode): void {
  const root = document.getElementById("root");
  if (!root) throw new Error("This page has no element with the id root");
  followSystemLook();
  createRoot(root).render(<StrictMode>{page}</StrictMode>);
}
