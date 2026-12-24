import { addDrawing } from "../view/Drawings";

/** A drawing for the samples, in place of the ones that actions bring. */
addDrawing("sample-door", () => (
  <svg viewBox="0 0 48 32" aria-hidden>
    <path
      d="M12 28V4h14v24M12 4l10 4v22l-10-2M40 28H6"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinejoin="round"
    />
  </svg>
));
