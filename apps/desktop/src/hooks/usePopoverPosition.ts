import { useLayoutEffect, useState, type CSSProperties, type RefObject } from "react";

export type PopoverPlacement = "bottom" | "top";

export interface PopoverPositionResult {
  placement: PopoverPlacement;
  style: CSSProperties;
  maxHeight: number;
}

interface UsePopoverPositionOptions {
  open: boolean;
  triggerRef: RefObject<HTMLElement | null>;
  popoverRef: RefObject<HTMLElement | null>;
  preferredHeight?: number;
  minWidth?: number;
  preferredWidth?: number;
  margin?: number;
  gap?: number;
  align?: "start" | "end";
}

const DEFAULT_MARGIN = 12;
const DEFAULT_GAP = 6;
const DEFAULT_PREFERRED_HEIGHT = 320;
const MIN_POPOVER_HEIGHT = 120;

export function computePopoverGeometry(params: {
  triggerRect: Pick<DOMRect, "top" | "bottom" | "left" | "right" | "width">;
  viewportWidth: number;
  viewportHeight: number;
  measuredHeight?: number | undefined;
  preferredHeight: number;
  preferredWidth?: number | undefined;
  minWidth?: number | undefined;
  margin: number;
  gap: number;
  align: "start" | "end";
}): PopoverPositionResult {
  const {
    triggerRect,
    viewportWidth,
    viewportHeight,
    measuredHeight,
    preferredHeight,
    preferredWidth,
    minWidth,
    margin,
    gap,
    align,
  } = params;

  const vw = Math.max(viewportWidth, 240);
  const vh = Math.max(viewportHeight, 200);

  const spaceBelow = Math.max(0, vh - triggerRect.bottom - margin - gap);
  const spaceAbove = Math.max(0, triggerRect.top - margin - gap);
  const desiredHeight = Math.max(measuredHeight ?? 0, preferredHeight);

  // Open downward when sufficient space exists; flip upward when constrained below and more room above.
  const openUpward = spaceBelow < Math.min(desiredHeight, 260) && spaceAbove > spaceBelow;

  const placement: PopoverPlacement = openUpward ? "top" : "bottom";
  const availableSpace = openUpward ? spaceAbove : spaceBelow;
  const maxHeight = Math.max(
    MIN_POPOVER_HEIGHT,
    Math.min(Math.floor(availableSpace), vh - margin * 2)
  );

  const maxAllowedWidth = Math.max(200, vw - margin * 2);
  const effectiveWidth = Math.min(preferredWidth ?? minWidth ?? 280, maxAllowedWidth);

  let left = align === "end" ? triggerRect.right - effectiveWidth : triggerRect.left;
  if (left + effectiveWidth > vw - margin) {
    left = vw - margin - effectiveWidth;
  }
  if (left < margin) {
    left = margin;
  }

  const style: CSSProperties = {
    position: "fixed",
    left: `${Math.round(left)}px`,
    maxWidth: `${Math.round(maxAllowedWidth)}px`,
    maxHeight: `${maxHeight}px`,
  };

  if (preferredWidth !== undefined) {
    style.width = `${Math.round(effectiveWidth)}px`;
  } else if (minWidth !== undefined) {
    style.minWidth = `${Math.round(Math.min(minWidth, maxAllowedWidth))}px`;
  }

  if (openUpward) {
    style.bottom = `${Math.round(vh - triggerRect.top + gap)}px`;
    style.top = "auto";
  } else {
    style.top = `${Math.round(triggerRect.bottom + gap)}px`;
    style.bottom = "auto";
  }

  return { placement, style, maxHeight };
}

export function usePopoverPosition({
  open,
  triggerRef,
  popoverRef,
  preferredHeight = DEFAULT_PREFERRED_HEIGHT,
  minWidth,
  preferredWidth,
  margin = DEFAULT_MARGIN,
  gap = DEFAULT_GAP,
  align = "start",
}: UsePopoverPositionOptions): PopoverPositionResult {
  const [position, setPosition] = useState<PopoverPositionResult>({
    placement: "bottom",
    style: { position: "fixed", visibility: "hidden" },
    maxHeight: preferredHeight,
  });

  useLayoutEffect(() => {
    if (!open) return;

    const update = () => {
      const triggerEl = triggerRef.current;
      if (!triggerEl) return;

      const triggerRect = triggerEl.getBoundingClientRect();
      const vv = window.visualViewport;
      const viewportWidth = vv?.width ?? document.documentElement.clientWidth ?? window.innerWidth;
      const viewportHeight =
        vv?.height ?? document.documentElement.clientHeight ?? window.innerHeight;
      const measuredHeight = popoverRef.current?.scrollHeight;

      setPosition(
        computePopoverGeometry({
          triggerRect,
          viewportWidth,
          viewportHeight,
          measuredHeight,
          preferredHeight,
          preferredWidth,
          minWidth,
          margin,
          gap,
          align,
        })
      );
    };

    update();
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    window.visualViewport?.addEventListener("resize", update);
    window.visualViewport?.addEventListener("scroll", update);

    return () => {
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
      window.visualViewport?.removeEventListener("resize", update);
      window.visualViewport?.removeEventListener("scroll", update);
    };
  }, [open, triggerRef, popoverRef, preferredHeight, minWidth, preferredWidth, margin, gap, align]);

  return position;
}
