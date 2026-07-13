export function JsonBlock({ value }: { value: unknown }) {
  return (
    <pre className="overflow-auto rounded-lg border border-slate-800 bg-slate-900/80 p-3 text-xs text-slate-300">
      {JSON.stringify(value, null, 2)}
    </pre>
  );
}
