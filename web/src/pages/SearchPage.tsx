import { Link, useNavigate, useParams, useSearchParams } from "react-router-dom";
import { useEffect, useState } from "react";
import { api } from "../api/client";
import type { EvidenceSearchHitView } from "../api/types";
import type { CaseView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { Pagination } from "../components/Pagination";
import { StatusBadge } from "../components/StatusBadge";
import { useDebouncedValue } from "../hooks/useDebouncedValue";
import { formatBytes } from "../utils/format";

const PAGE_SIZE = 50;
const DEBOUNCE_MS = 300;

function formatScore(score: number): string {
  if (score >= 10) return score.toFixed(1);
  return score.toFixed(2);
}

function Snippet({ text }: { text: string }) {
  const parts = text.split(/(<mark>.*?<\/mark>)/g);
  return (
    <p className="mt-2 text-sm text-slate-400">
      {parts.map((part, index) => {
        if (part.startsWith("<mark>") && part.endsWith("</mark>")) {
          return (
            <mark key={index} className="rounded bg-cyan-500/30 px-0.5 text-cyan-200">
              {part.slice(6, -7)}
            </mark>
          );
        }
        return <span key={index}>{part}</span>;
      })}
    </p>
  );
}

function formatArtifactLabel(group: string, key?: string | null): string {
  if (key) return `${group} / ${key}`;
  return group;
}

function SearchResultRow({ hit }: { hit: EvidenceSearchHitView }) {
  const { evidence, score, matches } = hit;
  const displayMatches = matches.slice(0, 2);

  return (
    <Link
      to={`/evidences/${encodeURIComponent(evidence.id)}`}
      className="block rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3 transition hover:border-cyan-500/40"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium text-cyan-300">{evidence.source_key}</p>
          <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-slate-500">
            {evidence.mime_type && <span>{evidence.mime_type}</span>}
            <span>{formatBytes(evidence.size)}</span>
            <span className="font-mono">{evidence.hash_sha256.slice(0, 12)}…</span>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <StatusBadge value={evidence.status} />
          <span className="rounded-full border border-cyan-500/30 bg-cyan-500/10 px-2 py-0.5 text-xs font-medium text-cyan-300">
            {formatScore(score)}
          </span>
        </div>
      </div>
      {displayMatches.length > 0 ? (
        displayMatches.map((match, index) => (
          <div key={index}>
            {match.artifact_group && (
              <p className="mt-2 text-xs font-medium text-amber-300/90">
                Artefato: {formatArtifactLabel(match.artifact_group, match.artifact_key)}
              </p>
            )}
            {match.snippet ? (
              <Snippet text={match.snippet} />
            ) : (
              <p className="mt-2 text-sm text-slate-500">Match em {match.field}</p>
            )}
          </div>
        ))
      ) : (
        matches.length > 0 && (
          <p className="mt-2 text-sm text-slate-500">
            Match em {matches.map((match) => match.field).join(", ")}
          </p>
        )
      )}
    </Link>
  );
}

export function SearchPage() {
  const { caseId } = useParams();
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();

  const initialQuery = searchParams.get("q") ?? "";
  const initialOffset = Number.parseInt(searchParams.get("offset") ?? "0", 10);

  const [input, setInput] = useState(initialQuery);
  const [offset, setOffset] = useState(Number.isFinite(initialOffset) ? initialOffset : 0);
  const [results, setResults] = useState<EvidenceSearchHitView[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);

  const debouncedQuery = useDebouncedValue(input.trim(), DEBOUNCE_MS);

  useEffect(() => {
    if (!caseId) return;
    api
      .getCase(caseId)
      .then(setCaseView)
      .catch(() => setCaseView(null));
  }, [caseId]);

  useEffect(() => {
    if (!caseId) return;

    const params = new URLSearchParams();
    if (debouncedQuery) params.set("q", debouncedQuery);
    if (offset > 0) params.set("offset", String(offset));
    setSearchParams(params, { replace: true });
  }, [caseId, debouncedQuery, offset, setSearchParams]);

  useEffect(() => {
    if (!caseId) return;

    if (debouncedQuery.length < 2) {
      setResults([]);
      setTotal(0);
      setError(null);
      setLoading(false);
      return;
    }

    let cancelled = false;
    setLoading(true);
    setError(null);

    api
      .searchEvidences(caseId, debouncedQuery, { limit: PAGE_SIZE, offset })
      .then((page) => {
        if (cancelled) return;
        setResults(page.items);
        setTotal(page.total);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : "failed");
        setResults([]);
        setTotal(0);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [caseId, debouncedQuery, offset]);

  useEffect(() => {
    setOffset(0);
  }, [debouncedQuery]);

  if (!caseId) return null;

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    if (!caseId) return;
    const trimmed = input.trim();
    if (trimmed.length < 2) return;
    setOffset(0);
    navigate(
      `/cases/${encodeURIComponent(caseId)}/search?q=${encodeURIComponent(trimmed)}`,
      { replace: true },
    );
  }

  return (
    <div>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          {
            label: caseView?.name ?? "…",
            to: caseView
              ? `/cases/${encodeURIComponent(caseId)}`
              : undefined,
          },
          { label: "Busca" },
        ]}
      />
      <h1 className="mb-4 text-2xl font-semibold">Busca</h1>

      <form onSubmit={handleSubmit} className="mb-6">
        <input
          type="search"
          value={input}
          onChange={(event) => setInput(event.target.value)}
          placeholder="Buscar evidências e artefatos por texto, hash ou metadados…"
          autoFocus
          className="w-full rounded-xl border border-slate-700 bg-slate-900/80 px-4 py-3 text-slate-100 placeholder:text-slate-500 focus:border-cyan-500 focus:outline-none"
        />
        <p className="mt-2 text-sm text-slate-500">
          Mínimo 2 caracteres. Resultados ordenados por relevância.
        </p>
      </form>

      {loading && <p className="text-slate-400">Buscando…</p>}
      {error && <p className="text-red-400">{error}</p>}

      {!loading && !error && debouncedQuery.length >= 2 && results.length === 0 && (
        <div className="rounded-xl border border-dashed border-slate-700 px-6 py-10 text-center text-slate-400">
          Nenhum resultado encontrado para &ldquo;{debouncedQuery}&rdquo;.
        </div>
      )}

      {!loading && debouncedQuery.length < 2 && input.trim().length > 0 && (
        <p className="text-slate-500">Digite ao menos 2 caracteres para buscar.</p>
      )}

      {results.length > 0 && (
        <div className="overflow-hidden rounded-xl border border-slate-800">
          <div className="space-y-0 divide-y divide-slate-800 p-2">
            {results.map((hit) => (
              <SearchResultRow key={hit.evidence.id} hit={hit} />
            ))}
          </div>
          <Pagination
            total={total}
            limit={PAGE_SIZE}
            offset={offset}
            onPageChange={setOffset}
          />
        </div>
      )}
    </div>
  );
}
