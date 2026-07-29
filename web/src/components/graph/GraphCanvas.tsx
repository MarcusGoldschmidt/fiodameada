import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import ForceGraph2D from "react-force-graph-2d";
import type { GraphData } from "../../api/types";
import {
  ENTITY_COLORS,
  REVIEW_STATUS_COLORS,
  truncateLabel,
} from "./graphModel";

export interface GraphCanvasHandle {
  zoomIn: () => void;
  zoomOut: () => void;
  zoomToFit: () => void;
  centerOnNode: (nodeId: string) => void;
}

interface GraphCanvasProps {
  data: GraphData;
  selectedNodeId: string | null;
  selectedLinkId: string | null;
  onNodeSelect: (nodeId: string | null) => void;
  onLinkSelect: (linkId: string | null) => void;
}

type ForceNode = GraphData["nodes"][number] & {
  x?: number;
  y?: number;
};

type ForceLink = GraphData["links"][number] & {
  source: string | ForceNode;
  target: string | ForceNode;
};

export const GraphCanvas = forwardRef<GraphCanvasHandle, GraphCanvasProps>(
  function GraphCanvas(
    {
      data,
      selectedNodeId,
      selectedLinkId,
      onNodeSelect,
      onLinkSelect,
    },
    ref,
  ) {
    const containerRef = useRef<HTMLDivElement>(null);
    const graphRef = useRef<{
      zoom: (level?: number, durationMs?: number) => number;
      zoomToFit: (durationMs?: number, padding?: number) => void;
      centerAt: (x?: number, y?: number, durationMs?: number) => void;
      graphData: () => { nodes: ForceNode[]; links: ForceLink[] };
    } | null>(null);
    const [dimensions, setDimensions] = useState({ width: 800, height: 500 });

    useImperativeHandle(ref, () => ({
      zoomIn: () => {
        const graph = graphRef.current;
        if (!graph) return;
        graph.zoom(graph.zoom() * 1.4, 300);
      },
      zoomOut: () => {
        const graph = graphRef.current;
        if (!graph) return;
        graph.zoom(graph.zoom() / 1.4, 300);
      },
      zoomToFit: () => {
        graphRef.current?.zoomToFit(400, 40);
      },
      centerOnNode: (nodeId: string) => {
        const graph = graphRef.current;
        if (!graph) return;
        const node = (graph.graphData().nodes as ForceNode[]).find(
          (item) => item.id === nodeId,
        );
        if (node?.x != null && node?.y != null) {
          graph.centerAt(node.x, node.y, 400);
          graph.zoom(2.5, 400);
        }
      },
    }));

    useEffect(() => {
      const element = containerRef.current;
      if (!element) return;

      const observer = new ResizeObserver((entries) => {
        const entry = entries[0];
        if (!entry) return;
        setDimensions({
          width: Math.max(entry.contentRect.width, 320),
          height: Math.max(entry.contentRect.height, 400),
        });
      });

      observer.observe(element);
      return () => observer.disconnect();
    }, []);

    useEffect(() => {
      if (!selectedNodeId) return;
      const timer = window.setTimeout(() => {
        const graph = graphRef.current;
        if (!graph) return;
        const node = (graph.graphData().nodes as ForceNode[]).find(
          (item) => item.id === selectedNodeId,
        );
        if (node?.x != null && node?.y != null) {
          graph.centerAt(node.x, node.y, 400);
        }
      }, 500);
      return () => window.clearTimeout(timer);
    }, [selectedNodeId, data.nodes.length]);

    return (
      <div
        ref={containerRef}
        className="relative min-h-[60vh] flex-1 overflow-hidden rounded-lg border border-slate-800 bg-slate-900/50"
      >
        {data.nodes.length === 0 ? (
          <div className="flex h-full min-h-[60vh] items-center justify-center text-sm text-slate-500">
            Nenhum nó para exibir com os filtros atuais.
          </div>
        ) : (
          <ForceGraph2D
            // ForceGraphMethods typing is incomplete for our node/link shapes.
            ref={graphRef as never}
            width={dimensions.width}
            height={dimensions.height}
            graphData={data as { nodes: ForceNode[]; links: ForceLink[] }}
            nodeId="id"
            nodeLabel={(node) => (node as ForceNode).display_name}
            nodeColor={(node) => {
              const n = node as ForceNode;
              if (n.id === selectedNodeId) return "#f472b6";
              if (n.dimmed) return "rgba(100, 116, 139, 0.35)";
              return ENTITY_COLORS[n.entity_type] ?? "#64748b";
            }}
            nodeRelSize={6}
            linkLabel={(link) => (link as ForceLink).kind}
            linkWidth={(link) => {
              const l = link as ForceLink;
              const base = Math.max(0.5, l.confidence * 2.5);
              return l.id === selectedLinkId ? base + 2 : base;
            }}
            linkColor={(link) => {
              const l = link as ForceLink;
              if (l.id === selectedLinkId) return "#f472b6";
              if (l.dimmed) return "rgba(100, 116, 139, 0.2)";
              return REVIEW_STATUS_COLORS[l.review_status] ?? "rgba(148, 163, 184, 0.55)";
            }}
            linkDirectionalArrowLength={4}
            linkDirectionalArrowRelPos={1}
            linkCanvasObjectMode={() => "after"}
            linkCanvasObject={(link, ctx, globalScale) => {
              const l = link as ForceLink;
              const source = l.source as ForceNode;
              const target = l.target as ForceNode;
              if (
                source.x == null ||
                source.y == null ||
                target.x == null ||
                target.y == null
              ) {
                return;
              }
              const label = l.kind;
              const fontSize = Math.max(10 / globalScale, 3);
              ctx.font = `${fontSize}px sans-serif`;
              ctx.fillStyle = l.dimmed
                ? "rgba(100, 116, 139, 0.35)"
                : "rgba(203, 213, 225, 0.75)";
              ctx.textAlign = "center";
              ctx.textBaseline = "middle";
              ctx.fillText(label, (source.x + target.x) / 2, (source.y + target.y) / 2);
            }}
            nodeCanvasObjectMode={() => "replace"}
            nodeCanvasObject={(node, ctx, globalScale) => {
              const n = node as ForceNode;
              if (n.x == null || n.y == null) return;

              const radius = n.id === selectedNodeId ? 8 : 6;
              let color =
                n.id === selectedNodeId
                  ? "#f472b6"
                  : (ENTITY_COLORS[n.entity_type] ?? "#64748b");
              if (n.dimmed) {
                color = "rgba(100, 116, 139, 0.35)";
              }

              ctx.beginPath();
              ctx.arc(n.x, n.y, radius, 0, 2 * Math.PI);
              ctx.fillStyle = color;
              ctx.fill();

              if (n.id === selectedNodeId) {
                ctx.strokeStyle = "#fdf2f8";
                ctx.lineWidth = 1.5 / globalScale;
                ctx.stroke();
              }

              const fontSize = Math.max(12 / globalScale, 4);
              ctx.font = `${fontSize}px sans-serif`;
              ctx.fillStyle = n.dimmed ? "rgba(148, 163, 184, 0.45)" : "#e2e8f0";
              ctx.textAlign = "center";
              ctx.textBaseline = "top";
              ctx.fillText(truncateLabel(n.display_name), n.x, n.y + radius + 2);
            }}
            nodePointerAreaPaint={(node, color, ctx) => {
              const n = node as ForceNode;
              if (n.x == null || n.y == null) return;
              ctx.beginPath();
              ctx.arc(n.x, n.y, 10, 0, 2 * Math.PI);
              ctx.fillStyle = color;
              ctx.fill();
            }}
            onNodeClick={(node) => {
              onLinkSelect(null);
              onNodeSelect((node as ForceNode).id);
            }}
            onLinkClick={(link) => {
              onNodeSelect(null);
              onLinkSelect((link as ForceLink).id);
            }}
            onBackgroundClick={() => {
              onNodeSelect(null);
              onLinkSelect(null);
            }}
            cooldownTicks={80}
            d3AlphaDecay={0.02}
            d3VelocityDecay={0.3}
          />
        )}
      </div>
    );
  },
);
