// SPDX-License-Identifier: AGPL-3.0-or-later

export interface ConversionOptions {
  pageRange: string | null;
  includeFrontmatter: boolean;
  extractImages: boolean;
  detectTables: boolean;
  detectHeadings: boolean;
  pageBreaks: boolean;
  dehyphenate: boolean;
}

export const DEFAULT_OPTIONS: ConversionOptions = {
  pageRange: null,
  includeFrontmatter: true,
  extractImages: true,
  detectTables: true,
  detectHeadings: true,
  pageBreaks: true,
  dehyphenate: true,
};

export interface PdfMetadata {
  title: string | null;
  author: string | null;
  subject: string | null;
  creator: string | null;
  pageCount: number;
}

export interface ExtractedImage {
  id: string;
  filename: string;
  page: number;
  mimeType: string;
  width: number | null;
  height: number | null;
  dataBase64: string;
}

export interface DocumentStats {
  pagesTotal: number;
  pagesConverted: number;
  wordCount: number;
  charCount: number;
  headingCount: number;
  tableCount: number;
  imageCount: number;
  durationMs: number;
}

export interface ConversionResult {
  sourcePath: string;
  fileName: string;
  markdown: string;
  metadata: PdfMetadata;
  stats: DocumentStats;
  images: ExtractedImage[];
  warnings: string[];
}

export type QueueStatus = "converting" | "ready" | "error";

export interface QueueItem {
  id: string;
  path: string;
  fileName: string;
  status: QueueStatus;
  result?: ConversionResult;
  editedMarkdown: string;
  error?: string;
}

export type ViewMode = "editor" | "split" | "preview";
export type ThemeMode = "light" | "dark";

export interface ToastMessage {
  id: string;
  kind: "success" | "error" | "info";
  title: string;
  description?: string;
  actionLabel?: string;
  actionPath?: string;
}

export interface BatchExportSummary {
  exportedCount: number;
  outputDir: string;
  files: string[];
}
