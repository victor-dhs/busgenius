import { DEFAULT_DRAFT, type FilterDraft } from "./filter-draft";

/** A named filter the user saved to apply again later. */
export interface FilterProfile {
  name: string;
  draft: FilterDraft;
}

/** Profiles live in the app's local storage until sessions (F-SES-01) exist in the backend. */
export const STORAGE_KEY = "busgenius.filterProfiles";
const VERSION = 1;

/** Reads the saved profiles; anything unreadable is ignored rather than breaking the panel. */
export function loadProfiles(storage: Storage = localStorage): FilterProfile[] {
  try {
    const raw = storage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null) return [];
    const { version, profiles } = parsed as { version?: unknown; profiles?: unknown };
    if (version !== VERSION || !Array.isArray(profiles)) return [];
    return profiles
      .filter(
        (p): p is FilterProfile =>
          typeof p?.name === "string" && typeof p?.draft === "object" && p.draft !== null,
      )
      .map((p) => ({ name: p.name, draft: { ...DEFAULT_DRAFT, ...p.draft } }));
  } catch {
    return [];
  }
}

export function saveProfiles(profiles: FilterProfile[], storage: Storage = localStorage): void {
  storage.setItem(STORAGE_KEY, JSON.stringify({ version: VERSION, profiles }));
}

/** Adds the profile, or replaces the one with the same name; the list stays sorted by name. */
export function upsertProfile(profiles: FilterProfile[], profile: FilterProfile): FilterProfile[] {
  return [...profiles.filter((p) => p.name !== profile.name), profile].sort((a, b) =>
    a.name.localeCompare(b.name),
  );
}

export function removeProfile(profiles: FilterProfile[], name: string): FilterProfile[] {
  return profiles.filter((p) => p.name !== name);
}
