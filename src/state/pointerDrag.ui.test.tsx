import { fireEvent, render } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { startDrag, useDropTarget } from "./pointerDrag";

it("resolves the release point before restoring panels hidden during the drag", () => {
  const drop = vi.fn();
  function Target() {
    const ref = useDropTarget({ accepts: () => true, drop });
    return <div ref={ref} />;
  }
  const { container } = render(<Target />);
  const hit = document.elementFromPoint;
  document.elementFromPoint = (x) => x === 20 && document.body.classList.contains("dragging") ? container.firstElementChild : null;
  try {
    startDrag({ button: 0, clientX: 0, clientY: 0 }, { clip: "a" });
    fireEvent.pointerMove(window, { clientX: 10, clientY: 0 });
    fireEvent.pointerUp(window, { clientX: 20, clientY: 0 });
    expect(drop).toHaveBeenCalledWith({ clip: "a" }, { x: 20, y: 0 });
    expect(document.body.classList.contains("dragging")).toBe(false);
  } finally {
    document.elementFromPoint = hit;
  }
});
