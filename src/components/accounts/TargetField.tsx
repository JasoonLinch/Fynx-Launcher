import { CircleCheck, CircleX, Link2 } from "lucide-react";
import { useEffect, useState } from "react";
import { GlassChip, GlassInput } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import type { Target } from "@/types/models";

/** Ubah target menjadi teks yang bisa diedit ulang. */
export function targetToInput(t: Target | null): string {
  if (!t) return "";
  switch (t.kind) {
    case "place":
      return String(t.placeId ?? "");
    case "job":
      return `${t.placeId ?? ""}:${t.code ?? ""}`;
    case "private_server":
      return `https://www.roblox.com/games/${t.placeId ?? ""}?privateServerLinkCode=${t.code ?? ""}`;
    case "share_link":
      return `https://www.roblox.com/share?code=${t.code ?? ""}&type=Server`;
    case "private_access":
      return String(t.placeId ?? "");
  }
}

export type TargetState = { input: string; parsed: Target | null; error: string | null };

/**
 * Input target game; di-parse oleh Rust (`resolve_target`) dengan debounce.
 * `onChange` menerima target hasil parse (null bila kosong) dan status error.
 */
export function TargetField({ value, onChange }: { value: TargetState; onChange: (s: TargetState) => void }) {
  const t = useT();
  const [input, setInput] = useState(value.input);

  useEffect(() => {
    const raw = input.trim();
    if (raw === "") {
      onChange({ input, parsed: null, error: null });
      return;
    }
    const handle = window.setTimeout(() => {
      api
        .resolveTarget(raw)
        .then((parsed) => onChange({ input, parsed, error: null }))
        .catch((err: unknown) => onChange({ input, parsed: null, error: errorMessage(err) }));
    }, 250);
    return () => window.clearTimeout(handle);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- onChange dari parent tidak stabil
  }, [input]);

  const p = value.parsed;
  const kindLabel: Record<Target["kind"], string> = {
    place: t("target.kind.place"),
    private_server: t("target.kind.private_server"),
    job: t("target.kind.job"),
    share_link: t("target.kind.share_link"),
    private_access: t("target.kind.private_server"),
  };

  return (
    <div className="flex flex-col gap-2">
      <GlassInput
        label={t("target.label")}
        placeholder={t("target.placeholder")}
        value={input}
        icon={<Link2 size={15} />}
        onChange={(e) => setInput(e.target.value)}
        error={value.error ?? undefined}
        hint={value.error ? undefined : t("target.hint")}
        spellCheck={false}
      />
      {p && !value.error && (
        <div className="flex flex-wrap items-center gap-1.5" aria-live="polite">
          <GlassChip tone="success" icon={<CircleCheck size={12} />}>
            {kindLabel[p.kind]}
          </GlassChip>
          {p.placeId && <GlassChip>Place {p.placeId}</GlassChip>}
          {p.code && <GlassChip className="max-w-[220px] font-mono">{p.code}</GlassChip>}
          {p.kind === "share_link" && (
            <GlassChip tone="warning" icon={<CircleX size={12} />}>
              {t("target.shareLater")}
            </GlassChip>
          )}
        </div>
      )}
    </div>
  );
}
