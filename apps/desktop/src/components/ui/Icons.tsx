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

export function IconSettings({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="15"
      height="15"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="8" cy="8" r="2.2" stroke="currentColor" strokeWidth="1.25" />
      <path
        d="M6.7 2.2h2.6l.35 1.35c.38.12.74.27 1.07.46l1.23-.69 1.84 1.84-.69 1.23c.19.33.34.69.46 1.07l1.35.35v2.6l-1.35.35c-.12.38-.27.74-.46 1.07l.69 1.23-1.84 1.84-1.23-.69c-.33.19-.69.34-1.07.46l-.35 1.35H6.7l-.35-1.35a4.9 4.9 0 0 1-1.07-.46l-1.23.69-1.84-1.84.69-1.23a4.9 4.9 0 0 1-.46-1.07L1.09 9.3V6.7l1.35-.35c.12-.38.27-.74.46-1.07l-.69-1.23 1.84-1.84 1.23.69c.33-.19.69-.34 1.07-.46L6.7 2.2Z"
        stroke="currentColor"
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconKey({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="5.5" cy="8" r="2.5" stroke="currentColor" strokeWidth="1.25" />
      <path
        d="M8 8h5.5M11.75 8v2M13.5 8v1.5"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconSearch({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="7" cy="7" r="4" stroke="currentColor" strokeWidth="1.25" />
      <path d="m10.2 10.2 3.1 3.1" stroke="currentColor" strokeWidth="1.25" strokeLinecap="round" />
    </svg>
  );
}

export function IconEye({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="13"
      height="13"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M1.75 8S4 4 8 4s6.25 4 6.25 4-2.25 4-6.25 4S1.75 8 1.75 8Z"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinejoin="round"
      />
      <circle cx="8" cy="8" r="1.5" stroke="currentColor" strokeWidth="1.25" />
    </svg>
  );
}

export function IconEyeOff({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="13"
      height="13"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M2.5 2.5 13.5 13.5M6.75 4.2A5.8 5.8 0 0 1 8 4c4 0 6.25 4 6.25 4a10.6 10.6 0 0 1-2.1 2.5M4.1 5.6A10.7 10.7 0 0 0 1.75 8S4 12 8 12c.84 0 1.6-.18 2.28-.47"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconCheck({ className = "arp-icon arp-icon--sm" }: IconProps) {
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
        d="m3.5 8.25 3 3 6-6.5"
        stroke="currentColor"
        strokeWidth="1.45"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconStop({ className = "arp-icon" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
    >
      <rect x="3.5" y="3.5" width="9" height="9" rx="1.8" />
    </svg>
  );
}

export function IconCopy({ className = "arp-icon arp-icon--sm" }: IconProps) {
  return (
    <svg
      width="12"
      height="12"
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <rect
        x="5.5"
        y="5.5"
        width="7.5"
        height="7.5"
        rx="1.5"
        stroke="currentColor"
        strokeWidth="1.25"
      />
      <path
        d="M3 10.5V4a1.5 1.5 0 0 1 1.5-1.5H11"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconHistory({ className = "arp-icon" }: IconProps) {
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
        d="M2.5 4.25h11M2.5 8h11M2.5 11.75h7"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconTrash({ className = "arp-icon arp-icon--sm" }: IconProps) {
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
        d="M3 4.5h10M6 4.5V3.25A1.25 1.25 0 0 1 7.25 2h1.5A1.25 1.25 0 0 1 10 3.25V4.5M4.5 4.5l.6 8.2a1.25 1.25 0 0 0 1.25 1.15h3.3a1.25 1.25 0 0 0 1.25-1.15l.6-8.2"
        stroke="currentColor"
        strokeWidth="1.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconEdit({ className = "arp-icon arp-icon--sm" }: IconProps) {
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
        d="M11.2 2.8a1.4 1.4 0 0 1 2 2L5.6 12.4 2.5 13.5l1.1-3.1 7.6-7.6Z"
        stroke="currentColor"
        strokeWidth="1.2"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconArrowDown({ className = "arp-icon arp-icon--sm" }: IconProps) {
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
        d="M8 3.25v9.5M4.5 9.25 8 12.75l3.5-3.5"
        stroke="currentColor"
        strokeWidth="1.45"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
