import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView } from "../api/types";

export function CasesPage() {
  const [cases, setCases] = useState<CaseView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api
      .listCases()
      .then(setCases)
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p className="text-slate-400">Loading cases…</p>;
  if (error) return <p className="text-red-400">{error}</p>;

  if (cases.length === 0) {
    return (
      <div className="rounded-xl border border-dashed border-slate-700 p-8 text-center">
        <h2 className="text-lg font-medium">No cases yet</h2>
        <p className="mt-2 text-sm text-slate-400">
          Run <code className="rounded bg-slate-800 px-1">meada run --folder &lt;path&gt;</code>{" "}
          to ingest data, then refresh.
        </p>
      </div>
    );
  }

  return (
    <div>
      <h1 className="mb-4 text-2xl font-semibold">Cases</h1>
      <div className="overflow-hidden rounded-xl border border-slate-800">
        <table className="min-w-full text-left text-sm">
          <thead className="bg-slate-900/80 text-slate-500">
            <tr>
              <th className="px-4 py-3">Name</th>
              <th className="px-4 py-3">ID</th>
              <th className="px-4 py-3">Created</th>
            </tr>
          </thead>
          <tbody>
            {cases.map((item) => (
              <tr key={item.id} className="border-t border-slate-800 hover:bg-slate-900/40">
                <td className="px-4 py-3">
                  <Link
                    to={`/cases/${encodeURIComponent(item.id)}/status`}
                    className="font-medium text-cyan-300 hover:underline"
                  >
                    {item.name}
                  </Link>
                </td>
                <td className="px-4 py-3 font-mono text-xs text-slate-400">{item.id}</td>
                <td className="px-4 py-3 text-slate-400">
                  {new Date(item.created_at).toLocaleString()}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
