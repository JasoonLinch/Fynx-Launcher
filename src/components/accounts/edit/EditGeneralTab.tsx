import { GlassInput, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { useAccounts } from "@/stores/accounts";
import type { DraftProps } from "./draft";

export function EditGeneralTab({ draft, set }: DraftProps) {
  const t = useT();
  const groups = useAccounts((s) => s.groups);
  return (
    <div className="flex flex-col gap-5">
      <GlassInput
        label={t("edit.alias")}
        value={draft.alias}
        maxLength={40}
        placeholder={t("edit.aliasPlaceholder")}
        hint={t("edit.aliasHint")}
        onChange={(e) => set({ alias: e.target.value })}
        data-autofocus
      />
      <GlassToggle
        label={t("edit.isMain")}
        checked={draft.isMain}
        onChange={(isMain) => set({ isMain })}
        className="justify-between"
      />
      <p className="-mt-3 text-xs text-fg-3">{t("edit.isMainHint")}</p>
      <GlassInput
        label={t("field.tags")}
        value={draft.tags}
        placeholder="farm, alt"
        hint={t("edit.tagsHint")}
        onChange={(e) => set({ tags: e.target.value })}
      />
      <fieldset className="flex flex-col gap-3">
        <legend className="mb-2 text-[13px] font-medium text-fg-2">{t("field.groups")}</legend>
        {groups.map((g) => (
          <div key={g.id} className="flex items-center gap-2">
            <span aria-hidden className="h-2.5 w-2.5 rounded-pill" style={{ background: g.color }} />
            <GlassToggle
              label={g.name}
              checked={draft.groupIds.includes(g.id)}
              onChange={(on) =>
                set({ groupIds: on ? [...draft.groupIds, g.id] : draft.groupIds.filter((x) => x !== g.id) })
              }
              className="flex-1 justify-between"
            />
          </div>
        ))}
      </fieldset>
    </div>
  );
}
