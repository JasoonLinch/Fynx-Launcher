import { Plus, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { GlassButton, GlassInput, GlassSelect } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { useGraphics } from "@/stores/graphics";
import { toast } from "@/stores/toast";

type Row = { name: string; value: string };

const toRows = (flags: Record<string, string>): Row[] =>
  Object.entries(flags).map(([name, value]) => ({ name, value }));

/** Editor custom FFlags: hanya flag di allowlist resmi Roblox (dipilih dari dropdown). */
export function FFlagEditor() {
  const t = useT();
  const saved = useGraphics((s) => s.settings?.customFflags);
  const allowlist = useGraphics((s) => s.allowlist);
  // Draft lokal; `null` = belum diubah (tampilkan nilai tersimpan).
  const [draftRows, setDraftRows] = useState<Row[] | null>(null);
  const rows = draftRows ?? toRows(saved ?? {});
  const setRows = (f: (r: Row[]) => Row[]) => setDraftRows(f(rows));
  const [pick, setPick] = useState("");
  const [busy, setBusy] = useState(false);

  const kinds = useMemo(() => new Map(allowlist.map((f) => [f.name, f.kind])), [allowlist]);
  const unused = allowlist.filter((f) => !rows.some((r) => r.name === f.name));
  const dirty = JSON.stringify(rows) !== JSON.stringify(toRows(saved ?? {}));

  const add = () => {
    if (!pick) return;
    setRows((r) => [...r, { name: pick, value: kinds.get(pick) === "bool" ? "True" : "0" }]);
    setPick("");
  };

  const save = async () => {
    setBusy(true);
    try {
      await useGraphics.getState().setFlags(Object.fromEntries(rows.map((r) => [r.name, r.value.trim()])));
      setDraftRows(null);
      toast.success(t("graphics.flagsSaved"));
    } catch (err) {
      toast.error(t("graphics.flagsInvalid"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-3">
      <div>
        <h3 className="text-[13px] font-medium text-fg">{t("graphics.flags")}</h3>
        <p className="mt-0.5 text-xs text-fg-3">{t("graphics.flagsHint")}</p>
      </div>
      {rows.length > 0 && (
        <ul className="flex flex-col gap-2">
          {rows.map((r, i) => (
            <li key={r.name} className="flex items-end gap-2">
              <span className="min-w-0 flex-1 truncate pb-2.5 font-mono text-xs text-fg-2" title={r.name}>
                {r.name}
              </span>
              {kinds.get(r.name) === "bool" ? (
                <GlassSelect
                  label={r.name}
                  className="w-28 [&>label]:sr-only"
                  value={r.value}
                  onChange={(e) => setRows((all) => all.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))}
                >
                  <option value="True">True</option>
                  <option value="False">False</option>
                </GlassSelect>
              ) : (
                <GlassInput
                  label={r.name}
                  hideLabel
                  className="w-28"
                  inputMode="numeric"
                  value={r.value}
                  onChange={(e) => setRows((all) => all.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))}
                />
              )}
              <GlassButton
                size="icon"
                variant="ghost"
                aria-label={t("graphics.flagRemove", { name: r.name })}
                onClick={() => setRows((all) => all.filter((_, j) => j !== i))}
              >
                <Trash2 size={15} aria-hidden />
              </GlassButton>
            </li>
          ))}
        </ul>
      )}
      <div className="flex items-end gap-2">
        <GlassSelect
          className="min-w-0 flex-1"
          label={t("graphics.flagAdd")}
          value={pick}
          onChange={(e) => setPick(e.target.value)}
        >
          <option value="">{t("graphics.flagPick")}</option>
          {unused.map((f) => (
            <option key={f.name} value={f.name}>
              {f.name}
            </option>
          ))}
        </GlassSelect>
        <GlassButton size="icon" aria-label={t("graphics.flagAdd")} disabled={!pick} onClick={add}>
          <Plus size={15} aria-hidden />
        </GlassButton>
      </div>
      <div>
        <GlassButton variant="primary" disabled={!dirty || busy} onClick={() => void save()}>
          {t("graphics.flagsSave")}
        </GlassButton>
      </div>
    </div>
  );
}
