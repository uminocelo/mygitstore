import { invoke } from "@tauri-apps/api/core";

export interface RepoCard {
  id: string;
  name: string;
  path: string;
  status?: unknown;
  action?: unknown;
}

export interface ScanLibraryResponse {
  root_path: string;
  repos: RepoCard[];
}

export async function scanLibrary(
  rootPath?: string,
): Promise<ScanLibraryResponse> {
  return invoke<ScanLibraryResponse>(
    "scan_library",
    rootPath ? { root_path: rootPath } : {},
  );
}

export async function openInFileManager(
  path: string,
): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_file_manager", { path });
}
