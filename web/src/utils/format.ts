const UNITS = ["B", "KB", "MB", "GB", "TB"] as const;
const BASE = 1024;

export function formatBytes(bytes: number): string {
  if (bytes < BASE) {
    return `${bytes} B`;
  }

  let value = bytes;
  let unitIndex = 0;

  while (value >= BASE && unitIndex < UNITS.length - 1) {
    value /= BASE;
    unitIndex += 1;
  }

  const rounded = Math.round(value * 10) / 10;
  if (Number.isInteger(rounded)) {
    return `${rounded} ${UNITS[unitIndex]}`;
  }

  return `${rounded.toFixed(1)} ${UNITS[unitIndex]}`;
}
