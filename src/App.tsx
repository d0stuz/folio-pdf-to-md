// SPDX-License-Identifier: AGPL-3.0-or-later

import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { FileUp } from "lucide-react";
import { Header } from "./components/Header";
import { Sidebar } from "./components/Sidebar";
import { ToastContainer } from "./components/Toast";
import { Workspace } from "./components/Workspace";
import {
  BatchExportSummary,
  ConversionOptions,
  ConversionResult,
  DEFAULT_OPTIONS,
  QueueItem,
  ThemeMode,
  ToastMessage,
  ViewMode,
} from "./types";

function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function baseName(filePath: string): string {
  const parts = filePath.split(/[/\\]/);
  return parts[parts.length - 1] || filePath;
}

export function App() {
  const [queue, setQueue] = useState<QueueItem[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>("split");
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem("folio-theme");
    return saved === "dark" ? "dark" : "light";
  });
  const [options, setOptions] = useState<ConversionOptions>(DEFAULT_OPTIONS);
  const [isDragging, setIsDragging] = useState(false);
  const [copied, setCopied] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);

  const optionsRef = useRef(options);
  optionsRef.current = options;

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") {
      root.classList.add("dark");
    } else {
      root.classList.remove("dark");
    }
    localStorage.setItem("folio-theme", theme);
  }, [theme]);

  const pushToast = useCallback((toast: Omit<ToastMessage, "id">) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev, { ...toast, id }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 5500);
  }, []);

  const convertItem = useCallback(
    async (id: string, path: string, opts: ConversionOptions) => {
      if (!isTauriEnv()) {
        setQueue((prev) =>
          prev.map((q) =>
            q.id === id
              ? {
                  ...q,
                  status: "error",
                  error: "Tauri desktop runtime is required to read local PDF files.",
                }
              : q
          )
        );
        return;
      }

      try {
        const result = await invoke<ConversionResult>("convert_pdf", {
          path,
          options: opts,
        });
        setQueue((prev) =>
          prev.map((q) =>
            q.id === id
              ? {
                  ...q,
                  status: "ready",
                  result,
                  editedMarkdown: result.markdown,
                  error: undefined,
                }
              : q
          )
        );
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        setQueue((prev) =>
          prev.map((q) =>
            q.id === id ? { ...q, status: "error", error: message } : q
          )
        );
        pushToast({
          kind: "error",
          title: `Failed to convert ${baseName(path)}`,
          description: message,
        });
      }
    },
    [pushToast]
  );

  const enqueuePaths = useCallback(
    (paths: string[]) => {
      const pdfPaths = paths.filter((p) => p.toLowerCase().endsWith(".pdf"));
      if (pdfPaths.length === 0) {
        pushToast({
          kind: "error",
          title: "Unsupported file type",
          description: "Please drop or select .pdf documents.",
        });
        return;
      }

      const newItems: QueueItem[] = pdfPaths.map((p) => ({
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        path: p,
        fileName: baseName(p),
        status: "converting",
        editedMarkdown: "",
      }));

      setQueue((prev) => [...prev, ...newItems]);
      setActiveId((prev) => prev ?? newItems[0].id);

      const opts = optionsRef.current;
      for (const item of newItems) {
        void convertItem(item.id, item.path, opts);
      }
    },
    [convertItem, pushToast]
  );

  const handleAddFiles = useCallback(async () => {
    if (!isTauriEnv()) {
      pushToast({
        kind: "error",
        title: "Desktop runtime required",
        description: "Run via `npm run tauri dev` to open native file dialogs.",
      });
      return;
    }

    const selected = await openDialog({
      multiple: true,
      filters: [{ name: "PDF Documents", extensions: ["pdf"] }],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    enqueuePaths(paths);
  }, [enqueuePaths, pushToast]);

  // Native Tauri drag-and-drop listener
  useEffect(() => {
    if (!isTauriEnv()) return;
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          setIsDragging(true);
        } else if (event.payload.type === "leave") {
          setIsDragging(false);
        } else if (event.payload.type === "drop") {
          setIsDragging(false);
          enqueuePaths(event.payload.paths);
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [enqueuePaths]);

  const activeItem = queue.find((q) => q.id === activeId) ?? null;

  const handleCopy = useCallback(async () => {
    if (!activeItem || activeItem.status !== "ready") return;
    await navigator.clipboard.writeText(activeItem.editedMarkdown);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  }, [activeItem]);

  const handleExportActive = useCallback(async () => {
    if (!activeItem || activeItem.status !== "ready" || !isTauriEnv()) return;
    const defaultName = activeItem.fileName.replace(/\.pdf$/i, ".md");
    const outputPath = await saveDialog({
      defaultPath: defaultName,
      filters: [{ name: "Markdown", extensions: ["md"] }],
    });
    if (!outputPath) return;

    try {
      const saved = await invoke<string>("save_markdown", {
        outputPath,
        markdown: activeItem.editedMarkdown,
        images: activeItem.result?.images ?? [],
        extractImages: optionsRef.current.extractImages,
      });
      pushToast({
        kind: "success",
        title: "Markdown exported",
        description: saved,
        actionLabel: "Show in Explorer",
        actionPath: saved,
      });
    } catch (err) {
      pushToast({
        kind: "error",
        title: "Export failed",
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }, [activeItem, pushToast]);

  const handleBatchExport = useCallback(async () => {
    if (!isTauriEnv()) return;
    const readyItems = queue.filter((q) => q.status === "ready");
    if (readyItems.length === 0) return;

    const dir = await openDialog({
      directory: true,
      multiple: false,
      title: "Select Export Folder",
    });
    if (!dir || Array.isArray(dir)) return;

    try {
      const summary = await invoke<BatchExportSummary>("export_batch", {
        items: readyItems.map((q) => ({
          fileName: q.fileName,
          markdown: q.editedMarkdown,
          images: q.result?.images ?? [],
        })),
        outputDir: dir,
        extractImages: optionsRef.current.extractImages,
      });
      pushToast({
        kind: "success",
        title: `Exported ${summary.exportedCount} Markdown files`,
        description: summary.outputDir,
        actionLabel: "Open Folder",
        actionPath: summary.outputDir,
      });
    } catch (err) {
      pushToast({
        kind: "error",
        title: "Batch export failed",
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }, [queue, pushToast]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void handleAddFiles();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleExportActive();
      } else if (
        (e.ctrlKey || e.metaKey) &&
        e.shiftKey &&
        e.key.toLowerCase() === "c"
      ) {
        e.preventDefault();
        void handleCopy();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleAddFiles, handleExportActive, handleCopy]);

  const handleReconvertActive = () => {
    if (!activeItem) return;
    setQueue((prev) =>
      prev.map((q) =>
        q.id === activeItem.id ? { ...q, status: "converting", error: undefined } : q
      )
    );
    void convertItem(activeItem.id, activeItem.path, options);
  };

  const handleRemove = (id: string) => {
    setQueue((prev) => {
      const next = prev.filter((q) => q.id !== id);
      if (activeId === id) {
        setActiveId(next[0]?.id ?? null);
      }
      return next;
    });
  };

  const handleClearAll = () => {
    setQueue([]);
    setActiveId(null);
  };

  const handleEditMarkdown = (id: string, markdown: string) => {
    setQueue((prev) =>
      prev.map((q) => (q.id === id ? { ...q, editedMarkdown: markdown } : q))
    );
  };

  const handleResetEdits = (id: string) => {
    setQueue((prev) =>
      prev.map((q) =>
        q.id === id && q.result
          ? { ...q, editedMarkdown: q.result.markdown }
          : q
      )
    );
  };

  const handleRevealPath = (path: string) => {
    if (!isTauriEnv()) return;
    void invoke("reveal_in_explorer", { path });
  };

  return (
    <div className="h-screen w-screen flex flex-col overflow-hidden relative">
      <Header
        viewMode={viewMode}
        onViewModeChange={setViewMode}
        theme={theme}
        onToggleTheme={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
        hasActiveContent={activeItem?.status === "ready"}
        copied={copied}
        onCopy={() => void handleCopy()}
        onExport={() => void handleExportActive()}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <Sidebar
          queue={queue}
          activeId={activeId}
          options={options}
          onSelect={setActiveId}
          onRemove={handleRemove}
          onClearAll={handleClearAll}
          onAddFiles={() => void handleAddFiles()}
          onOptionsChange={setOptions}
          onReconvertActive={handleReconvertActive}
          onBatchExport={() => void handleBatchExport()}
        />

        <Workspace
          item={activeItem}
          viewMode={viewMode}
          onAddFiles={() => void handleAddFiles()}
          onEditMarkdown={handleEditMarkdown}
          onResetEdits={handleResetEdits}
        />
      </div>

      {/* Drag-and-drop overlay */}
      {isDragging && (
        <div
          className="fixed inset-0 z-40 flex items-center justify-center backdrop-blur-[2px]"
          style={{ backgroundColor: "rgba(17, 17, 17, 0.35)" }}
        >
          <div
            className="border-2 border-dashed px-10 py-8 rounded-[4px] text-center"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--accent)",
            }}
          >
            <FileUp
              className="w-8 h-8 mx-auto mb-2"
              style={{ color: "var(--accent)" }}
              aria-hidden="true"
            />
            <div className="font-editorial text-lg font-medium">
              Drop PDF files to convert
            </div>
            <div className="font-mono-code text-xs mt-1" style={{ color: "var(--ink-muted)" }}>
              Processed locally in Rust
            </div>
          </div>
        </div>
      )}

      <ToastContainer
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((t) => t.id !== id))}
        onAction={handleRevealPath}
      />
    </div>
  );
}

export default App;
