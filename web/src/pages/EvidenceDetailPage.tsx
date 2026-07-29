import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, EvidenceDetailView, EvidenceView, SourceView } from "../api/types";
import { Breadcrumbs, type BreadcrumbItem } from "../components/Breadcrumbs";
import { EvidenceContentActions } from "../components/ContentActions";
import { JsonBlock } from "../components/JsonBlock";
import { StatusBadge } from "../components/StatusBadge";
import { evidenceLabel } from "../utils/breadcrumb";
import { formatBytes } from "../utils/format";

type Tab =
  | "summary"
  | "artifacts"
  | "extractors"
  | "children"
  | "jobs"
  | "chunks"
  | "mentions"
  | "relations";

const tabs: Tab[] = [
  "summary",
  "artifacts",
  "extractors",
  "children",
  "jobs",
  "chunks",
  "mentions",
  "relations",
];

function truncateText(text: string, max = 200): string {
  if (text.length <= max) return text;
  return `${text.slice(0, max)}…`;
}

export function EvidenceDetailPage() {
  const { evidenceId } = useParams();
  const [detail, setDetail] = useState<EvidenceDetailView | null>(null);
  const [parent, setParent] = useState<EvidenceView | null>(null);
  const [root, setRoot] = useState<EvidenceView | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [source, setSource] = useState<SourceView | null>(null);
  const [tab, setTab] = useState<Tab>("summary");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!evidenceId) return;
    api
      .getEvidence(evidenceId)
      .then(async (data) => {
        setDetail(data);
        const [caseData, sourceData] = await Promise.all([
          api.getCase(data.case_id),
          api.getSource(data.source_id),
        ]);
        setCaseView(caseData);
        setSource(sourceData);
        if (data.parent_evidence_id) {
          try {
            const parentData = await api.getEvidence(data.parent_evidence_id);
            setParent(parentData);
          } catch {
            setParent(null);
          }
        } else {
          setParent(null);
        }
        if (data.root_evidence_id) {
          try {
            const rootData = await api.getEvidence(data.root_evidence_id);
            setRoot(rootData);
          } catch {
            setRoot(null);
          }
        } else {
          setRoot(null);
        }
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [evidenceId]);

  if (!evidenceId) return null;
  if (loading) return <p className="text-slate-400">Loading evidence…</p>;
  if (error) return <p className="text-red-400">{error}</p>;
  if (!detail) return null;

  const breadcrumbItems: BreadcrumbItem[] = [
    { label: "Cases", to: "/" },
  ];

  if (caseView) {
    breadcrumbItems.push({
      label: caseView.name,
      to: `/cases/${encodeURIComponent(caseView.id)}`,
    });
  }

  if (source) {
    breadcrumbItems.push({
      label: source.name,
      to: `/sources/${encodeURIComponent(source.id)}/evidences`,
    });
  }

  if (detail.root_evidence_id && detail.root_evidence_id !== detail.parent_evidence_id) {
    breadcrumbItems.push({
      label: evidenceLabel(root?.source_key ?? detail.root_evidence_id),
      title: root?.source_key ?? detail.root_evidence_id,
      to: `/evidences/${encodeURIComponent(detail.root_evidence_id)}`,
    });
  }

  if (detail.parent_evidence_id) {
    breadcrumbItems.push({
      label: evidenceLabel(parent?.source_key ?? detail.parent_evidence_id),
      title: parent?.source_key ?? detail.parent_evidence_id,
      to: `/evidences/${encodeURIComponent(detail.parent_evidence_id)}`,
    });
  }

  breadcrumbItems.push({
    label: evidenceLabel(detail.source_key),
    title: detail.source_key,
  });

  const tabCounts: Partial<Record<Tab, number>> = {
    artifacts: detail.artifacts.length,
    extractors: detail.extractor_runs.length,
    children: detail.children.length,
    jobs: detail.jobs.length,
    chunks: detail.chunks.length,
    mentions: detail.mentions.length,
    relations: detail.relations.length,
  };

  return (
    <div className="space-y-4">
      <Breadcrumbs items={breadcrumbItems} />

      <div className="flex items-center gap-3">
        <h1 className="text-2xl font-semibold">{detail.source_key}</h1>
        <StatusBadge value={String(detail.status)} />
      </div>

      {detail.root_evidence_id && detail.root_evidence_id !== detail.parent_evidence_id && (
        <div className="text-sm">
          <span className="text-slate-500">Evidência raiz: </span>
          <Link
            to={`/evidences/${encodeURIComponent(detail.root_evidence_id)}`}
            className="text-cyan-300 hover:underline"
          >
            {root?.source_key ?? detail.root_evidence_id}
          </Link>
        </div>
      )}

      {detail.parent_evidence_id && (
        <div className="text-sm">
          <span className="text-slate-500">Evidência pai: </span>
          <Link
            to={`/evidences/${encodeURIComponent(detail.parent_evidence_id)}`}
            className="text-cyan-300 hover:underline"
          >
            {parent?.source_key ?? detail.parent_evidence_id}
          </Link>
        </div>
      )}

      <EvidenceContentActions
        evidenceId={detail.id}
        mimeType={detail.mime_type ?? detail.storage_content_type}
        storageKey={detail.storage_key}
        localPath={detail.local_path}
        filename={detail.source_key.split(/[/\\]/).pop() ?? detail.source_key}
      />

      <div className="flex flex-wrap gap-2">
        {tabs.map((name) => (
          <button
            key={name}
            type="button"
            onClick={() => setTab(name)}
            className={`flex items-center gap-1.5 rounded-full px-3 py-1 text-sm ${
              tab === name
                ? "bg-cyan-500/20 text-cyan-300"
                : "bg-slate-800 text-slate-400 hover:text-slate-200"
            }`}
          >
            <span>{name}</span>
            {tabCounts[name] !== undefined && (
              <span className="rounded-full bg-slate-700/80 px-1.5 py-0.5 text-xs tabular-nums text-slate-300">
                {tabCounts[name]}
              </span>
            )}
          </button>
        ))}
      </div>

      {tab === "summary" && (
        <div className="space-y-3 text-sm">
          <div><span className="text-slate-500">id:</span> <span className="font-mono">{detail.id}</span></div>
          <div><span className="text-slate-500">mime:</span> {detail.mime_type ?? "—"}</div>
          <div><span className="text-slate-500">size:</span> {formatBytes(detail.size)}</div>
          <div><span className="text-slate-500">local:</span> {detail.local_path ?? "—"}</div>
          <div><span className="text-slate-500">storage:</span> {detail.storage_key ?? "—"}</div>
          <JsonBlock value={detail.properties} />
        </div>
      )}

      {tab === "artifacts" && (
        <div className="space-y-2">
          {detail.artifacts.length === 0 && (
            <p className="text-sm text-slate-400">No artifacts.</p>
          )}
          {detail.artifacts.map((artifact) => (
            <Link
              key={artifact.id}
              to={`/artifacts/${encodeURIComponent(artifact.id)}`}
              className="block rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3 hover:border-cyan-500/40"
            >
              <div className="font-mono text-sm text-cyan-300">
                {artifact.artifact_group}:{artifact.artifact_key}
              </div>
            </Link>
          ))}
        </div>
      )}

      {tab === "extractors" && (
        <div className="space-y-2">
          {detail.extractor_runs.map((run) => (
            <div key={run.id} className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3">
              <div className="flex items-center gap-2">
                <span className="font-medium">{run.extractor_kind}</span>
                <StatusBadge value={run.status} />
              </div>
              <div className="mt-1 text-xs text-slate-500">
                artifacts {run.artifacts_count} · {run.metrics_duration_ms}ms
              </div>
            </div>
          ))}
        </div>
      )}

      {tab === "children" && (
        <div className="space-y-2">
          {detail.children.length === 0 && (
            <p className="text-sm text-slate-400">No child evidences.</p>
          )}
          {detail.children.map((child) => (
            <Link
              key={child.id}
              to={`/evidences/${encodeURIComponent(child.id)}`}
              className="block rounded-lg border border-slate-800 px-4 py-3 hover:border-cyan-500/40"
            >
              {child.source_key}
            </Link>
          ))}
        </div>
      )}

      {tab === "jobs" && (
        <div className="space-y-2">
          {detail.jobs.length === 0 && (
            <p className="text-sm text-slate-400">No jobs.</p>
          )}
          {detail.jobs.map((job) => (
            <Link
              key={job.id}
              to={`/jobs/${encodeURIComponent(job.id)}`}
              className="block rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3 hover:border-cyan-500/40"
            >
              <div className="flex items-center gap-2">
                <span className="font-mono text-sm">{job.topic}</span>
                <StatusBadge value={String(job.status)} />
              </div>
            </Link>
          ))}
        </div>
      )}

      {tab === "chunks" && (
        <div className="space-y-2">
          {detail.chunks.length === 0 && (
            <p className="text-sm text-slate-400">No chunks.</p>
          )}
          {detail.chunks.map((chunk) => (
            <div
              key={chunk.id}
              className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
            >
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span className="font-mono text-cyan-300">#{chunk.chunk_index}</span>
                <span className="text-slate-500">{chunk.source_kind}</span>
                <span className="text-xs text-slate-500">
                  span {chunk.span_start}–{chunk.span_end}
                </span>
                {chunk.has_embedding && (
                  <span className="rounded-full bg-emerald-500/10 px-2 py-0.5 text-xs text-emerald-300">
                    embedded
                  </span>
                )}
                {chunk.artifact_id && (
                  <Link
                    to={`/artifacts/${encodeURIComponent(chunk.artifact_id)}`}
                    className="font-mono text-xs text-cyan-300 hover:underline"
                  >
                    {chunk.artifact_id}
                  </Link>
                )}
              </div>
              <p className="mt-2 text-sm text-slate-300">{truncateText(chunk.text)}</p>
              {chunk.embedding_model && (
                <p className="mt-1 text-xs text-slate-500">{chunk.embedding_model}</p>
              )}
            </div>
          ))}
        </div>
      )}

      {tab === "mentions" && (
        <div className="space-y-2">
          {detail.mentions.length === 0 && (
            <p className="text-sm text-slate-400">No mentions.</p>
          )}
          {detail.mentions.map((mention) => (
            <div
              key={mention.id}
              className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
            >
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium text-cyan-300">{mention.entity_display_name}</span>
                <span className="rounded-full bg-slate-800 px-2 py-0.5 text-xs text-slate-400">
                  {mention.entity_type}
                </span>
                {mention.confidence != null && (
                  <span className="text-xs text-slate-500">
                    confidence {mention.confidence.toFixed(2)}
                  </span>
                )}
              </div>
              {mention.span_text && (
                <p className="mt-2 text-sm text-slate-300">&ldquo;{mention.span_text}&rdquo;</p>
              )}
              <div className="mt-1 flex flex-wrap gap-3 text-xs text-slate-500">
                <span className="font-mono">{mention.entity_id}</span>
                <span>{mention.extractor}</span>
                {mention.artifact_id && (
                  <Link
                    to={`/artifacts/${encodeURIComponent(mention.artifact_id)}`}
                    className="font-mono text-cyan-300 hover:underline"
                  >
                    {mention.artifact_id}
                  </Link>
                )}
                {mention.root_evidence_id && (
                  <Link
                    to={`/evidences/${encodeURIComponent(mention.root_evidence_id)}`}
                    className="font-mono text-cyan-300 hover:underline"
                  >
                    root: {mention.root_evidence_id}
                  </Link>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      {tab === "relations" && (
        <div className="space-y-2">
          {detail.relations.length === 0 && (
            <p className="text-sm text-slate-400">No relations.</p>
          )}
          {detail.relations.map((relation) => (
            <div
              key={relation.id}
              className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
            >
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span className="font-medium">{relation.kind}</span>
                <StatusBadge value={relation.review_status} />
                <span className="text-xs text-slate-500">
                  confidence {relation.confidence.toFixed(2)}
                </span>
              </div>
              <div className="mt-2 font-mono text-xs text-slate-400">
                {relation.from_id} → {relation.to_id}
              </div>
              {relation.justification && (
                <p className="mt-2 text-sm text-slate-300">{relation.justification}</p>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
