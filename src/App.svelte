<script lang="ts">
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount } from "svelte";
  import EmptyState from "./lib/EmptyState.svelte";
  import RepoCardGrid from "./lib/RepoCardGrid.svelte";
  import {
    getStatus,
    openInFileManager,
    runAction,
    runBulk,
    scanLibrary,
    type ActionJob,
    type ActionKind,
    type ActionProgressPayload,
    type BulkRun,
    type RepoCard,
    type RepoStatus,
  } from "./lib/library";
  import {
    getPrefs,
    parseCommandError,
    setRootPath,
    type Prefs,
  } from "./lib/prefs";

  let prefs = $state<Prefs | null>(null);
  let repos = $state<RepoCard[]>([]);
  let statuses = $state<Record<string, RepoStatus>>({});
  let actions = $state<Record<string, ActionJob>>({});
  let selectedPaths = $state<Record<string, boolean>>({});
  let bulkRun = $state<BulkRun | null>(null);
  let loadingStatusPaths = $state<Record<string, boolean>>({});
  let loading = $state(true);
  let scanning = $state(false);
  let pickingFolder = $state(false);
  let errorMessage = $state<string | null>(null);
  let unlistenProgress: UnlistenFn | null = null;

  async function loadStatuses(repoList: RepoCard[]) {
    if (repoList.length === 0) return;

    const loadingMap: Record<string, boolean> = {};
    for (const repo of repoList) {
      loadingMap[repo.path] = true;
    }
    loadingStatusPaths = loadingMap;

    await Promise.all(
      repoList.map(async (repo) => {
        try {
          const res = await getStatus([repo.path]);
          const repoStatus = res.statuses[repo.path];
          if (repoStatus) {
            statuses = { ...statuses, [repo.path]: repoStatus };
          }
        } catch (err) {
          const parsed = parseCommandError(err);
          statuses = {
            ...statuses,
            [repo.path]: {
              branch: null,
              dirty: false,
              ahead: null,
              behind: null,
              upstream: null,
              error: parsed.message,
            },
          };
        } finally {
          loadingStatusPaths = { ...loadingStatusPaths, [repo.path]: false };
        }
      }),
    );
  }

  async function refreshLibrary() {
    if (!prefs?.root_path) return;
    scanning = true;
    errorMessage = null;
    try {
      const result = await scanLibrary();
      repos = result.repos;
      void loadStatuses(result.repos);
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    } finally {
      scanning = false;
    }
  }

  async function loadInitialPrefs() {
    loading = true;
    errorMessage = null;
    try {
      prefs = await getPrefs();
      if (prefs.root_path) {
        await refreshLibrary();
      }
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    } finally {
      loading = false;
    }
  }

  async function handleChooseFolder() {
    if (pickingFolder) return;
    pickingFolder = true;
    errorMessage = null;
    try {
      const result = await setRootPath({ pick: true });
      prefs = {
        version: prefs?.version ?? 1,
        root_path: result.root_path,
        updated_at: new Date().toISOString(),
      };
      await refreshLibrary();
    } catch (err) {
      const parsed = parseCommandError(err);
      if (parsed.code !== "cancelled") {
        errorMessage = parsed.message;
      }
    } finally {
      pickingFolder = false;
    }
  }

  async function handleOpenFolder(repo: RepoCard) {
    errorMessage = null;
    try {
      await openInFileManager(repo.path);
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    }
  }

  async function handleAction(repo: RepoCard, kind: ActionKind) {
    actions = {
      ...actions,
      [repo.path]: {
        id: `pending-${repo.path}`,
        repo_id: repo.path,
        kind,
        state: "running",
        error_code: null,
        message: null,
        started_at: new Date().toISOString(),
        finished_at: null,
      },
    };

    try {
      const res = await runAction(repo.path, kind);
      actions = { ...actions, [repo.path]: res.job };
      if (res.job.state === "ok") {
        await loadStatuses([repo]);
      }
    } catch (err) {
      const parsed = parseCommandError(err);
      actions = {
        ...actions,
        [repo.path]: {
          id: `err-${repo.path}`,
          repo_id: repo.path,
          kind,
          state: "error",
          error_code: parsed.code,
          message: parsed.message,
          started_at: null,
          finished_at: new Date().toISOString(),
        },
      };
    }
  }

  function handleToggleSelect(repo: RepoCard) {
    selectedPaths = {
      ...selectedPaths,
      [repo.path]: !selectedPaths[repo.path],
    };
  }

  function handleSelectAll() {
    const next: Record<string, boolean> = {};
    for (const repo of repos) {
      next[repo.path] = true;
    }
    selectedPaths = next;
  }

  function handleClearSelection() {
    selectedPaths = {};
  }

  async function handleBulkAction(kind: "fetch" | "pull") {
    errorMessage = null;
    const chosen = repos
      .filter((r) => Boolean(selectedPaths[r.path]))
      .map((r) => r.path);

    try {
      const res = await runBulk(kind, chosen.length > 0 ? chosen : undefined);
      bulkRun = res.bulk;
      const nextActions = { ...actions };
      for (const job of res.bulk.jobs) {
        nextActions[job.repo_id] = job;
      }
      actions = nextActions;
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    }
  }

  function applyProgressEvent(payload: ActionProgressPayload) {
    const job = payload.job;
    actions = { ...actions, [job.repo_id]: job };

    if (bulkRun && payload.bulk_id === bulkRun.id) {
      const updatedJobs = bulkRun.jobs.map((existing) =>
        existing.repo_id === job.repo_id ? job : existing,
      );
      const allDone = updatedJobs.every(
        (j) => j.state === "ok" || j.state === "error",
      );
      bulkRun = {
        ...bulkRun,
        jobs: updatedJobs,
        state: allDone ? "done" : "running",
      };
    }

    if (job.state === "ok") {
      const target = repos.find((r) => r.path === job.repo_id);
      if (target) {
        void loadStatuses([target]);
      }
    }
  }

  onMount(() => {
    void loadInitialPrefs();
    void listen<ActionProgressPayload>("action://progress", (event) => {
      applyProgressEvent(event.payload);
    })
      .then((unlisten) => {
        unlistenProgress = unlisten;
      })
      .catch(() => {
        // Ignore event registration failure in non-Tauri test environments
      });
  });

  onDestroy(() => {
    unlistenProgress?.();
  });
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <span class="brand-name">MyPlaystore</span>
      <span class="brand-tag">Local Git Library</span>
    </div>

    {#if prefs?.root_path}
      <button
        type="button"
        class="secondary-btn"
        disabled={pickingFolder}
        onclick={handleChooseFolder}
      >
        {pickingFolder ? "Choosing…" : "Change folder"}
      </button>
    {/if}
  </header>

  <main class="content">
    {#if errorMessage}
      <div class="error-banner" role="alert">
        <strong>Error:</strong>
        <span>{errorMessage}</span>
        {#if !prefs}
          <button type="button" class="retry-btn" onclick={loadInitialPrefs}>
            Retry
          </button>
        {/if}
      </div>
    {/if}

    {#if loading}
      <p class="loading-state">Loading MyPlaystore…</p>
    {:else if !prefs?.root_path}
      <EmptyState onChooseFolder={handleChooseFolder} busy={pickingFolder} />
    {:else}
      <RepoCardGrid
        rootPath={prefs.root_path}
        {repos}
        {statuses}
        {actions}
        {selectedPaths}
        {bulkRun}
        {loadingStatusPaths}
        {scanning}
        onRefresh={refreshLibrary}
        onOpenFolder={handleOpenFolder}
        onAction={handleAction}
        onToggleSelect={handleToggleSelect}
        onSelectAll={handleSelectAll}
        onClearSelection={handleClearSelection}
        onBulkAction={handleBulkAction}
      />
    {/if}
  </main>
</div>

<style>
  .shell {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }

  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.9rem 1.5rem;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }

  .brand {
    display: flex;
    align-items: baseline;
    gap: 0.65rem;
  }

  .brand-name {
    font-size: 1.05rem;
    font-weight: 700;
    letter-spacing: -0.01em;
  }

  .brand-tag {
    font-size: 0.8rem;
    color: var(--muted);
  }

  .secondary-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 6px;
    padding: 0.4rem 0.8rem;
    font-size: 0.85rem;
    font-weight: 500;
    cursor: pointer;
  }

  .secondary-btn:hover:not(:disabled) {
    border-color: var(--accent);
  }

  .content {
    flex: 1;
    padding: 1.5rem;
  }

  .loading-state {
    text-align: center;
    color: var(--muted);
    margin-top: 4rem;
  }

  .error-banner {
    max-width: 640px;
    margin: 0 auto 1.5rem;
    padding: 1rem 1.25rem;
    border-radius: 10px;
    background: var(--danger-bg);
    border: 1px solid var(--danger-border);
    color: var(--danger-text);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }

  .retry-btn {
    margin-left: auto;
    border: 1px solid var(--danger-border);
    background: transparent;
    color: var(--danger-text);
    border-radius: 6px;
    padding: 0.35rem 0.75rem;
    cursor: pointer;
    font-weight: 600;
  }
</style>
