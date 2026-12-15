// SPDX-License-Identifier: AGPL-3.0-or-later

import { useMemo, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  AlertTriangle,
  ChevronDown,
  ChevronUp,
  FileUp,
  Image as ImageIcon,
  Layers,
  RotateCcw,
  Sparkles,
  Table2,
} from "lucide-react";
import { QueueItem, ViewMode } from "../types";

interface WorkspaceProps {
  item: QueueItem | null;
  viewMode: ViewMode;
  onAddFiles: () => void;
  onEditMarkdown: (id: string, markdown: string) => void;
  onResetEdits: (id: string) => void;
}

export function Workspace({
  item,
  viewMode,
  onAddFiles,
  onEditMarkdown,
  onResetEdits,
}: WorkspaceProps) {
  const [assetsOpen, setAssetsOpen] = useState(false);

  const imageLookup = useMemo(() => {
    const map = new Map<string, string>();
    if (item?.result?.images) {
      for (const img of item.result.images) {
        map.set(img.filename, `data:${img.mimeType};base64,${img.dataBase64}`);
      }
    }
    return map;
  }, [item?.result?.images]);

  if (!item) {
    return (
      <main className="flex-1 flex items-center justify-center p-8 overflow-y-auto">
        <div
          className="max-w-lg w-full border p-10 text-center rounded-[4px]"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-hairline)",
          }}
        >
          <div
            className="w-11 h-11 mx-auto mb-5 flex items-center justify-center border rounded-[4px]"
            style={{
              backgroundColor: "var(--bg-muted)",
              borderColor: "var(--border-hairline)",
            }}
          >
            <FileUp className="w-5 h-5" style={{ color: "var(--accent)" }} aria-hidden="true" />
          </div>

          <h1 className="font-editorial text-2xl font-semibold tracking-tight mb-2">
            Convert PDFs into clean Markdown
          </h1>
          <p className="text-sm leading-relaxed mb-6" style={{ color: "var(--ink-muted)" }}>
            Drop PDF documents anywhere in this window, or choose files from disk. All
            parsing runs locally in pure Rust with zero external dependencies.
          </p>

          <button
            type="button"
            onClick={onAddFiles}
            className="inline-flex items-center gap-2 px-5 py-2.5 text-xs font-medium rounded-[4px] transition-opacity hover:opacity-90 mb-7"
            style={{
              backgroundColor: "var(--accent)",
              color: "var(--on-accent)",
            }}
          >
            <FileUp className="w-4 h-4" aria-hidden="true" />
            <span>Select PDF Documents</span>
            <span className="font-mono-code text-[10px] opacity-80 ml-1">Ctrl+O</span>
          </button>

          <div
            className="grid grid-cols-3 gap-3 pt-6 border-t text-left"
            style={{ borderColor: "var(--border-hairline)" }}
          >
            <div className="space-y-1">
              <div className="flex items-center gap-1.5 text-xs font-medium">
                <Sparkles className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
                <span>Pure Rust</span>
              </div>
              <p className="text-[11px]" style={{ color: "var(--ink-muted)" }}>
                Fast, offline, single-binary PDF stream parser.
              </p>
            </div>
            <div className="space-y-1">
              <div className="flex items-center gap-1.5 text-xs font-medium">
                <Table2 className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
                <span>Structure</span>
              </div>
              <p className="text-[11px]" style={{ color: "var(--ink-muted)" }}>
                Headings, lists, code fences, and GFM tables.
              </p>
            </div>
            <div className="space-y-1">
              <div className="flex items-center gap-1.5 text-xs font-medium">
                <Layers className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
                <span>Assets</span>
              </div>
              <p className="text-[11px]" style={{ color: "var(--ink-muted)" }}>
                Extracts embedded JPEG &amp; PNG images cleanly.
              </p>
            </div>
          </div>
        </div>
      </main>
    );
  }

  if (item.status === "converting") {
    return (
      <main className="flex-1 flex items-center justify-center p-8">
        <div className="text-center space-y-2">
          <div className="font-editorial text-lg font-medium">{item.fileName}</div>
          <div className="font-mono-code text-xs" style={{ color: "var(--ink-muted)" }}>
            Parsing PDF content streams and extracting structure…
          </div>
        </div>
      </main>
    );
  }

  if (item.status === "error") {
    return (
      <main className="flex-1 flex items-center justify-center p-8">
        <div
          className="max-w-md w-full border p-6 rounded-[4px] space-y-2"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--danger)",
          }}
        >
          <div className="flex items-center gap-2 text-sm font-semibold" style={{ color: "var(--danger)" }}>
            <AlertTriangle className="w-4 h-4" aria-hidden="true" />
            <span>Conversion Failed</span>
          </div>
          <div className="font-mono-code text-xs" style={{ color: "var(--ink-muted)" }}>
            {item.fileName}
          </div>
          <p className="text-xs leading-relaxed pt-1">{item.error}</p>
        </div>
      </main>
    );
  }

  const result = item.result!;
  const isEdited = item.editedMarkdown !== result.markdown;

  return (
    <main className="flex-1 flex flex-col min-w-0 h-full overflow-hidden">
      {/* Document Info Bar */}
      <div
        className="px-4 py-2 border-b flex items-center justify-between gap-4 shrink-0"
        style={{
          backgroundColor: "var(--bg-canvas)",
          borderColor: "var(--border-hairline)",
        }}
      >
        <div className="min-w-0 flex items-center gap-3">
          <h2 className="font-editorial text-base font-medium truncate">
            {result.metadata.title || item.fileName}
          </h2>
          <span
            className="font-mono-code text-[11px] shrink-0"
            style={{ color: "var(--ink-muted)" }}
          >
            {result.stats.pagesConverted}/{result.stats.pagesTotal}p ·{" "}
            {result.stats.wordCount.toLocaleString()} words ·{" "}
            {result.stats.headingCount} headings ·{" "}
            {result.stats.imageCount} images · {result.stats.durationMs}ms
          </span>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {result.warnings.length > 0 && (
            <span
              title={result.warnings.join("\n")}
              className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] font-mono-code border rounded-[3px]"
              style={{
                borderColor: "var(--border-hairline)",
                color: "var(--accent)",
                backgroundColor: "var(--bg-surface)",
              }}
            >
              <AlertTriangle className="w-3 h-3" aria-hidden="true" />
              <span>{result.warnings.length} warning{result.warnings.length > 1 ? "s" : ""}</span>
            </span>
          )}

          {isEdited && (
            <button
              type="button"
              onClick={() => onResetEdits(item.id)}
              className="inline-flex items-center gap-1 px-2 py-0.5 text-[11px] border rounded-[3px] hover:opacity-80"
              style={{
                borderColor: "var(--border-hairline)",
                backgroundColor: "var(--bg-surface)",
                color: "var(--ink-muted)",
              }}
            >
              <RotateCcw className="w-3 h-3" aria-hidden="true" />
              <span>Reset edits</span>
            </button>
          )}
        </div>
      </div>

      {/* Editor / Preview Panes */}
      <div className="flex-1 flex min-h-0 overflow-hidden">
        {(viewMode === "editor" || viewMode === "split") && (
          <section
            aria-label="Raw Markdown editor"
            className={`flex-1 flex flex-col min-w-0 h-full ${
              viewMode === "split" ? "border-r" : ""
            }`}
            style={{ borderColor: "var(--border-hairline)" }}
          >
            <textarea
              value={item.editedMarkdown}
              onChange={(e) => onEditMarkdown(item.id, e.target.value)}
              spellCheck={false}
              aria-label="Markdown output"
              className="flex-1 w-full h-full p-5 resize-none border-0 outline-none font-mono-code text-[13px] leading-relaxed"
              style={{
                backgroundColor: "var(--bg-surface)",
                color: "var(--ink-primary)",
              }}
            />
          </section>
        )}

        {(viewMode === "preview" || viewMode === "split") && (
          <section
            aria-label="Rendered Markdown preview"
            className="flex-1 min-w-0 h-full overflow-y-auto px-8 py-6"
            style={{ backgroundColor: "var(--bg-canvas)" }}
          >
            <div className="markdown-preview mx-auto">
              <ReactMarkdown
                remarkPlugins={[remarkGfm]}
                components={{
                  img: ({ src, alt, ...props }) => {
                    const filePart = (src ?? "").split("/").pop() ?? "";
                    const resolvedSrc = imageLookup.get(filePart);
                    if (!resolvedSrc) {
                      return (
                        <span
                          className="font-mono-code text-xs px-1.5 py-0.5 border rounded-[3px]"
                          style={{
                            color: "var(--ink-muted)",
                            borderColor: "var(--border-hairline)",
                          }}
                        >
                          [Blocked external image: {alt || filePart || "image"}]
                        </span>
                      );
                    }
                    return <img src={resolvedSrc} alt={alt ?? "Extracted PDF image"} {...props} />;
                  },
                  a: ({ href, children }) => {
                    const isAllowed = typeof href === "string" && /^(https?:|mailto:)/i.test(href);
                    if (!isAllowed) {
                      return <span>{children}</span>;
                    }
                    return (
                      <a
                        href={href}
                        title={href}
                        onClick={(e) => {
                          e.preventDefault();
                          if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
                            void openUrl(href);
                          } else {
                            window.open(href, "_blank", "noopener,noreferrer");
                          }
                        }}
                      >
                        {children}
                      </a>
                    );
                  },
                }}
              >
                {item.editedMarkdown}
              </ReactMarkdown>
            </div>
          </section>
        )}
      </div>

      {/* Collapsible Extracted Images Strip */}
      {result.images.length > 0 && (
        <div
          className="border-t shrink-0"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-hairline)",
          }}
        >
          <button
            type="button"
            onClick={() => setAssetsOpen((v) => !v)}
            className="w-full px-4 py-1.5 flex items-center justify-between text-xs font-medium"
          >
            <span className="flex items-center gap-1.5 font-mono-code text-[11px]">
              <ImageIcon className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
              <span>Extracted Assets ({result.images.length})</span>
            </span>
            {assetsOpen ? (
              <ChevronDown className="w-3.5 h-3.5" style={{ color: "var(--ink-muted)" }} aria-hidden="true" />
            ) : (
              <ChevronUp className="w-3.5 h-3.5" style={{ color: "var(--ink-muted)" }} aria-hidden="true" />
            )}
          </button>

          {assetsOpen && (
            <div className="px-4 pb-3 pt-1 flex items-center gap-3 overflow-x-auto">
              {result.images.map((img) => (
                <div
                  key={img.id}
                  className="shrink-0 border rounded-[4px] p-1.5 w-32"
                  style={{
                    borderColor: "var(--border-hairline)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                >
                  <img
                    src={`data:${img.mimeType};base64,${img.dataBase64}`}
                    alt={img.filename}
                    className="w-full h-16 object-contain rounded-[2px] mb-1"
                  />
                  <div className="font-mono-code text-[10px] truncate" title={img.filename}>
                    {img.filename}
                  </div>
                  <div className="font-mono-code text-[10px]" style={{ color: "var(--ink-muted)" }}>
                    p.{img.page}
                    {img.width && img.height ? ` · ${img.width}×${img.height}` : ""}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </main>
  );
}
