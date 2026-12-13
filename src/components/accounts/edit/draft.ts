import type { Account, AccountPatch, Crop, PerfProfile } from "@/types/models";
import { targetToInput, type TargetState } from "../TargetField";

/** State form edit akun (semua tab). */
export type Draft = {
  alias: string;
  isMain: boolean;
  tags: string;
  groupIds: string[];
  target: TargetState;
  autoRelaunch: boolean;
  profile: PerfProfile;
  trackingEnabled: boolean;
  trackingCrop: Crop | null;
};

export type DraftProps = {
  draft: Draft;
  set: (patch: Partial<Draft>) => void;
  setProfile: (patch: Partial<PerfProfile>) => void;
};

export function draftFrom(a: Account): Draft {
  return {
    alias: a.alias ?? "",
    isMain: a.isMain,
    tags: a.tags.join(", "),
    groupIds: a.groupIds,
    target: { input: targetToInput(a.target), parsed: a.target, error: null },
    autoRelaunch: a.autoRelaunch,
    profile: a.profile,
    trackingEnabled: a.trackingEnabled,
    trackingCrop: a.trackingCrop,
  };
}

export function parseTags(raw: string): string[] {
  return raw
    .split(/[,\s]+/)
    .map((x) => x.replace(/^#/, "").trim())
    .filter(Boolean);
}

/** Patch lengkap dari draft (backend memvalidasi & menormalkan). */
export function patchFrom(d: Draft): AccountPatch {
  return {
    alias: d.alias.trim() === "" ? null : d.alias,
    isMain: d.isMain,
    tags: parseTags(d.tags),
    groupIds: d.groupIds,
    target: d.target.input.trim() === "" ? null : d.target.parsed,
    autoRelaunch: d.autoRelaunch,
    profile: d.profile,
    trackingEnabled: d.trackingEnabled,
    trackingCrop: d.trackingEnabled ? d.trackingCrop : null,
  };
}
