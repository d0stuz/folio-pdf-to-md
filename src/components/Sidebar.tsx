// SPDX-License-Identifier: AGPL-3.0-or-later

import { useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ChevronDown,
  ChevronRight,
  Coffee,
  ExternalLink,
  FileText,
  FolderDown,
  Loader2,
  Plus,
  RefreshCw,
  SlidersHorizontal,
  Trash2,
  X,
} from "lucide-react";
import { ConversionOptions, QueueItem } from "../types";

const SUPPORT_URL = "https://buymeacoffee.com/d0stuz";

interface SidebarProps {
  queue: QueueItem[];
  activeId: string | null;
  options: ConversionOptions;
  onSelect: (id: string) => void;
  onRemove: (id: string) => void;
  onClearAll: () => void;
  onAddFiles: () => void;
  onOptionsChange: (next: ConversionOptions) => void;
  onReconvertActive: () => void;
  onBatchExport: () => void;
}

export function Sidebar({
  queue,
  activeId,
  options,
  onSelect,
  onRemove,
  onClearAll,
  onAddFiles,
  onOptionsChange,
  onReconvertActive,
  onBatchExport,
}: SidebarProps) {
  const [optionsOpen, setOptionsOpen] = useState(true);
  const readyCount = queue.filter((q) => q.status === "ready").length;
  const activeItem = queue.find((q) => q.id === activeId);

  const toggleOption = (key: keyof Omit<ConversionOptions, "pageRange">) => {
    onOptionsChange({ ...options, [key]: !options[key] });
  };

  const handleOpenSupport = () => {
    openUrl(SUPPORT_URL).catch(() => {
      window.open(SUPPORT_URL, "_blank", "noopener,noreferrer");
    });
  };

  const optionToggles: { key: keyof Omit<ConversionOptions, "pageRange">; label: string }[] = [
    { key: "detectHeadings", label: "Detect headings (# / ##)" },
    { key: "detectTables", label: "Detect GFM tables" },
    { key: "extractImages", label: "Extract embedded images" },
    { key: "includeFrontmatter", label: "YAML frontmatter" },
    { key: "pageBreaks", label: "Page break rules (---)" },
    { key: "dehyphenate", label: "Join hyphenated lines" },
  ];

  return (
    <aside
      className="w-[300px] shrink-0 flex flex-col border-r h-full overflow-hidden"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-hairline)",
      }}
    >
      {/* Top Action: Add PDFs */}
      <div
        className="p-3 border-b"
        style={{ borderColor: "var(--border-hairline)" }}
      >
        <button
          type="button"
          onClick={onAddFiles}
          className="w-full flex items-center justify-center gap-2 px-3 py-2 text-xs font-medium border border-dashed rounded-[4px] transition-colors duration-150 hover:opacity-85"
          style={{
            borderColor: "var(--border-hairline)",
            backgroundColor: "var(--bg-canvas)",
            color: "var(--ink-primary)",
          }}
        >
          <Plus className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
          <span>Add PDFs or Drop Anywhere</span>
        </button>
      </div>

      {/* Queue Header */}
      <div
        className="px-3 py-2 flex items-center justify-between border-b"
        style={{ borderColor: "var(--border-hairline)" }}
      >
        <span
          className="font-mono-code text-[11px] uppercase tracking-wider font-medium"
          style={{ color: "var(--ink-muted)" }}
        >
          Queue ({queue.length})
        </span>
        {queue.length > 0 && (
          <button
            type="button"
            onClick={onClearAll}
            className="flex items-center gap-1 text-[11px] transition-opacity hover:opacity-75"
            style={{ color: "var(--ink-muted)" }}
          >
            <Trash2 className="w-3 h-3" aria-hidden="true" />
            <span>Clear</span>
          </button>
        )}
      </div>

      {/* Queue List */}
      <div className="flex-1 overflow-y-auto">
        {queue.length === 0 ? (
          <div className="p-4 text-xs leading-relaxed" style={{ color: "var(--ink-muted)" }}>
            No PDFs queued yet. Add files or drag and drop PDFs into the window.
          </div>
        ) : (
          <ul className="divide-y" style={{ borderColor: "var(--border-hairline)" }}>
            {queue.map((item) => {
              const isActive = item.id === activeId;
              return (
                <li
                  key={item.id}
                  className="group relative transition-colors duration-150"
                  style={{
                    backgroundColor: isActive ? "var(--bg-muted)" : "transparent",
                    borderColor: "var(--border-hairline)",
                  }}
                >
                  <button
                    type="button"
                    onClick={() => onSelect(item.id)}
                    className="w-full text-left px-3 py-2.5 pr-8 flex items-start gap-2.5"
                  >
                    <div className="mt-0.5 shrink-0">
                      {item.status === "converting" ? (
                        <Loader2
                          className="w-3.5 h-3.5 animate-spin"
                          style={{ color: "var(--accent)" }}
                          aria-hidden="true"
                        />
                      ) : (
                        <FileText
                          className="w-3.5 h-3.5"
                          style={{
                            color:
                              item.status === "error"
                                ? "var(--danger)"
                                : isActive
                                  ? "var(--accent)"
                                  : "var(--ink-muted)",
                          }}
                          aria-hidden="true"
                        />
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-medium truncate" title={item.fileName}>
                        {item.fileName}
                      </div>
                      <div
                        className="font-mono-code text-[11px] mt-0.5 flex items-center gap-2"
                        style={{
                          color:
                            item.status === "error" ? "var(--danger)" : "var(--ink-muted)",
                        }}
                      >
                        {item.status === "converting" && <span>Converting…</span>}
                        {item.status === "error" && (
                          <span className="truncate">{item.error || "Failed"}</span>
                        )}
                        {item.status === "ready" && item.result && (
                          <span>
                            {item.result.stats.pagesConverted}p ·{" "}
                            {item.result.stats.wordCount.toLocaleString()}w
                          </span>
                        )}
                      </div>
                    </div>
                  </button>

                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemove(item.id);
                    }}
                    aria-label={`Remove ${item.fileName}`}
                    className="absolute right-2 top-2.5 p-1 rounded opacity-0 group-hover:opacity-100 focus:opacity-100 transition-opacity"
                    style={{ color: "var(--ink-muted)" }}
                  >
                    <X className="w-3.5 h-3.5" aria-hidden="true" />
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      {/* Collapsible Conversion Options */}
      <div
        className="border-t shrink-0"
        style={{ borderColor: "var(--border-hairline)" }}
      >
        <button
          type="button"
          onClick={() => setOptionsOpen((v) => !v)}
          className="w-full px-3 py-2 flex items-center justify-between text-xs font-medium"
          style={{ color: "var(--ink-primary)" }}
        >
          <span className="flex items-center gap-1.5">
            <SlidersHorizontal className="w-3.5 h-3.5" style={{ color: "var(--ink-muted)" }} aria-hidden="true" />
            <span>Conversion Options</span>
          </span>
          {optionsOpen ? (
            <ChevronDown className="w-3.5 h-3.5" style={{ color: "var(--ink-muted)" }} aria-hidden="true" />
          ) : (
            <ChevronRight className="w-3.5 h-3.5" style={{ color: "var(--ink-muted)" }} aria-hidden="true" />
          )}
        </button>

        {optionsOpen && (
          <div className="px-3 pb-3 space-y-2.5">
            <div>
              <label
                htmlFor="page-range-input"
                className="block font-mono-code text-[11px] mb-1"
                style={{ color: "var(--ink-muted)" }}
              >
                Page range (optional, e.g. 1-3, 5)
              </label>
              <input
                id="page-range-input"
                type="text"
                value={options.pageRange ?? ""}
                onChange={(e) =>
                  onOptionsChange({
                    ...options,
                    pageRange: e.target.value ? e.target.value : null,
                  })
                }
                placeholder="All pages"
                className="w-full px-2 py-1 text-xs font-mono-code border rounded-[3px]"
                style={{
                  backgroundColor: "var(--bg-canvas)",
                  borderColor: "var(--border-hairline)",
                  color: "var(--ink-primary)",
                }}
              />
            </div>

            <div className="space-y-1.5">
              {optionToggles.map(({ key, label }) => (
                <label
                  key={key}
                  className="flex items-center justify-between gap-2 text-xs cursor-pointer select-none"
                >
                  <span style={{ color: "var(--ink-primary)" }}>{label}</span>
                  <input
                    type="checkbox"
                    checked={options[key]}
                    onChange={() => toggleOption(key)}
                    className="accent-amber-600 w-3.5 h-3.5 cursor-pointer"
                  />
                </label>
              ))}
            </div>

            {activeItem && (
              <button
                type="button"
                onClick={onReconvertActive}
                disabled={activeItem.status === "converting"}
                className="w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 text-xs font-medium border rounded-[4px] transition-colors duration-150 hover:opacity-80 disabled:opacity-40"
                style={{
                  borderColor: "var(--border-hairline)",
                  backgroundColor: "var(--bg-canvas)",
                  color: "var(--ink-primary)",
                }}
              >
                <RefreshCw className="w-3 h-3" aria-hidden="true" />
                <span>Re-convert Selected</span>
              </button>
            )}
          </div>
        )}
      </div>

      {/* Batch Export Footer */}
      {readyCount >= 2 && (
        <div
          className="p-3 border-t shrink-0"
          style={{ borderColor: "var(--border-hairline)" }}
        >
          <button
            type="button"
            onClick={onBatchExport}
            className="w-full flex items-center justify-center gap-2 px-3 py-2 text-xs font-medium rounded-[4px] transition-opacity hover:opacity-90"
            style={{
              backgroundColor: "var(--ink-primary)",
              color: "var(--bg-surface)",
            }}
          >
            <FolderDown className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Batch Export All ({readyCount})</span>
          </button>
        </div>
      )}

      {/* Support Footer */}
      <div
        className="px-3 py-2 border-t shrink-0"
        style={{ borderColor: "var(--border-hairline)" }}
      >
        <button
          type="button"
          onClick={handleOpenSupport}
          title="Support Folio on Buy Me a Coffee"
          aria-label="Support Folio on Buy Me a Coffee"
          className="w-full flex items-center justify-between gap-2 px-2 py-1.5 text-xs rounded-[4px] transition-opacity duration-150 hover:opacity-80 cursor-pointer"
          style={{ color: "var(--ink-muted)" }}
        >
          <span className="flex items-center gap-2">
            <Coffee className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--accent)" }} aria-hidden="true" />
            <span>Buy me a coffee</span>
          </span>
          <ExternalLink className="w-3 h-3 shrink-0 opacity-60" aria-hidden="true" />
        </button>
      </div>
    </aside>
  );
}
