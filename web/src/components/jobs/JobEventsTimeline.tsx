import { useState } from "react";
import type { JobEventView } from "../../api/types";
import { JsonBlock } from "../JsonBlock";
import { StatusBadge } from "../StatusBadge";

function formatTimestamp(iso: string): string {
  return new Date(iso).toLocaleString();
}

function EventPayload({ payload }: { payload: unknown }) {
  const [open, setOpen] = useState(false);
  const isEmpty =
    payload == null ||
    (typeof payload === "object" &&
      payload !== null &&
      Object.keys(payload as object).length === 0);

  if (isEmpty) return null;

  return (
    <div className="mt-2">
      <button
        type="button"
        onClick={() => setOpen((value) => !value)}
        className="text-xs text-slate-500 hover:text-cyan-300"
      >
        {open ? "Hide payload" : "Show payload"}
      </button>
      {open && (
        <div className="mt-2">
          <JsonBlock value={payload} />
        </div>
      )}
    </div>
  );
}

export function JobEventsTimeline({ events }: { events: JobEventView[] }) {
  if (events.length === 0) {
    return <p className="text-sm text-slate-500">No events recorded.</p>;
  }

  return (
    <ol className="space-y-4">
      {events.map((event) => (
        <li
          key={event.id}
          className="relative rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3 pl-8"
        >
          <span className="absolute left-3 top-4 h-2 w-2 rounded-full bg-slate-600" />
          <div className="flex flex-wrap items-center gap-2">
            <StatusBadge value={event.event} />
            <span className="text-xs text-slate-500">
              {formatTimestamp(event.created_at)}
            </span>
          </div>
          <EventPayload payload={event.payload} />
        </li>
      ))}
    </ol>
  );
}
