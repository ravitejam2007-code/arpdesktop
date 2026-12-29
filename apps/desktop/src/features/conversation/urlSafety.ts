const SAFE_URL_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

export function safeUrlTransform(url: string): string {
  const trimmed = url.trim();
  if (!trimmed) return "";
  if (trimmed.startsWith("#")) return trimmed;

  try {
    const parsed = new URL(trimmed, "https://arpcode.invalid");
    if (trimmed.startsWith("/") && !trimmed.startsWith("//")) {
      return "";
    }
    if (!SAFE_URL_PROTOCOLS.has(parsed.protocol)) {
      return "";
    }
    return parsed.href;
  } catch {
    return "";
  }
}
