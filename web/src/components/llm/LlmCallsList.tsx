import { useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../../api/client";
import type { LlmCallView } from "../../api/types";
import { JsonBlock } from "../JsonBlock";
import { StatusBadge } from "../StatusBadge";

function formatTimestamp(iso: string): string {
  return new Date(iso).toLocaleString();
}

function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "—";
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

function kindLabel(kind: string): string {
  return kind
    .split("_")
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(" ");
}

function LlmCallDetails({ call }: { call: LlmCallView }) {
  const [open, setOpen] = useState(false);
  const [fullCall, setFullCall] = useState<LlmCallView | null>(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);

  const handleToggle = async () => {
    if (open) {
      setOpen(false);
      return;
    }
    setOpen(true);
    if (fullCall || call.prompt || call.raw_response) return;

    setLoading(true);
    setLoadError(null);
    try {
      const detail = await api.getLlmCall(call.id);
      setFullCall(detail);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : "failed to load");
    } finally {
      setLoading(false);
    }
  };

  const display = fullCall ?? call;
  const prompt = display.prompt ?? display.prompt_preview;
  const response = display.raw_response ?? display.response_preview;

  return (
    <div className="mt-2">
      <button
        type="button"
        onClick={() => void handleToggle()}
        className="text-xs text-slate-500 hover:text-cyan-300"
      >
        {open ? "Hide details" : "Show details"}
      </button>
      {open && (
        <div className="mt-2 space-y-3">
          {loading && <p className="text-xs text-slate-500">Loading…</p>}
          {loadError && (
            <p className="text-xs text-red-400">{loadError}</p>
          )}
          {prompt && (
            <div>
              <p className="mb-1 text-xs font-medium text-slate-400">Prompt</p>
              <pre className="max-h-64 overflow-auto rounded-lg border border-slate-800 bg-slate-950/50 p-3 text-xs text-slate-300 whitespace-pre-wrap">
                {prompt}
              </pre>
            </div>
          )}
          {response && (
            <div>
              <p className="mb-1 text-xs font-medium text-slate-400">Response</p>
              <pre className="max-h-64 overflow-auto rounded-lg border border-slate-800 bg-slate-950/50 p-3 text-xs text-slate-300 whitespace-pre-wrap">
                {response}
              </pre>
            </div>
          )}
          {display.context?.query && (
            <div>
              <p className="mb-1 text-xs font-medium text-slate-400">Query</p>
              <p className="text-xs text-slate-300">{display.context.query}</p>
            </div>
          )}
          {(display.context?.hits?.length ?? 0) > 0 && (
            <p className="text-xs text-slate-500">
              {display.context.hits!.length} context chunks
            </p>
          )}
          {(display.context?.entity_refs?.length ?? 0) > 0 && (
            <p className="text-xs text-slate-500">
              {display.context.entity_refs!.length} entity refs
            </p>
          )}
          <div>
            <p className="mb-1 text-xs font-medium text-slate-400">
              Parsed output
            </p>
            <JsonBlock value={display.parsed_output} />
          </div>
        </div>
      )}
    </div>
  );
}

export function LlmCallsList({ calls }: { calls: LlmCallView[] }) {
  if (calls.length === 0) {
    return (
      <p className="text-sm text-slate-500">No LLM calls recorded for this job.</p>
    );
  }

  return (
    <ol className="space-y-4">
      {calls.map((call) => (
        <li
          key={call.id}
          className="relative rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3 pl-8"
        >
          <span className="absolute left-3 top-4 h-2 w-2 rounded-full bg-cyan-600/60" />
          <div className="flex flex-wrap items-center gap-2">
            <StatusBadge value={kindLabel(call.kind)} />
            <span className="text-xs text-slate-400">
              {call.provider} / {call.model}
            </span>
            <span className="text-xs tabular-nums text-slate-500">
              {formatDuration(call.duration_ms)}
            </span>
            <span className="text-xs text-slate-500">
              {formatTimestamp(call.created_at)}
            </span>
            {call.error && <StatusBadge value="error" />}
          </div>

          <div className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-xs text-slate-500">
            {call.seq > 0 && <span>seq {call.seq}</span>}
            {call.round != null && <span>round {call.round}</span>}
            {call.evidence_id && (
              <span>
                Evidence{" "}
                <Link
                  to={`/evidences/${encodeURIComponent(call.evidence_id)}`}
                  className="font-mono text-cyan-300 hover:underline"
                >
                  {call.evidence_id}
                </Link>
              </span>
            )}
            {call.artifact_id && (
              <span>
                Artifact{" "}
                <Link
                  to={`/artifacts/${encodeURIComponent(call.artifact_id)}`}
                  className="font-mono text-cyan-300 hover:underline"
                >
                  {call.artifact_id}
                </Link>
              </span>
            )}
          </div>

          {call.error && (
            <p className="mt-2 text-xs text-red-300">{call.error}</p>
          )}

          <LlmCallDetails call={call} />
        </li>
      ))}
    </ol>
  );
}
