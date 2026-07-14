import { useCallback, useEffect, useMemo, useState } from "react";
import { Navigate, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, EntityView, RelationView, ReviewStatus } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { EntityDetailPanel } from "../components/graph/EntityDetailPanel";
import { GraphCanvas } from "../components/graph/GraphCanvas";
import { GraphFilters, toggleSet } from "../components/graph/GraphFilters";
import {
  buildGraphModel,
  filterGraphModel,
} from "../components/graph/graphModel";

const LARGE_GRAPH_THRESHOLD = 300;

export function GraphPage() {
  const { caseId } = useParams();
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [entities, setEntities] = useState<EntityView[]>([]);
  const [relations, setRelations] = useState<RelationView[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [entityTypeFilter, setEntityTypeFilter] = useState<Set<string>>(new Set());
  const [reviewStatusFilter, setReviewStatusFilter] = useState<Set<ReviewStatus>>(
    new Set(),
  );

  const loadGraph = useCallback(async () => {
    if (!caseId) return;
    setLoading(true);
    setError(null);
    try {
      const [entityRows, relationRows] = await Promise.all([
        api.listEntities(caseId),
        api.listRelations(caseId),
      ]);
      setEntities(entityRows);
      setRelations(relationRows);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load graph");
    } finally {
      setLoading(false);
    }
  }, [caseId]);

  useEffect(() => {
    if (!caseId) return;
    api
      .getCase(caseId)
      .then(setCaseView)
      .catch(() => setCaseView(null));
  }, [caseId]);

  useEffect(() => {
    loadGraph();
  }, [loadGraph]);

  const fullGraph = useMemo(
    () => buildGraphModel(entities, relations),
    [entities, relations],
  );

  const graphData = useMemo(
    () =>
      filterGraphModel(fullGraph, {
        entityTypes: entityTypeFilter,
        reviewStatuses: reviewStatusFilter,
      }),
    [fullGraph, entityTypeFilter, reviewStatusFilter],
  );

  if (!caseId) return <Navigate to="/" replace />;

  const isEmpty = !loading && entities.length === 0 && relations.length === 0;

  return (
    <>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          { label: caseView?.name ?? "…", to: `/cases/${caseId}/status` },
          { label: "Grafo" },
        ]}
        loading={!caseView}
      />

      <GraphFilters
        entityTypeFilter={entityTypeFilter}
        reviewStatusFilter={reviewStatusFilter}
        nodeCount={graphData.nodes.length}
        linkCount={graphData.links.length}
        loading={loading}
        onToggleEntityType={(entityType) =>
          setEntityTypeFilter((current) => toggleSet(current, entityType))
        }
        onToggleReviewStatus={(status) =>
          setReviewStatusFilter((current) => toggleSet(current, status))
        }
        onClearFilters={() => {
          setEntityTypeFilter(new Set());
          setReviewStatusFilter(new Set());
        }}
        onRefresh={loadGraph}
      />

      {loading && entities.length === 0 && relations.length === 0 && (
        <p className="text-slate-400">Carregando grafo…</p>
      )}

      {error && <p className="mb-4 text-red-400">{error}</p>}

      {isEmpty && (
        <p className="mb-4 rounded-lg border border-slate-800 bg-slate-900/60 p-4 text-sm text-slate-400">
          Nenhuma entidade ou relação encontrada para este case. Execute os jobs{" "}
          <code className="text-cyan-300">extract_entities</code> e{" "}
          <code className="text-cyan-300">extract_relations</code> no pipeline.
        </p>
      )}

      {!isEmpty && fullGraph.nodes.length > LARGE_GRAPH_THRESHOLD && (
        <p className="mb-4 rounded-lg border border-amber-900/50 bg-amber-950/30 p-3 text-sm text-amber-200">
          Grafo grande ({fullGraph.nodes.length} entidades). Use os filtros para
          reduzir a visualização se a performance ficar lenta.
        </p>
      )}

      {!isEmpty && (
        <div className="flex flex-col gap-4 lg:flex-row">
          <GraphCanvas
            data={graphData}
            selectedNodeId={selectedNodeId}
            onNodeSelect={setSelectedNodeId}
          />
          <EntityDetailPanel
            caseId={caseId}
            entityId={selectedNodeId}
            onClose={() => setSelectedNodeId(null)}
          />
        </div>
      )}
    </>
  );
}
