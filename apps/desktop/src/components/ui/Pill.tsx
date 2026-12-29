import type { ReactNode } from "react";

interface PillProps {
  children: ReactNode;
  muted?: boolean;
}

export function Pill({ children, muted = false }: PillProps) {
  return <span className={`arp-pill${muted ? " arp-pill--muted" : ""}`}>{children}</span>;
}
