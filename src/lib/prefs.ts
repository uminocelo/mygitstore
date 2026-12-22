import { invoke } from "@tauri-apps/api/core";

export interface Prefs {
  version: number;
  root_path: string | null;
  updated_at: string;
}

export async function getPrefs(): Promise<Prefs> {
  return invoke<Prefs>("get_prefs");
}
