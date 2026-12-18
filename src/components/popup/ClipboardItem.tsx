import React from "react";
import {
  Braces,
  Code2,
  Eye,
  EyeOff,
  File,
  FileText,
  Image as ImageIcon,
  Pencil,
  Pin,
  Trash2,
} from "lucide-react";
import { looksLikeJson } from "../../lib/json";
import type { ActionInfo, ClipboardRecord } from "../../lib/types";
import {
  formatAppName,
  formatBytes,
  formatRelativeTime,
  getFileName,
  maskSecureText,
} from "../../lib/utils";

interface ClipboardItemProps {
  record: ClipboardRecord;
  index: number;
  isSelected: boolean;
  actions: ActionInfo[];
  showSourceApp: boolean;
  showTimestamp: boolean;
  onSelect: (id: number, forceCopyOnly?: boolean) => void;
  onFilterApp: (app: string) => void;
  onHover: (index: number) => void;
  onTogglePin: (id: number) => void;
  onToggleSecure: (id: number) => void;
  onDelete: (id: number) => void;
  onExecuteAction: (actionId: string, id: number) => void;
}

function ActionIcon({ icon }: { icon: string }) {
  if (icon === "braces") return <Braces className="w-3.5 h-3.5 text-indigo-500" />;
  if (icon === "pencil") return <Pencil className="w-3 h-3" />;
  if (icon === "code") return <Code2 className="w-3 h-3" />;
  if (icon === "file-text") return <FileText className="w-3 h-3" />;
  return <Code2 className="w-3 h-3" />;
}

export const ClipboardItem: React.FC<ClipboardItemProps> = React.memo(
  ({
    record,
    index,
    isSelected,
    actions,
    showSourceApp,
    showTimestamp,
    onSelect,
    onHover,
    onFilterApp,
    onTogglePin,
    onToggleSecure,
    onDelete,
    onExecuteAction,
  }) => {
    const json = React.useMemo(() => record.contentType === "text" && !record.isSecure &&
      looksLikeJson(record.contentText ?? ""), [record.contentType, record.contentText, record.isSecure]);
    const appName = formatAppName(record.sourceApp);

    return (
      <div
        data-record-id={record.id}
        onClick={() => onSelect(record.id)}
        onMouseEnter={() => onHover(index)}
        className={`group relative flex items-start gap-2.5 px-3 py-2 mx-1.5 my-0.5 rounded-lg cursor-pointer transition-colors ${
          isSelected
            ? "bg-indigo-500/15 dark:bg-indigo-500/25 ring-1 ring-indigo-500/40"
            : "hover:bg-slate-200/60 dark:hover:bg-slate-800/70"
        }`}
      >
        {/* Left Icon / Thumbnail */}
        <div className="shrink-0 mt-0.5">
          {record.contentType === "image" && record.thumbnailBase64 ? (
            <img
              src={record.thumbnailBase64}
              alt="Clipboard thumbnail"
              loading="lazy"
              className="w-9 h-9 rounded object-cover border border-slate-300/60 dark:border-slate-700"
            />
          ) : record.contentType === "image" ? (
            <div className="w-9 h-9 rounded bg-purple-500/15 text-purple-600 dark:text-purple-400 flex items-center justify-center">
              <ImageIcon className="w-4 h-4" />
            </div>
          ) : record.contentType === "file" ? (
            <div className="w-7 h-7 rounded bg-amber-500/15 text-amber-600 dark:text-amber-400 flex items-center justify-center">
              <File className="w-4 h-4" />
            </div>
          ) : json ? (
            <div className="w-7 h-7 rounded bg-indigo-500/10 text-indigo-600 dark:text-indigo-300 grid place-items-center">
              <Braces className="size-4" />
            </div>
          ) : (
            <div className="w-7 h-7 rounded bg-slate-500/10 text-slate-500 dark:text-slate-400 flex items-center justify-center">
              <FileText className="w-4 h-4" />
            </div>
          )}
        </div>

        {/* Content Preview */}
        <div className="flex-1 min-w-0">
          {record.contentType === "text" && (
            <p className="text-[13px] leading-snug text-slate-800 dark:text-slate-100 line-clamp-2 break-all font-normal">
              {record.isSecure && record.contentText !== null
                ? maskSecureText(record.contentText)
                : record.contentText}
            </p>
          )}

          {record.contentType === "image" && (
            <div className="text-[13px] text-slate-800 dark:text-slate-100 font-medium">
              Image{" "}
              {record.imageWidth && record.imageHeight
                ? `${record.imageWidth}×${record.imageHeight}`
                : ""}
            </div>
          )}

          {record.contentType === "file" && record.contentFilePath && (
            <div>
              <p className="text-[13px] font-medium text-slate-800 dark:text-slate-100 truncate">
                {getFileName(record.contentFilePath)}
              </p>
              <p title={record.contentFilePath} className="text-[11px] text-slate-500 dark:text-slate-400 truncate font-mono">
                {record.contentFilePath}
              </p>
            </div>
          )}

          {/* Metadata Row */}
          <div className="flex items-center gap-2 mt-1 text-[11px] text-slate-400 dark:text-slate-500">
            {record.isPinned && (
              <span className="inline-flex items-center gap-0.5 text-amber-500 font-medium">
                <Pin className="w-2.5 h-2.5 fill-current" />
                Pinned
              </span>
            )}
            {showTimestamp && <span>{formatRelativeTime(record.updatedAt)}</span>}
            {showSourceApp && appName && (
              <>
                <span>·</span>
                <button title={`Filter by ${appName}`} className="truncate max-w-[110px] hover:text-indigo-600 hover:underline"
                  onClick={(e) => {
                    e.stopPropagation();
                    if (record.sourceApp) onFilterApp(record.sourceApp);
                  }}>{appName}</button>
              </>
            )}
            {record.contentType !== "file" && (
              <>
                <span>·</span>
                <span>{formatBytes(record.contentSize)}</span>
              </>
            )}
          </div>
        </div>

        {/* Hover / Selected Actions */}
        <div
          className={`shrink-0 grid grid-rows-2 grid-flow-col gap-0.5 self-center transition-opacity ${
            isSelected ? "opacity-100" : "opacity-0 group-hover:opacity-100"
          }`}
        >
          {/* Dynamic Actions from ActionRegistry (e.g. Preview HTML / Preview Markdown for text) */}
          {actions.filter(action => action.id !== "preview_json" || json).map((action) => (
            <button
              key={action.id}
              title={action.label}
              aria-label={action.label}
              onClick={(e) => {
                e.stopPropagation();
                onExecuteAction(action.id, record.id);
              }}
              className="p-1 rounded-md text-slate-500 hover:text-indigo-600 hover:bg-indigo-500/10 dark:text-slate-400 dark:hover:text-indigo-400 transition-colors"
            >
              <ActionIcon icon={action.icon} />
            </button>
          ))}

          {record.isPinned && record.contentType === "text" && (
            <button
              title={record.isSecure ? "Security: Show text" : "Security: Hide text"}
              aria-label={record.isSecure ? "Security: Show text" : "Security: Hide text"}
              aria-pressed={record.isSecure}
              onClick={(e) => {
                e.stopPropagation();
                onToggleSecure(record.id);
              }}
              className={`p-1 rounded-md transition-colors ${
                record.isSecure
                  ? "text-indigo-500 hover:bg-indigo-500/10 dark:text-indigo-400"
                  : "text-slate-500 hover:text-indigo-500 hover:bg-indigo-500/10 dark:text-slate-400"
              }`}
            >
              {record.isSecure ? (
                <EyeOff className="w-3 h-3" />
              ) : (
                <Eye className="w-3 h-3" />
              )}
            </button>
          )}

          <button
            title={record.isPinned ? "Unpin" : "Pin"}
            onClick={(e) => {
              e.stopPropagation();
              onTogglePin(record.id);
            }}
            className={`p-1 rounded-md transition-colors ${
              record.isPinned
                ? "text-amber-500 hover:bg-amber-500/10"
                : "text-slate-500 hover:text-amber-500 hover:bg-amber-500/10 dark:text-slate-400"
            }`}
          >
            <Pin className={`w-3 h-3 ${record.isPinned ? "fill-current" : ""}`} />
          </button>

          <button
            title="Delete"
            onClick={(e) => {
              e.stopPropagation();
              onDelete(record.id);
            }}
            className="p-1 rounded-md text-slate-500 hover:text-rose-500 hover:bg-rose-500/10 dark:text-slate-400 transition-colors"
          >
            <Trash2 className="w-3 h-3" />
          </button>
        </div>
      </div>
    );
  }
);
