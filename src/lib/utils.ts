export function formatRelativeTime(isoString: string): string {
  const date = new Date(isoString);
  const diffMs = Date.now() - date.getTime();
  const diffSec = Math.max(0, Math.floor(diffMs / 1000));

  if (diffSec < 60) return "just now";
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  const diffDay = Math.floor(diffHr / 24);
  return `${diffDay}d ago`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatAppName(bundleId: string | null): string | null {
  if (!bundleId) return null;
  if (bundleId === "com.tinyspeck.slackmacgap" || bundleId.toLowerCase() === "slack.exe") return "Slack";
  if (/\.exe$/i.test(bundleId)) return bundleId.slice(0, -4);
  const parts = bundleId.split(".");
  return parts[parts.length - 1] || bundleId;
}

export function getFileName(fullPath: string): string {
  const normalized = fullPath.replace(/\\/g, "/");
  const parts = normalized.split("/");
  return parts[parts.length - 1] || fullPath;
}

export function maskSecureText(text: string): string {
  const chars = Array.from(text.trim());
  if (chars.length <= 4) return "***";
  return `${chars.slice(0, 2).join("")}***${chars.slice(-2).join("")}`;
}
