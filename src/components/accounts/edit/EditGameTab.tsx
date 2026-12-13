import { GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { TargetField } from "../TargetField";
import type { DraftProps } from "./draft";

export function EditGameTab({ draft, set }: DraftProps) {
  const t = useT();
  return (
    <div className="flex flex-col gap-5">
      <TargetField value={draft.target} onChange={(target) => set({ target })} />
      <div className="glass flex flex-col gap-2 rounded-md p-4">
        <GlassToggle
          label={t("edit.autoRelaunch")}
          checked={draft.autoRelaunch}
          onChange={(autoRelaunch) => set({ autoRelaunch })}
          className="justify-between"
        />
        <p className="text-xs leading-relaxed text-fg-3">{t("edit.autoRelaunchHint")}</p>
      </div>
    </div>
  );
}
