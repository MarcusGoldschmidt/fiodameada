export function formatAvgMs(ms: number): string {
  if (ms < 1000) {
    return `${ms}ms`;
  }
  return `${(ms / 1000).toFixed(1)}s`;
}

export function formatThroughput(countLastHour: number): string {
  const perMin = countLastHour / 60;
  if (perMin === 0) return "0/min";
  const value = perMin >= 10 ? Math.round(perMin) : perMin.toFixed(1);
  return `${value}/min`;
}

export function formatRelativeTime(iso: string): string {
  const diff = Date.now() - new Date(iso).getTime();
  if (diff < 60_000) return `${Math.max(1, Math.floor(diff / 1000))}s ago`;
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
  return new Date(iso).toLocaleTimeString();
}

const TOPIC_LABELS: Record<string, string> = {
  start_loader_run: "Start loader",
  load_pagination: "Load",
  dispatch_evidence: "Dispatch",
  run_extractor: "Extract",
  index_embeddings: "Index embeddings",
  extract_entities: "Extract entities",
  extract_relations: "Extract relations",
  update_graph: "Update graph",
};

export function topicLabel(topic: string): string {
  return TOPIC_LABELS[topic] ?? topic;
}

export const PIPELINE_TOPIC_ORDER = [
  "start_loader_run",
  "load_pagination",
  "dispatch_evidence",
  "run_extractor",
  "index_embeddings",
  "extract_entities",
  "extract_relations",
  "update_graph",
] as const;
