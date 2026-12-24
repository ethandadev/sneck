import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useSize } from "./measure";
import { ScrollBar } from "./ScrollBar";

/** What stands above the answers. The keyboard can go there when it is too long
 * to be seen at once, because scrolling needs a key as well. */
export function ScrollText({ label, children }: { label: string; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const { height } = useSize(box);
  const [scrolls, setScrolls] = useState(false);
  useLayoutEffect(() => {
    if (box.current) setScrolls(box.current.scrollHeight > height + 1);
  });
  return (
    <div className="scroll question-part">
      <div
        ref={box}
        className="question-text"
        {...(scrolls && { tabIndex: 0, role: "region", "aria-label": label })}
      >
        {children}
      </div>
      <ScrollBar of={box} />
    </div>
  );
}
