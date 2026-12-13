import { memo } from "react";
import { cn } from "@/lib/cn";
import type { LogEntry } from "@/types/models";

const LEVEL_CLASS: Record<string, string> = {
  error: "text-danger",
  warn: "text-warning",
  info: "text-accent-text",
  debug: "text-fg-3",
  trace: "text-fg-3",
};

/** Sorot semua kemunculan `q` (case-insensitive) di dalam teks. */
function Highlight({ text, q }: { text: string; q: string }) {
  if (!q) return <>{text}</>;
  const lower = text.toLowerCase();
  const needle = q.toLowerCase();
  const parts: React.ReactNode[] = [];
  let i = 0;
  let k = 0;
  while (i < text.length) {
    const at = lower.indexOf(needle, i);
    if (at < 0) {
      parts.push(text.slice(i));
      break;
    }
    if (at > i) parts.push(text.slice(i, at));
    parts.push(
      <mark key={k++} className="rounded-sm bg-accent/35 text-fg">
        {text.slice(at, at + needle.length)}
      </mark>,
    );
    i = at + needle.length;
  }
  return <>{parts}</>;
}

export const LogRow = memo(function LogRow({ e, q, account }: { e: LogEntry; q: string; account?: string }) {
  const time = e.ts.slice(11, 23);
  return (
    <div className="grid grid-cols-[92px_52px_minmax(0,1fr)] gap-3 border-b border-white/5 px-3 py-1 font-mono text-[12px] leading-5 hover:bg-glass-hover">
      <span className="text-fg-3 tabular">{time}</span>
      <span className={cn("font-semibold uppercase", LEVEL_CLASS[e.level])}>{e.level}</span>
      <span className="min-w-0 break-words text-fg-2">
        <span className="text-fg-3">{e.target}</span>
        {account && <span className="ml-1.5 text-accent-text">[{account}]</span>}{" "}
        <span className="text-fg">
          <Highlight text={e.message} q={q} />
        </span>
      </span>
    </div>
  );
});
