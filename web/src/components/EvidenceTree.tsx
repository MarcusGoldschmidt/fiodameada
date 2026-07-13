import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../api/client";
import type { EvidenceView } from "../api/types";
import { Pagination } from "./Pagination";
import { StatusBadge } from "./StatusBadge";
import { formatBytes } from "../utils/format";

const PAGE_SIZE = 50;

interface EvidenceTreeProps {
  sourceId: string;
}

interface TreeNodeState {
  expanded: boolean;
  loading: boolean;
  loaded: boolean;
  isLeaf: boolean;
  children: EvidenceView[];
}

export function EvidenceTree({ sourceId }: EvidenceTreeProps) {
  const [roots, setRoots] = useState<EvidenceView[]>([]);
  const [total, setTotal] = useState(0);
  const [offset, setOffset] = useState(0);
  const [nodes, setNodes] = useState<Record<string, TreeNodeState>>({});
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setOffset(0);
  }, [sourceId]);

  useEffect(() => {
    setLoading(true);
    setError(null);
    api
      .listRootEvidencesBySource(sourceId, { limit: PAGE_SIZE, offset })
      .then((page) => {
        setRoots(page.items);
        setTotal(page.total);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [sourceId, offset]);

  const handlePageChange = useCallback((nextOffset: number) => {
    setNodes({});
    setOffset(nextOffset);
  }, []);

  const loadChildren = useCallback(async (evidenceId: string) => {
    setNodes((current) => ({
      ...current,
      [evidenceId]: {
        expanded: true,
        loading: true,
        loaded: current[evidenceId]?.loaded ?? false,
        isLeaf: current[evidenceId]?.isLeaf ?? false,
        children: current[evidenceId]?.children ?? [],
      },
    }));

    try {
      const children = await api.listEvidencesByParent(evidenceId);
      setNodes((current) => ({
        ...current,
        [evidenceId]: {
          expanded: true,
          loading: false,
          loaded: true,
          isLeaf: children.length === 0,
          children,
        },
      }));
    } catch (err) {
      setError(err instanceof Error ? err.message : "failed to load children");
      setNodes((current) => ({
        ...current,
        [evidenceId]: {
          expanded: false,
          loading: false,
          loaded: true,
          isLeaf: true,
          children: [],
        },
      }));
    }
  }, []);

  const toggleNode = useCallback(
    async (evidenceId: string) => {
      const node = nodes[evidenceId];
      if (node?.expanded) {
        setNodes((current) => ({
          ...current,
          [evidenceId]: { ...current[evidenceId], expanded: false },
        }));
        return;
      }

      if (!node?.loaded) {
        await loadChildren(evidenceId);
        return;
      }

      setNodes((current) => ({
        ...current,
        [evidenceId]: { ...current[evidenceId], expanded: true },
      }));
    },
    [loadChildren, nodes],
  );

  if (loading) return <p className="text-slate-400">Loading evidences…</p>;
  if (error && roots.length === 0) return <p className="text-red-400">{error}</p>;

  if (roots.length === 0) {
    return (
      <div className="rounded-xl border border-dashed border-slate-700 p-6 text-center text-sm text-slate-400">
        No evidences for this source.
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-xl border border-slate-800">
      {error && <p className="border-b border-slate-800 px-4 py-2 text-sm text-red-400">{error}</p>}
      <ul className="divide-y divide-slate-800">
        {roots.map((evidence) => (
          <EvidenceTreeNode
            key={evidence.id}
            evidence={evidence}
            depth={0}
            nodes={nodes}
            onToggle={toggleNode}
          />
        ))}
      </ul>
      <Pagination
        total={total}
        limit={PAGE_SIZE}
        offset={offset}
        onPageChange={handlePageChange}
      />
    </div>
  );
}

interface EvidenceTreeNodeProps {
  evidence: EvidenceView;
  depth: number;
  nodes: Record<string, TreeNodeState>;
  onToggle: (evidenceId: string) => void;
}

function EvidenceTreeNode({ evidence, depth, nodes, onToggle }: EvidenceTreeNodeProps) {
  const node = nodes[evidence.id];
  const expanded = node?.expanded ?? false;
  const showToggle = !node?.isLeaf;

  return (
    <li>
      <div
        className="flex items-center gap-2 px-4 py-2 hover:bg-slate-900/40"
        style={{ paddingLeft: `${depth * 16 + 16}px` }}
      >
        <button
          type="button"
          onClick={() => onToggle(evidence.id)}
          disabled={node?.loading || node?.isLeaf}
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded text-slate-500 hover:bg-slate-800 hover:text-slate-200 disabled:cursor-default disabled:opacity-30"
          aria-label={expanded ? "Collapse" : "Expand"}
        >
          {node?.loading ? "…" : showToggle || !node?.loaded ? (expanded ? "▾" : "▸") : ""}
        </button>
        <Link
          to={`/evidences/${encodeURIComponent(evidence.id)}`}
          className="min-w-0 flex-1 truncate font-medium text-cyan-300 hover:underline"
        >
          {evidence.source_key}
        </Link>
        <StatusBadge value={String(evidence.status)} />
        <span className="hidden shrink-0 text-xs text-slate-500 sm:inline">
          {evidence.mime_type ?? "—"}
        </span>
        <span className="shrink-0 text-xs text-slate-500">{formatBytes(evidence.size)}</span>
      </div>
      {expanded && node && node.children.length > 0 && (
        <ul>
          {node.children.map((child) => (
            <EvidenceTreeNode
              key={child.id}
              evidence={child}
              depth={depth + 1}
              nodes={nodes}
              onToggle={onToggle}
            />
          ))}
        </ul>
      )}
    </li>
  );
}
