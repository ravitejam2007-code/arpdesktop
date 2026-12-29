import type { ReactNode } from "react";

interface CardProps {
  children: ReactNode;
  className?: string;
}

export function Card({ children, className = "" }: CardProps) {
  return <section className={`arp-card${className ? ` ${className}` : ""}`}>{children}</section>;
}
