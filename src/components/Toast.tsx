// SPDX-License-Identifier: AGPL-3.0-or-later

import { AlertCircle, CheckCircle2, FolderOpen, X } from "lucide-react";
import { ToastMessage } from "../types";

interface ToastProps {
  toasts: ToastMessage[];
  onDismiss: (id: string) => void;
  onAction: (path: string) => void;
}

export function ToastContainer({ toasts, onDismiss, onAction }: ToastProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm w-full pointer-events-none">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role="status"
          className="pointer-events-auto border p-3 rounded-[4px] flex items-start gap-2.5"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor:
              toast.kind === "error" ? "var(--danger)" : "var(--border-hairline)",
          }}
        >
          <div className="mt-0.5 shrink-0">
            {toast.kind === "error" ? (
              <AlertCircle className="w-4 h-4" style={{ color: "var(--danger)" }} aria-hidden="true" />
            ) : (
              <CheckCircle2 className="w-4 h-4" style={{ color: "var(--accent)" }} aria-hidden="true" />
            )}
          </div>
          <div className="flex-1 min-w-0">
            <div className="text-xs font-medium">{toast.title}</div>
            {toast.description && (
              <div
                className="font-mono-code text-[11px] mt-0.5 truncate"
                style={{ color: "var(--ink-muted)" }}
                title={toast.description}
              >
                {toast.description}
              </div>
            )}
            {toast.actionLabel && toast.actionPath && (
              <button
                type="button"
                onClick={() => onAction(toast.actionPath!)}
                className="inline-flex items-center gap-1 text-[11px] font-medium mt-1.5 underline underline-offset-2"
                style={{ color: "var(--accent)" }}
              >
                <FolderOpen className="w-3 h-3" aria-hidden="true" />
                <span>{toast.actionLabel}</span>
              </button>
            )}
          </div>
          <button
            type="button"
            onClick={() => onDismiss(toast.id)}
            aria-label="Dismiss notification"
            className="p-0.5 rounded hover:opacity-75"
            style={{ color: "var(--ink-muted)" }}
          >
            <X className="w-3.5 h-3.5" aria-hidden="true" />
          </button>
        </div>
      ))}
    </div>
  );
}
