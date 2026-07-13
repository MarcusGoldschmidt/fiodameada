import { useEffect, useState } from "react";
import { api, evidenceContentUrl, resolveApiUrl } from "../api/client";

interface EvidenceContentActionsProps {
  evidenceId: string;
  mimeType?: string | null;
  storageKey?: string | null;
  localPath?: string | null;
  filename?: string;
}

function hasContent(storageKey?: string | null, localPath?: string | null): boolean {
  return Boolean(storageKey || localPath);
}

function isPreviewable(mimeType?: string | null): boolean {
  if (!mimeType) return false;
  return (
    mimeType.startsWith("image/") ||
    mimeType.startsWith("text/") ||
    mimeType === "application/json" ||
    mimeType === "application/pdf"
  );
}

export function EvidenceContentActions({
  evidenceId,
  mimeType,
  storageKey,
  localPath,
  filename,
}: EvidenceContentActionsProps) {
  const [showPreview, setShowPreview] = useState(false);
  const [textContent, setTextContent] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string>("");
  const [downloadUrl, setDownloadUrl] = useState<string>("");
  const available = hasContent(storageKey, localPath);
  const previewable = available && isPreviewable(mimeType);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      resolveApiUrl(evidenceContentUrl(evidenceId)),
      resolveApiUrl(evidenceContentUrl(evidenceId, true)),
    ]).then(([preview, download]) => {
      if (!cancelled) {
        setPreviewUrl(preview);
        setDownloadUrl(download);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [evidenceId]);

  useEffect(() => {
    if (!showPreview || !mimeType) return;

    const isText =
      mimeType.startsWith("text/") ||
      mimeType === "application/json";

    if (!isText) {
      setTextContent(null);
      setPreviewError(null);
      return;
    }

    let cancelled = false;
    api
      .fetchEvidenceContent(evidenceId)
      .then((text) => {
        if (!cancelled) {
          setTextContent(text);
          setPreviewError(null);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setTextContent(null);
          setPreviewError(err instanceof Error ? err.message : "failed to load preview");
        }
      });

    return () => {
      cancelled = true;
    };
  }, [showPreview, evidenceId, mimeType]);

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          disabled={!previewable}
          onClick={() => setShowPreview((value) => !value)}
          title={
            !available
              ? "Sem conteúdo disponível"
              : !previewable
                ? "Preview indisponível para este tipo"
                : undefined
          }
          className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-200 hover:border-cyan-500/40 disabled:cursor-not-allowed disabled:opacity-40"
        >
          {showPreview ? "Ocultar preview" : "Preview"}
        </button>
        <a
          href={downloadUrl}
          download={filename}
          className={`rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-200 hover:border-cyan-500/40 ${
            !available ? "pointer-events-none opacity-40" : ""
          }`}
          aria-disabled={!available}
          onClick={(event) => {
            if (!available) event.preventDefault();
          }}
        >
          Download
        </a>
      </div>

      {showPreview && previewable && (
        <div className="overflow-hidden rounded-xl border border-slate-800 bg-slate-900/50">
          {mimeType?.startsWith("image/") && (
            <img src={previewUrl} alt="Preview" className="max-h-96 max-w-full object-contain" />
          )}
          {mimeType === "application/pdf" && (
            <iframe src={previewUrl} title="PDF preview" className="h-96 w-full bg-white" />
          )}
          {(mimeType?.startsWith("text/") || mimeType === "application/json") && (
            <pre className="max-h-96 overflow-auto p-4 text-xs text-slate-300">
              {previewError ?? textContent ?? "Loading…"}
            </pre>
          )}
        </div>
      )}
    </div>
  );
}

interface ArtifactContentActionsProps {
  artifactGroup: string;
  artifactKey: string;
  value: Record<string, unknown>;
}

export function ArtifactContentActions({
  artifactGroup,
  artifactKey,
  value,
}: ArtifactContentActionsProps) {
  const filename = `${artifactGroup}-${artifactKey}.json`.replace(/[^\w.-]+/g, "_");

  function downloadJson() {
    const blob = new Blob([JSON.stringify(value, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename;
    anchor.click();
    URL.revokeObjectURL(url);
  }

  return (
    <div className="flex flex-wrap gap-2">
      <button
        type="button"
        onClick={downloadJson}
        className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-200 hover:border-cyan-500/40"
      >
        Download JSON
      </button>
    </div>
  );
}
