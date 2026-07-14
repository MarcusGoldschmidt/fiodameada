import { useEffect, useRef, useState } from "react";
import ForceGraph2D from "react-force-graph-2d";
import type { GraphData } from "../../api/types";
import { ENTITY_COLORS, truncateLabel } from "./graphModel";

interface GraphCanvasProps {
  data: GraphData;
  selectedNodeId: string | null;
  onNodeSelect: (nodeId: string | null) => void;
}

type ForceNode = GraphData["nodes"][number] & {
  x?: number;
  y?: number;
};

type ForceLink = GraphData["links"][number] & {
  source: string | ForceNode;
  target: string | ForceNode;
};

export function GraphCanvas({ data, selectedNodeId, onNodeSelect }: GraphCanvasProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [dimensions, setDimensions] = useState({ width: 800, height: 500 });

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

  return (
    <div
      ref={containerRef}
      className="min-h-[70vh] flex-1 overflow-hidden rounded-lg border border-slate-800 bg-slate-900/50"
    >
      {data.nodes.length === 0 ? (
        <div className="flex h-full min-h-[70vh] items-center justify-center text-sm text-slate-500">
          Nenhum nó para exibir com os filtros atuais.
        </div>
      ) : (
        <ForceGraph2D
          width={dimensions.width}
          height={dimensions.height}
          graphData={data as { nodes: ForceNode[]; links: ForceLink[] }}
          nodeId="id"
          nodeLabel={(node) => (node as ForceNode).display_name}
          nodeColor={(node) => {
            const n = node as ForceNode;
            if (n.id === selectedNodeId) return "#f472b6";
            return ENTITY_COLORS[n.entity_type] ?? "#64748b";
          }}
          nodeRelSize={6}
          linkLabel={(link) => (link as ForceLink).kind}
          linkWidth={(link) => Math.max(0.5, (link as ForceLink).confidence * 2.5)}
          linkColor={() => "rgba(148, 163, 184, 0.55)"}
          linkDirectionalArrowLength={4}
          linkDirectionalArrowRelPos={1}
          linkCanvasObjectMode={() => "after"}
          linkCanvasObject={(link, ctx, globalScale) => {
            const l = link as ForceLink;
            const source = l.source as ForceNode;
            const target = l.target as ForceNode;
            if (source.x == null || source.y == null || target.x == null || target.y == null) {
              return;
            }
            const label = l.kind;
            const fontSize = Math.max(10 / globalScale, 3);
            ctx.font = `${fontSize}px sans-serif`;
            ctx.fillStyle = "rgba(203, 213, 225, 0.75)";
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            ctx.fillText(label, (source.x + target.x) / 2, (source.y + target.y) / 2);
          }}
          nodeCanvasObjectMode={() => "replace"}
          nodeCanvasObject={(node, ctx, globalScale) => {
            const n = node as ForceNode;
            if (n.x == null || n.y == null) return;

            const radius = n.id === selectedNodeId ? 8 : 6;
            const color =
              n.id === selectedNodeId
                ? "#f472b6"
                : (ENTITY_COLORS[n.entity_type] ?? "#64748b");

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
            ctx.fillStyle = "#e2e8f0";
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
          onNodeClick={(node) => onNodeSelect((node as ForceNode).id)}
          onBackgroundClick={() => onNodeSelect(null)}
          cooldownTicks={80}
          d3AlphaDecay={0.02}
          d3VelocityDecay={0.3}
        />
      )}
    </div>
  );
}
