import { describe, expect, it } from "vitest";
import { computePopoverGeometry } from "./usePopoverPosition";

describe("computePopoverGeometry (R-017 collision-aware positioning)", () => {
  it("opens downward when sufficient space exists below", () => {
    const res = computePopoverGeometry({
      triggerRect: { top: 120, bottom: 148, left: 200, right: 320, width: 120 },
      viewportWidth: 1024,
      viewportHeight: 768,
      preferredHeight: 340,
      preferredWidth: 340,
      margin: 12,
      gap: 6,
      align: "start",
    });

    expect(res.placement).toBe("bottom");
    expect(res.style.top).toBe("154px");
    expect(res.style.bottom).toBe("auto");
    expect(res.maxHeight).toBe(602);
  });

  it("flips upward and constrains height at compact viewport (< 680px) when composer is near bottom", () => {
    // Typical Conversation screen or compact Home screen (600px height, trigger at y=520..548)
    const res = computePopoverGeometry({
      triggerRect: { top: 520, bottom: 548, left: 220, right: 340, width: 120 },
      viewportWidth: 900,
      viewportHeight: 600,
      preferredHeight: 360,
      preferredWidth: 340,
      margin: 12,
      gap: 6,
      align: "start",
    });

    expect(res.placement).toBe("top");
    expect(res.style.bottom).toBe("86px");
    expect(res.style.top).toBe("auto");
    expect(res.maxHeight).toBe(502);
  });

  it("clamps horizontal position inside narrow viewports", () => {
    const res = computePopoverGeometry({
      triggerRect: { top: 100, bottom: 128, left: 320, right: 440, width: 120 },
      viewportWidth: 480,
      viewportHeight: 540,
      preferredHeight: 340,
      preferredWidth: 340,
      margin: 12,
      gap: 6,
      align: "start",
    });

    expect(res.style.left).toBe("128px");
    expect(res.style.width).toBe("340px");
  });
});
