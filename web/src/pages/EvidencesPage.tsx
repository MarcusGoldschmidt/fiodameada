import { useEffect, useState } from "react";
import { useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, SourceView } from "../api/types";
import { Breadcrumbs, type BreadcrumbItem } from "../components/Breadcrumbs";
import { EvidenceTree } from "../components/EvidenceTree";

export function EvidencesPage() {
  const { sourceId } = useParams();
  const [source, setSource] = useState<SourceView | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!sourceId) return;
    api
      .getSource(sourceId)
      .then((sourceData) => {
        setSource(sourceData);
        return api.getCase(sourceData.case_id).then(setCaseView);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [sourceId]);

  if (!sourceId) return null;

  const breadcrumbItems: BreadcrumbItem[] = [
    { label: "Cases", to: "/" },
    {
      label: caseView?.name ?? "…",
      to: caseView
        ? `/cases/${encodeURIComponent(caseView.id)}/status`
        : undefined,
    },
    {
      label: source?.name ?? "…",
      to: source
        ? `/sources/${encodeURIComponent(source.id)}/evidences`
        : undefined,
    },
    { label: "Evidences" },
  ];

  return (
    <div>
      <Breadcrumbs items={breadcrumbItems} />
      <h1 className="mb-4 text-2xl font-semibold">
        Evidences{source ? ` — ${source.name}` : ""}
      </h1>
      {loading && <p className="text-slate-400">Loading…</p>}
      {error && <p className="text-red-400">{error}</p>}
      {!loading && <EvidenceTree sourceId={sourceId} />}
    </div>
  );
}
