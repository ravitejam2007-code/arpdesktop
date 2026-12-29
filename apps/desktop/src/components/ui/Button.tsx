import type { ButtonHTMLAttributes, ReactNode } from "react";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary";
  children: ReactNode;
}

export function Button({
  variant = "primary",
  className = "",
  type = "button",
  children,
  ...rest
}: ButtonProps) {
  const classes = `arp-btn arp-btn--${variant}${className ? ` ${className}` : ""}`;
  return (
    <button type={type} className={classes} {...rest}>
      {children}
    </button>
  );
}
