// SPDX-License-Identifier: AGPL-3.0-or-later

import { Check, Columns2, Copy, Download, Eye, FileCode2, Moon, Sun } from "lucide-react";
import { ThemeMode, ViewMode } from "../types";

interface HeaderProps {
  viewMode: ViewMode;
  onViewModeChange: (mode: ViewMode) => void;
  theme: ThemeMode;
  onToggleTheme: () => void;
  hasActiveContent: boolean;
  copied: boolean;
  onCopy: () => void;
  onExport: () => void;
}

export function Header({
  viewMode,
  onViewModeChange,
  theme,
  onToggleTheme,
  hasActiveContent,
  copied,
  onCopy,
  onExport,
}: HeaderProps) {
  const views: { id: ViewMode; label: string; icon: typeof FileCode2 }[] = [
    { id: "editor", label: "Editor", icon: FileCode2 },
    { id: "split", label: "Split", icon: Columns2 },
    { id: "preview", label: "Preview", icon: Eye },
  ];

  return (
    <header
      className="h-[52px] shrink-0 flex items-center justify-between px-4 border-b select-none"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-hairline)",
      }}
    >
      {/* Left: Editorial Wordmark */}
      <div className="flex items-center gap-3">
        <div className="flex items-baseline gap-2">
          <span className="font-editorial text-xl font-semibold tracking-tight">
            FOLIO
          </span>
          <span
            className="font-mono-code text-[11px] uppercase tracking-wider px-1.5 py-0.5 border rounded-[3px]"
            style={{
              color: "var(--ink-muted)",
              borderColor: "var(--border-hairline)",
              backgroundColor: "var(--bg-muted)",
            }}
          >
            PDF → MD
          </span>
        </div>
      </div>

      {/* Center: Segmented View Switcher */}
      <nav
        aria-label="Workspace view mode"
        className="flex items-center p-0.5 border rounded-[4px]"
        style={{
          borderColor: "var(--border-hairline)",
          backgroundColor: "var(--bg-muted)",
        }}
      >
        {views.map(({ id, label, icon: Icon }) => {
          const active = viewMode === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onViewModeChange(id)}
              className="flex items-center gap-1.5 px-2.5 py-1 text-xs font-medium rounded-[3px] transition-colors duration-150"
              style={{
                backgroundColor: active ? "var(--bg-surface)" : "transparent",
                color: active ? "var(--ink-primary)" : "var(--ink-muted)",
                border: active ? "1px solid var(--border-hairline)" : "1px solid transparent",
              }}
            >
              <Icon className="w-3.5 h-3.5" aria-hidden="true" />
              <span>{label}</span>
            </button>
          );
        })}
      </nav>

      {/* Right: Theme + Copy + Export */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onToggleTheme}
          aria-label={theme === "light" ? "Switch to dark mode" : "Switch to light mode"}
          title={theme === "light" ? "Dark mode" : "Light mode"}
          className="p-2 border rounded-[4px] transition-colors duration-150 hover:opacity-80"
          style={{
            borderColor: "var(--border-hairline)",
            backgroundColor: "var(--bg-surface)",
            color: "var(--ink-muted)",
          }}
        >
          {theme === "light" ? (
            <Moon className="w-4 h-4" aria-hidden="true" />
          ) : (
            <Sun className="w-4 h-4" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          disabled={!hasActiveContent}
          onClick={onCopy}
          title="Copy Markdown (Ctrl+Shift+C)"
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium border rounded-[4px] transition-colors duration-150 disabled:opacity-40 disabled:cursor-not-allowed"
          style={{
            borderColor: "var(--border-hairline)",
            backgroundColor: "var(--bg-surface)",
            color: "var(--ink-primary)",
          }}
        >
          {copied ? (
            <>
              <Check className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} aria-hidden="true" />
              <span>Copied</span>
            </>
          ) : (
            <>
              <Copy className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Copy MD</span>
            </>
          )}
        </button>

        <button
          type="button"
          disabled={!hasActiveContent}
          onClick={onExport}
          title="Export .md file (Ctrl+S)"
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-[4px] transition-opacity duration-150 hover:opacity-90 disabled:opacity-40 disabled:cursor-not-allowed"
          style={{
            backgroundColor: "var(--accent)",
            color: "var(--on-accent)",
          }}
        >
          <Download className="w-3.5 h-3.5" aria-hidden="true" />
          <span>Export .md</span>
        </button>
      </div>
    </header>
  );
}
