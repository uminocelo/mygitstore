<script lang="ts">
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount } from "svelte";
  import EmptyState from "./lib/EmptyState.svelte";
  import RepoCardGrid, { type ShelfFilter } from "./lib/RepoCardGrid.svelte";
  import {
    getStatus,
    openInEditor,
    openInFileManager,
    openInTerminal,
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
  let rootMissing = $state(false);
  let pendingBulkPush = $state<RepoCard[] | null>(null);
  let errorMessage = $state<string | null>(null);
  let activeFilter = $state<ShelfFilter>("all");
  let searchQuery = $state("");
  let unlistenProgress: UnlistenFn | null = null;

  let updatesCount = $derived(
    repos.filter((r) => (statuses[r.path]?.behind ?? 0) > 0).length,
  );
  let dirtyCount = $derived(
    repos.filter((r) => Boolean(statuses[r.path]?.dirty)).length,
  );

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
    rootMissing = false;
    errorMessage = null;
    try {
      const result = await scanLibrary();
      repos = result.repos;
      void loadStatuses(result.repos);
    } catch (err) {
      const parsed = parseCommandError(err);
      if (parsed.code === "root_missing") {
        rootMissing = true;
        repos = [];
      } else {
        errorMessage = parsed.message;
      }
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

  async function handleOpenEditor(repo: RepoCard) {
    errorMessage = null;
    try {
      await openInEditor(repo.path);
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    }
  }

  async function handleOpenTerminal(repo: RepoCard) {
    errorMessage = null;
    try {
      await openInTerminal(repo.path);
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

  async function executeBulk(
    kind: ActionKind,
    targetPaths?: string[],
    confirmed?: boolean,
  ) {
    errorMessage = null;
    try {
      const res = await runBulk(
        kind,
        targetPaths && targetPaths.length > 0 ? targetPaths : undefined,
        confirmed,
      );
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

  async function handleBulkAction(kind: ActionKind) {
    const selectedRepos = repos.filter((r) => Boolean(selectedPaths[r.path]));
    const targets = selectedRepos.length > 0 ? selectedRepos : repos;

    if (kind === "push") {
      pendingBulkPush = targets;
      return;
    }

    const chosen = selectedRepos.map((r) => r.path);
    await executeBulk(kind, chosen);
  }

  async function confirmBulkPush() {
    if (!pendingBulkPush) return;
    const targets = pendingBulkPush.map((r) => r.path);
    pendingBulkPush = null;
    await executeBulk("push", targets, true);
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

<div class="app-frame">
  <aside class="sidebar" aria-label="Store navigation">
    <div class="brand">
      <div class="brand-icon" aria-hidden="true">
        <svg
          width="18"
          height="18"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3z" />
          <path d="M12 12l8-4.5" />
          <path d="M12 12v9" />
          <path d="M12 12L4 7.5" />
        </svg>
      </div>
      <div>
        <span class="brand-name">MyPlaystore</span>
        <span class="brand-tag">Local Git Store</span>
      </div>
    </div>

    {#if prefs?.root_path}
      <nav class="nav-list">
        <button
          type="button"
          class={activeFilter === "all" ? "nav-item nav-item-active" : "nav-item"}
          onclick={() => (activeFilter = "all")}
        >
          <span>Discover</span>
          <span class="nav-count">{repos.length}</span>
        </button>
        <button
          type="button"
          class={activeFilter === "updates"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => (activeFilter = "updates")}
        >
          <span>Updates</span>
          <span class="nav-count">{updatesCount}</span>
        </button>
        <button
          type="button"
          class={activeFilter === "dirty"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => (activeFilter = "dirty")}
        >
          <span>Modified</span>
          <span class="nav-count">{dirtyCount}</span>
        </button>
        <button
          type="button"
          class={activeFilter === "local"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => (activeFilter = "local")}
        >
          <span>Local Only</span>
        </button>
      </nav>

      <div class="sidebar-footer">
        <p class="footer-label">Library Root</p>
        <p class="footer-path" title={prefs.root_path}>{prefs.root_path}</p>
        <button
          type="button"
          class="change-folder-btn"
          disabled={pickingFolder}
          onclick={handleChooseFolder}
        >
          {pickingFolder ? "Choosing…" : "Change folder"}
        </button>
      </div>
    {/if}
  </aside>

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
    {:else if rootMissing}
      <section class="missing-root-card" role="alert">
        <h2>Library folder not found</h2>
        <p>
          The remembered folder <code>{prefs.root_path}</code> no longer exists
          on disk.
        </p>
        <button
          type="button"
          class="recover-btn"
          disabled={pickingFolder}
          onclick={handleChooseFolder}
        >
          {pickingFolder ? "Choosing folder…" : "Choose new folder"}
        </button>
      </section>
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
        {activeFilter}
        {searchQuery}
        onRefresh={refreshLibrary}
        onOpenFolder={handleOpenFolder}
        onOpenEditor={handleOpenEditor}
        onOpenTerminal={handleOpenTerminal}
        onAction={handleAction}
        onToggleSelect={handleToggleSelect}
        onSelectAll={handleSelectAll}
        onClearSelection={handleClearSelection}
        onBulkAction={handleBulkAction}
        onFilterChange={(f) => (activeFilter = f)}
        onSearchChange={(q) => (searchQuery = q)}
        onRetryBulkJob={(repoPath, kind) => {
          const target = repos.find((r) => r.path === repoPath);
          if (target) void handleAction(target, kind);
        }}
        onDismissBulkReport={() => (bulkRun = null)}
      />
    {/if}
  </main>

  {#if pendingBulkPush}
    <div class="modal-backdrop" role="presentation">
      <div
        class="confirm-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="confirm-bulk-push-title"
      >
        <h3 id="confirm-bulk-push-title">Confirm Bulk Push</h3>
        <p>
          Push local commits to upstream for
          <strong>{pendingBulkPush.length}</strong>
          {pendingBulkPush.length === 1 ? "repository" : "repositories"}?
        </p>
        <ul class="confirm-repo-list">
          {#each pendingBulkPush as target (target.id)}
            <li>{target.name}</li>
          {/each}
        </ul>
        <div class="modal-actions">
          <button
            type="button"
            class="modal-btn"
            onclick={() => (pendingBulkPush = null)}
          >
            Cancel
          </button>
          <button
            type="button"
            class="modal-btn modal-btn-primary"
            onclick={confirmBulkPush}
          >
            Confirm push
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .app-frame {
    min-height: 100vh;
    display: grid;
    grid-template-columns: 230px minmax(0, 1fr);
  }

  .sidebar {
    background: var(--sidebar-bg);
    border-right: 1px solid var(--border);
    padding: 1.25rem 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0 0.4rem;
  }

  .brand-icon {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #0a84ff, #5e5ce6);
    color: #ffffff;
    box-shadow: 0 4px 10px rgba(10, 132, 255, 0.25);
    flex-shrink: 0;
  }

  .brand-name {
    display: block;
    font-size: 1rem;
    font-weight: 700;
    letter-spacing: -0.015em;
  }

  .brand-tag {
    display: block;
    font-size: 0.74rem;
    color: var(--muted);
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .nav-item {
    border: none;
    background: transparent;
    color: var(--text);
    border-radius: 10px;
    padding: 0.55rem 0.75rem;
    font-size: 0.9rem;
    font-weight: 500;
    display: flex;
    align-items: center;
    justify-content: space-between;
    cursor: pointer;
    text-align: left;
    transition: background 0.12s ease;
  }

  .nav-item:hover {
    background: var(--border);
  }

  .nav-item-active {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 650;
  }

  .nav-count {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--muted);
    background: var(--surface);
    padding: 0.08rem 0.48rem;
    border-radius: 999px;
  }

  .nav-item-active .nav-count {
    color: var(--accent);
  }

  .sidebar-footer {
    margin-top: auto;
    padding: 0.85rem;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .footer-label {
    margin: 0;
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted);
  }

  .footer-path {
    margin: 0.25rem 0 0.65rem;
    font-size: 0.78rem;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .change-folder-btn {
    width: 100%;
    border: 1px solid var(--border);
    background: var(--pill-bg);
    color: var(--text);
    border-radius: 999px;
    padding: 0.4rem 0.75rem;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
  }

  .change-folder-btn:hover:not(:disabled) {
    background: var(--pill-hover);
  }

  .content {
    padding: 1.75rem 2rem;
    min-width: 0;
  }

  .loading-state {
    text-align: center;
    color: var(--muted);
    margin-top: 4rem;
  }

  .error-banner {
    max-width: 720px;
    margin: 0 auto 1.5rem;
    padding: 0.9rem 1.2rem;
    border-radius: 14px;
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
    border-radius: 999px;
    padding: 0.35rem 0.85rem;
    cursor: pointer;
    font-weight: 600;
  }

  .missing-root-card {
    max-width: 520px;
    margin: 4rem auto;
    padding: 2.25rem;
    border-radius: 20px;
    background: var(--surface);
    border: 1px solid var(--danger-border);
    box-shadow: var(--shadow-card);
    text-align: center;
  }

  .missing-root-card h2 {
    margin: 0 0 0.6rem;
    font-size: 1.35rem;
  }

  .missing-root-card p {
    margin: 0 0 1.35rem;
    color: var(--muted);
    font-size: 0.94rem;
  }

  .recover-btn {
    border: none;
    border-radius: 999px;
    padding: 0.65rem 1.4rem;
    font-size: 0.92rem;
    font-weight: 600;
    background: var(--accent);
    color: var(--accent-text);
    cursor: pointer;
  }

  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: grid;
    place-items: center;
    padding: 1rem;
    z-index: 50;
  }

  .confirm-modal {
    width: 100%;
    max-width: 420px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 1.5rem;
    box-shadow: var(--shadow-card-hover);
  }

  .confirm-modal h3 {
    margin: 0 0 0.5rem;
    font-size: 1.15rem;
  }

  .confirm-modal p {
    margin: 0 0 0.75rem;
    color: var(--muted);
    font-size: 0.92rem;
  }

  .confirm-repo-list {
    margin: 0 0 1.25rem;
    padding-left: 1.2rem;
    max-height: 150px;
    overflow-y: auto;
    font-size: 0.86rem;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.55rem;
  }

  .modal-btn {
    border: 1px solid var(--border);
    background: var(--pill-bg);
    color: var(--text);
    border-radius: 999px;
    padding: 0.48rem 1rem;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
  }

  .modal-btn-primary {
    border: none;
    background: var(--accent);
    color: var(--accent-text);
  }

  @media (max-width: 760px) {
    .app-frame {
      grid-template-columns: 1fr;
    }

    .sidebar {
      border-right: none;
      border-bottom: 1px solid var(--border);
    }
  }
</style>
