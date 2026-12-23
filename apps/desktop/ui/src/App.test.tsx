import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { App } from "./App";

test("the empty shell says that it does nothing yet", () => {
  render(<App />);
  expect(screen.getByRole("heading", { name: "Sneck" })).toBeTruthy();
  expect(screen.getByText(/cannot search or run anything yet/)).toBeTruthy();
});
