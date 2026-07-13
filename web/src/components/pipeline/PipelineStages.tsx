import type { TopicProgress } from "../../api/types";
import { PIPELINE_TOPIC_ORDER } from "./format";
import { SegmentedTopicBar } from "./SegmentedTopicBar";

export function PipelineStages({ topics }: { topics: TopicProgress[] }) {
  const ordered = [...topics].sort((a, b) => {
    const ai = PIPELINE_TOPIC_ORDER.indexOf(
      a.topic as (typeof PIPELINE_TOPIC_ORDER)[number],
    );
    const bi = PIPELINE_TOPIC_ORDER.indexOf(
      b.topic as (typeof PIPELINE_TOPIC_ORDER)[number],
    );
    const aOrder = ai === -1 ? 999 : ai;
    const bOrder = bi === -1 ? 999 : bi;
    return aOrder - bOrder;
  });

  return (
    <div className="space-y-5">
      {ordered.map((topic) => (
        <SegmentedTopicBar key={topic.topic} topic={topic} />
      ))}
    </div>
  );
}
