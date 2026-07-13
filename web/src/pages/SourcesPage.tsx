import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, SourceView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";

export function SourcesPage() {
  const { caseId } = useParams();
  const [sources, setSources] = useState<SourceView[]>([]);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    if (!caseId) return;
    Promise.all([api.listSources(caseId), api.getCase(caseId)])
      .then(([sourcesData, caseData]) => {
        setSources(sourcesData);
        setCaseView(caseData);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [caseId]);

  if (!caseId) return null;
  if (loading) return <p className="text-slate-400">Loading sources…</p>;
  if (error) return <p className="text-red-400">{error}</p>;

  return (
    <div>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          {
            label: caseView?.name ?? caseId,
            to: `/cases/${encodeURIComponent(caseId)}/status`,
          },
          { label: "Sources" },
        ]}
      />
      <h1 className="mb-4 text-2xl font-semibold">Sources</h1>
      <div className="overflow-hidden rounded-xl border border-slate-800">
        <table className="min-w-full text-left text-sm">
          <thead className="bg-slate-900/80 text-slate-500">
            <tr>
              <th className="px-4 py-3">Name</th>
              <th className="px-4 py-3">Enabled</th>
              <th className="px-4 py-3">Kind</th>
            </tr>
          </thead>
          <tbody>
            {sources.map((source) => (
              <tr key={source.id} className="border-t border-slate-800 hover:bg-slate-900/40">
                <td className="px-4 py-3">
                  <Link
                    to={`/sources/${encodeURIComponent(source.id)}/evidences`}
                    className="font-medium text-cyan-300 hover:underline"
                  >
                    {source.name}
                  </Link>
                </td>
                <td className="px-4 py-3">{String(source.enabled)}</td>
                <td className="px-4 py-3 font-mono text-xs text-slate-400">
                  {String((source.config as { kind?: string }).kind ?? "—")}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
