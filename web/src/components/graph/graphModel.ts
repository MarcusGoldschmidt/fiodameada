import type {
  EntityView,
  GraphData,
  GraphLink,
  GraphNode,
  RelationView,
  ReviewStatus,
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

export interface GraphFiltersState {
  entityTypes: Set<string>;
  reviewStatuses: Set<ReviewStatus>;
}

export function filterGraphModel(
  data: GraphData,
  filters: GraphFiltersState,
): GraphData {
  const { entityTypes, reviewStatuses } = filters;
  const typeFilterActive = entityTypes.size > 0;
  const statusFilterActive = reviewStatuses.size > 0;

  const visibleNodes = new Set(
    data.nodes
      .filter((node) => !typeFilterActive || entityTypes.has(node.entity_type))
      .map((node) => node.id),
  );

  const links = data.links.filter((link) => {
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

export function truncateLabel(label: string, max = 24): string {
  if (label.length <= max) return label;
  return `${label.slice(0, max - 1)}…`;
}
