import { useCallback } from "react";
import { useUi, type Lang } from "@/stores/ui";
import en from "./en.json";
import id from "./id.json";

export type TKey = keyof typeof id;

const dicts: Record<Lang, Record<TKey, string>> = { id, en };

/** Terjemahkan key; `{n}` diganti dengan nilai `vars.n`. Jatuh ke bahasa Indonesia bila key hilang. */
export function translate(lang: Lang, key: TKey, vars?: Record<string, string | number>): string {
  const raw = dicts[lang][key] ?? dicts.id[key] ?? key;
  if (!vars) return raw;
  return raw.replace(/\{(\w+)\}/g, (_, name: string) => String(vars[name] ?? `{${name}}`));
}

export function useT() {
  const lang = useUi((s) => s.lang);
  return useCallback(
    (key: TKey, vars?: Record<string, string | number>) => translate(lang, key, vars),
    [lang],
  );
}

export function useLang(): Lang {
  return useUi((s) => s.lang);
}
