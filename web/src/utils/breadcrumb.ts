const DEFAULT_MAX = 48;

export function truncateLabel(text: string, max = DEFAULT_MAX): string {
  if (text.length <= max) return text;
  return `${text.slice(0, max - 1)}…`;
}

export function evidenceLabel(sourceKey: string): string {
  const basename = sourceKey.split(/[/\\]/).pop() ?? sourceKey;
  return truncateLabel(basename);
}

export function artifactLabel(group: string, key: string): string {
  return truncateLabel(`${group}:${key}`);
}
