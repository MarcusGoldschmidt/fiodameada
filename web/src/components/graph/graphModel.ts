import type {
  CommunityView,
  EntityView,
  GraphData,
  GraphLink,
  GraphNode,
  RelationKind,
  RelationView,
  ReviewStatus,
  SubgraphView,
} from "../../api/types";

export const ENTITY_TYPES = [
  "person",
  "company",
  "organization",
  "document",
  "event",
  "role",
  "location",
  "value",
] as const;

export const RELATION_KINDS: RelationKind[] = [
  "WorksAt",
  "Owns",
  "Mentions",
  "AppearsIn",
  "PartyTo",
  "HasValue",
  "Involves",
  "LocatedAt",
  "RelatedTo",
];

export const REVIEW_STATUSES: ReviewStatus[] = [
  "Pending",
  "Approved",
  "Rejected",
  "Superseded",
];

export const ENTITY_COLORS: Record<string, string> = {
  person: "#22d3ee",
  company: "#fbbf24",
  organization: "#a78bfa",
  document: "#34d399",
  event: "#fb7185",
  role: "#fb923c",
  location: "#a3e635",
  value: "#38bdf8",
};

export const REVIEW_STATUS_COLORS: Record<ReviewStatus, string> = {
  Pending: "rgba(251, 191, 36, 0.75)",
  Approved: "rgba(52, 211, 153, 0.75)",
  Rejected: "rgba(248, 113, 113, 0.75)",
  Superseded: "rgba(148, 163, 184, 0.45)",
};

function entityTableFromId(id: string): string {
  const colon = id.indexOf(":");
  return colon >= 0 ? id.slice(0, colon) : "unknown";
}

export function buildGraphModel(
  entities: EntityView[],
  relations: RelationView[],
): GraphData {
  const nodeMap = new Map<string, GraphNode>();

  for (const entity of entities) {
    nodeMap.set(entity.id, {
      id: entity.id,
      entity_type: entity.entity_type,
      display_name: entity.display_name,
    });
  }

  for (const relation of relations) {
    for (const nodeId of [relation.from_id, relation.to_id]) {
      if (!nodeMap.has(nodeId)) {
        nodeMap.set(nodeId, {
          id: nodeId,
          entity_type: entityTableFromId(nodeId),
          display_name: nodeId,
        });
      }
    }
  }

  const links: GraphLink[] = relations.map((relation) => ({
    id: relation.id,
    source: relation.from_id,
    target: relation.to_id,
    kind: relation.kind,
    confidence: relation.confidence,
    review_status: relation.review_status,
  }));

  return {
    nodes: [...nodeMap.values()],
    links,
  };
}

export function buildGraphFromSubgraph(
  subgraph: SubgraphView,
  relationsById: Map<string, RelationView>,
): GraphData {
  const nodes: GraphNode[] = subgraph.nodes.map((node) => ({
    id: node.id,
    entity_type: node.entity_type,
    display_name: node.display_name,
  }));

  const links: GraphLink[] = subgraph.edges.map((edge) => {
    const relation = relationsById.get(edge.id);
    return {
      id: edge.id,
      source: edge.from_id,
      target: edge.to_id,
      kind: edge.kind,
      confidence: edge.confidence,
      review_status: relation?.review_status ?? "Pending",
    };
  });

  return { nodes, links };
}

export interface GraphFiltersState {
  entityTypes: Set<string>;
  relationKinds: Set<RelationKind>;
  reviewStatuses: Set<ReviewStatus>;
}

export function filterGraphModel(
  data: GraphData,
  filters: GraphFiltersState,
): GraphData {
  const { entityTypes, relationKinds, reviewStatuses } = filters;
  const typeFilterActive = entityTypes.size > 0;
  const kindFilterActive = relationKinds.size > 0;
  const statusFilterActive = reviewStatuses.size > 0;

  const visibleNodes = new Set(
    data.nodes
      .filter((node) => !typeFilterActive || entityTypes.has(node.entity_type))
      .map((node) => node.id),
  );

  const links = data.links.filter((link) => {
    if (kindFilterActive && !relationKinds.has(link.kind)) {
      return false;
    }
    if (statusFilterActive && !reviewStatuses.has(link.review_status)) {
      return false;
    }
    return visibleNodes.has(link.source) && visibleNodes.has(link.target);
  });

  const connectedNodeIds = new Set<string>();
  for (const link of links) {
    connectedNodeIds.add(link.source);
    connectedNodeIds.add(link.target);
  }

  const nodes = data.nodes.filter(
    (node) => visibleNodes.has(node.id) && connectedNodeIds.has(node.id),
  );

  return { nodes, links };
}

export function applyCommunityHighlight(
  data: GraphData,
  community: CommunityView | null,
): GraphData {
  if (!community) return data;

  const memberEntities = new Set(community.entity_ids);
  const memberRelations = new Set(community.relation_ids);

  return {
    nodes: data.nodes.map((node) => ({
      ...node,
      dimmed: !memberEntities.has(node.id),
    })),
    links: data.links.map((link) => ({
      ...link,
      dimmed: !memberRelations.has(link.id),
    })),
  };
}

export function isolateCommunity(
  data: GraphData,
  community: CommunityView,
): GraphData {
  const memberEntities = new Set(community.entity_ids);
  const memberRelations = new Set(community.relation_ids);

  const nodes = data.nodes.filter((node) => memberEntities.has(node.id));
  const links = data.links.filter((link) => memberRelations.has(link.id));

  return { nodes, links };
}

export function searchEntities(
  nodes: GraphNode[],
  query: string,
): GraphNode[] {
  const normalized = query.trim().toLowerCase();
  if (!normalized) return [];

  return nodes.filter(
    (node) =>
      node.display_name.toLowerCase().includes(normalized) ||
      node.id.toLowerCase().includes(normalized),
  );
}

export function truncateLabel(label: string, max = 24): string {
  if (label.length <= max) return label;
  return `${label.slice(0, max - 1)}…`;
}
