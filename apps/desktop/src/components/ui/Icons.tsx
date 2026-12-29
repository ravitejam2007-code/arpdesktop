interface IconProps {
  className?: string;
}

export function IconFolder({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="15"
      height="15"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M2 4.25C2 3.56 2.56 3 3.25 3H6.1l1.3 1.5h5.35c.69 0 1.25.56 1.25 1.25v6c0 .69-.56 1.25-1.25 1.25H3.25C2.56 13 2 12.44 2 11.75V4.25Z"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconGitBranch({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="15"
      height="15"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="5" cy="3.75" r="1.5" stroke="currentColor" strokeWidth="1.25" />
      <circle cx="5" cy="12.25" r="1.5" stroke="currentColor" strokeWidth="1.25" />
      <circle cx="11.5" cy="5.75" r="1.5" stroke="currentColor" strokeWidth="1.25" />
      <path
        d="M5 5.25v5.5M5 9.5c0-1.5 1.2-2.25 3.25-2.25h1.75"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconChevronDown({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M4.25 6.25 8 10l3.75-3.75"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconPlus({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="15"
      height="15"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M8 3.25v9.5M3.25 8h9.5"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconArrowUp({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="15"
      height="15"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M8 12.5V3.5M4.25 7.25 8 3.5l3.75 3.75"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconRefresh({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M12.75 7.75A4.75 4.75 0 1 1 11.1 4.1M12.75 2.75v2.6h-2.6"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconClose({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M4.5 4.5 11.5 11.5M11.5 4.5 4.5 11.5"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
      />
    </svg>
  );
}
