import type { TopicProgress } from "../../api/types";
import { topicLabel } from "./format";

export function SegmentedTopicBar({ topic }: { topic: TopicProgress }) {
  const total = Math.max(
    topic.queued + topic.running + topic.completed + topic.dead,
    1,
  );
  const pct = (n: number) => `${(n / total) * 100}%`;
  const donePct = Math.round(((topic.completed + topic.dead) / total) * 100);

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-4 text-sm">
        <span className="font-medium text-slate-200">{topicLabel(topic.topic)}</span>
        <span className="text-slate-500 tabular-nums">{donePct}% done</span>
      </div>
      <div className="flex h-3 overflow-hidden rounded-full bg-slate-800">
        {topic.queued > 0 && (
          <div
            className="bg-yellow-500 transition-all"
            style={{ width: pct(topic.queued) }}
            title={`queued: ${topic.queued}`}
          />
        )}
        {topic.running > 0 && (
          <div
            className="bg-cyan-500 transition-all"
            style={{ width: pct(topic.running) }}
            title={`running: ${topic.running}`}
          />
        )}
        {topic.completed > 0 && (
          <div
            className="bg-emerald-500 transition-all"
            style={{ width: pct(topic.completed) }}
            title={`completed: ${topic.completed}`}
          />
        )}
        {topic.dead > 0 && (
          <div
            className="bg-red-500 transition-all"
            style={{ width: pct(topic.dead) }}
            title={`dead: ${topic.dead}`}
          />
        )}
      </div>
      <div className="flex flex-wrap gap-3 text-xs text-slate-500">
        {topic.queued > 0 && <span>queued {topic.queued}</span>}
        {topic.running > 0 && <span>running {topic.running}</span>}
        {topic.completed > 0 && <span>completed {topic.completed}</span>}
        {topic.dead > 0 && <span>dead {topic.dead}</span>}
      </div>
    </div>
  );
}
