import { useEffect, useState } from "react";
import { Navigate, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { JsonBlock } from "../components/JsonBlock";

function formatTimestamp(iso: string | null | undefined): string {
  if (!iso) return "—";
  return new Date(iso).toLocaleString();
}

export function CaseDetailPage() {
  const { caseId } = useParams();
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!caseId) return;
    api
      .getCase(caseId)
      .then(setCaseView)
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [caseId]);

  if (!caseId) return <Navigate to="/" replace />;
  if (loading) return <p className="text-slate-400">Loading case…</p>;
  if (error) return <p className="text-red-400">{error}</p>;
  if (!caseView) return null;

  const hasMetadata = Object.keys(caseView.metadata).length > 0;

  return (
    <div className="space-y-6">
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          { label: caseView.name },
        ]}
      />

      <div>
        <h1 className="text-2xl font-semibold">{caseView.name}</h1>
        <p className="mt-1 font-mono text-sm text-slate-400">{caseView.id}</p>
      </div>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h2 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Summary
        </h2>
        <dl className="grid gap-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
          <div>
            <dt className="text-slate-500">Description</dt>
            <dd className="text-slate-200">{caseView.description ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-slate-500">Created</dt>
            <dd className="text-slate-200">{formatTimestamp(caseView.created_at)}</dd>
          </div>
          <div>
            <dt className="text-slate-500">Updated</dt>
            <dd className="text-slate-200">{formatTimestamp(caseView.updated_at)}</dd>
          </div>
        </dl>
      </section>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h2 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Metadata
        </h2>
        {hasMetadata ? (
          <JsonBlock value={caseView.metadata} />
        ) : (
          <p className="text-sm text-slate-500">No metadata</p>
        )}
      </section>
    </div>
  );
}
