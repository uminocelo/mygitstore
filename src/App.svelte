<script lang="ts">
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount } from "svelte";
  import EmptyState from "./lib/EmptyState.svelte";
  import MyGitStoreLogo from "./lib/MyGitStoreLogo.svelte";
  import RemoteReposView from "./lib/RemoteReposView.svelte";
  import RepoCardGrid, { type ShelfFilter } from "./lib/RepoCardGrid.svelte";
  import RepoDetailView from "./lib/RepoDetail.svelte";
  import SettingsModal from "./lib/SettingsModal.svelte";
  import {
    cloneRemoteRepo,
    getRepoDetail,
    getRepoGithubActivity,
    getStatus,
    listRemoteRepos,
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
    type RemoteRepo,
    type RepoCard,
    type RepoDetail,
    type RepoGithubActivity,
    type RepoStatus,
  } from "./lib/library";
  import {
    addWorkspace,
    getPrefs,
    importParentWorkspaces,
    parseCommandError,
    removeWorkspace,
    setRootPath,
    switchWorkspace,
    syncNow,
    updateDaemonPrefs,
    updateGithubAccounts,
    updateToolPrefs,
    type Prefs,
    type SyncSummary,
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
  let selectedRepo = $state<RepoCard | null>(null);
  let repoDetail = $state<RepoDetail | null>(null);
  let loadingDetail = $state(false);
  let repoGithub = $state<RepoGithubActivity | null>(null);
  let loadingGithub = $state(false);
  let githubError = $state<string | null>(null);
  let remoteViewOpen = $state(false);
  let remoteOwner = $state("");
  let remoteRepos = $state<RemoteRepo[]>([]);
  let loadingRemote = $state(false);
  let remoteError = $state<string | null>(null);
  let cloningNames = $state<Record<string, boolean>>({});
  let settingsOpen = $state(false);
  let savingSettings = $state(false);
  let syncingNow = $state(false);
  let errorMessage = $state<string | null>(null);
  let activeFilter = $state<ShelfFilter>("all");
  let searchQuery = $state("");
  let unlistenProgress: UnlistenFn | null = null;
  let unlistenDaemon: UnlistenFn | null = null;

  let workspaces = $derived(prefs?.workspaces ?? []);
  let activeWorkspaceId = $derived(prefs?.active_workspace_id ?? null);
  let updatesCount = $derived(
    repos.filter((r) => (statuses[r.path]?.behind ?? 0) > 0).length,
  );
  let dirtyCount = $derived(
    repos.filter((r) => Boolean(statuses[r.path]?.dirty)).length,
  );

  function resetLibraryViewState() {
    repos = [];
    statuses = {};
    actions = {};
    selectedPaths = {};
    bulkRun = null;
    selectedRepo = null;
    repoDetail = null;
    repoGithub = null;
    githubError = null;
    remoteViewOpen = false;
    remoteRepos = [];
    remoteError = null;
    activeFilter = "all";
    searchQuery = "";
  }

  async function loadRemoteCatalog(ownerOverride?: string) {
    loadingRemote = true;
    remoteError = null;
    try {
      const res = await listRemoteRepos(ownerOverride);
      remoteOwner = res.owner;
      remoteRepos = res.repos;
    } catch (err) {
      remoteError = parseCommandError(err).message;
    } finally {
      loadingRemote = false;
    }
  }

  function openRemoteView() {
    selectedRepo = null;
    remoteViewOpen = true;
    if (remoteRepos.length === 0 && !loadingRemote) {
      void loadRemoteCatalog();
    }
  }

  async function handleCloneRemoteRepo(repo: RemoteRepo) {
    if (cloningNames[repo.name]) return;
    cloningNames = { ...cloningNames, [repo.name]: true };
    remoteError = null;
    try {
      await cloneRemoteRepo(repo.clone_url, repo.name);
      remoteRepos = remoteRepos.map((r) =>
        r.full_name === repo.full_name ? { ...r, already_cloned: true } : r,
      );
      await refreshLibrary();
    } catch (err) {
      remoteError = parseCommandError(err).message;
    } finally {
      cloningNames = { ...cloningNames, [repo.name]: false };
    }
  }

  async function loadRepoGithub(repoPath: string) {
    loadingGithub = true;
    githubError = null;
    try {
      const activity = await getRepoGithubActivity(repoPath);
      if (selectedRepo?.path !== repoPath) return;
      repoGithub = activity;
    } catch (err) {
      if (selectedRepo?.path !== repoPath) return;
      githubError = parseCommandError(err).message;
    } finally {
      if (selectedRepo?.path === repoPath) {
        loadingGithub = false;
      }
    }
  }

  async function openRepoDetail(repo: RepoCard) {
    selectedRepo = repo;
    repoDetail = null;
    repoGithub = null;
    githubError = null;
    loadingDetail = true;
    errorMessage = null;
    void loadRepoGithub(repo.path);
    try {
      const detail = await getRepoDetail(repo.path);
      if (selectedRepo?.path !== repo.path) return;
      repoDetail = detail;
    } catch (err) {
      if (selectedRepo?.path !== repo.path) return;
      errorMessage = parseCommandError(err).message;
    } finally {
      if (selectedRepo?.path === repo.path) {
        loadingDetail = false;
      }
    }
  }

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
      const updated = await getPrefs().catch(() => null);
      if (updated) {
        prefs = updated;
      } else {
        prefs = {
          version: prefs?.version ?? 1,
          root_path: result.root_path,
          active_workspace_id: result.root_path,
          workspaces: prefs?.workspaces ?? [],
          updated_at: new Date().toISOString(),
        };
      }
      resetLibraryViewState();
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

  async function handleAddWorkspace() {
    if (pickingFolder) return;
    pickingFolder = true;
    errorMessage = null;
    try {
      prefs = await addWorkspace({ pick: true });
      resetLibraryViewState();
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

  async function handleImportParentWorkspaces() {
    if (pickingFolder) return;
    pickingFolder = true;
    errorMessage = null;
    try {
      prefs = await importParentWorkspaces({ pick: true });
      resetLibraryViewState();
      if (prefs.root_path) {
        await refreshLibrary();
      }
    } catch (err) {
      const parsed = parseCommandError(err);
      if (parsed.code !== "cancelled") {
        errorMessage = parsed.message;
      }
    } finally {
      pickingFolder = false;
    }
  }

  async function handleSwitchWorkspace(id: string) {
    if (id === activeWorkspaceId) return;
    errorMessage = null;
    try {
      prefs = await switchWorkspace(id);
      resetLibraryViewState();
      await refreshLibrary();
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    }
  }

  async function handleSaveToolPrefs(settings: {
    preferredEditor: string | null;
    preferredTerminal: string | null;
    autoSyncEnabled: boolean;
    autoSyncIntervalMins: number;
    keepInTray: boolean;
    launchAgentEnabled: boolean;
    githubAccounts: string[];
  }) {
    savingSettings = true;
    errorMessage = null;
    try {
      await updateToolPrefs(
        settings.preferredEditor,
        settings.preferredTerminal,
      );
      await updateDaemonPrefs({
        autoSyncEnabled: settings.autoSyncEnabled,
        autoSyncIntervalMins: settings.autoSyncIntervalMins,
        keepInTray: settings.keepInTray,
        launchAgentEnabled: settings.launchAgentEnabled,
      });
      prefs = await updateGithubAccounts(settings.githubAccounts);
      settingsOpen = false;
      if (remoteViewOpen) {
        void loadRemoteCatalog();
      }
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    } finally {
      savingSettings = false;
    }
  }

  async function handleSyncNow() {
    if (syncingNow) return;
    syncingNow = true;
    errorMessage = null;
    try {
      await syncNow();
      prefs = await getPrefs().catch(() => prefs);
      if (repos.length > 0) {
        void loadStatuses(repos);
      }
    } catch (err) {
      errorMessage = parseCommandError(err).message;
    } finally {
      syncingNow = false;
    }
  }

  async function handleRemoveWorkspace(id: string) {
    errorMessage = null;
    try {
      prefs = await removeWorkspace(id);
      resetLibraryViewState();
      if (prefs.root_path) {
        await refreshLibrary();
      }
    } catch (err) {
      errorMessage = parseCommandError(err).message;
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
        if (selectedRepo?.path === repo.path) {
          void openRepoDetail(repo);
        }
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
    void listen<SyncSummary>("daemon://synced", () => {
      void getPrefs()
        .then((p) => {
          prefs = p;
        })
        .catch(() => {});
      if (repos.length > 0) {
        void loadStatuses(repos);
      }
    })
      .then((unlisten) => {
        unlistenDaemon = unlisten;
      })
      .catch(() => {});
  });

  onDestroy(() => {
    unlistenProgress?.();
    unlistenDaemon?.();
  });
</script>

<div class="app-frame">
  <aside class="sidebar" aria-label="Store navigation">
    <div class="brand">
      <div class="brand-icon" aria-hidden="true">
        <MyGitStoreLogo size={34} />
      </div>
      <div>
        <span class="brand-name">MyGitStore</span>
        <span class="brand-tag">Local Git Store</span>
      </div>
    </div>

    {#if prefs?.root_path}
      <div class="workspace-panel">
        <div class="workspace-header">
          <span class="workspace-heading">Profiles</span>
          <button
            type="button"
            class="workspace-add-btn"
            disabled={pickingFolder}
            onclick={handleAddWorkspace}
          >
            + Add
          </button>
        </div>

        <div class="workspace-list" role="list" aria-label="Workspace profiles">
          {#each workspaces as ws (ws.id)}
            <div
              class={ws.id === activeWorkspaceId
                ? "workspace-row workspace-row-active"
                : "workspace-row"}
              role="listitem"
            >
              <button
                type="button"
                class="workspace-switch-btn"
                onclick={() => handleSwitchWorkspace(ws.id)}
                title={ws.root_path}
              >
                <span class="workspace-dot" aria-hidden="true"></span>
                <span class="workspace-name">{ws.name}</span>
              </button>
              {#if workspaces.length > 1}
                <button
                  type="button"
                  class="workspace-remove-btn"
                  aria-label={`Remove ${ws.name}`}
                  onclick={() => handleRemoveWorkspace(ws.id)}
                >
                  ×
                </button>
              {/if}
            </div>
          {/each}
        </div>
      </div>

      <nav class="nav-list">
        <button
          type="button"
          class={!remoteViewOpen && activeFilter === "all"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => {
            remoteViewOpen = false;
            selectedRepo = null;
            activeFilter = "all";
          }}
        >
          <span>Discover</span>
          <span class="nav-count">{repos.length}</span>
        </button>
        <button
          type="button"
          class={!remoteViewOpen && activeFilter === "updates"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => {
            remoteViewOpen = false;
            selectedRepo = null;
            activeFilter = "updates";
          }}
        >
          <span>Updates</span>
          <span class="nav-count">{updatesCount}</span>
        </button>
        <button
          type="button"
          class={!remoteViewOpen && activeFilter === "dirty"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => {
            remoteViewOpen = false;
            selectedRepo = null;
            activeFilter = "dirty";
          }}
        >
          <span>Modified</span>
          <span class="nav-count">{dirtyCount}</span>
        </button>
        <button
          type="button"
          class={!remoteViewOpen && activeFilter === "local"
            ? "nav-item nav-item-active"
            : "nav-item"}
          onclick={() => {
            remoteViewOpen = false;
            selectedRepo = null;
            activeFilter = "local";
          }}
        >
          <span>Local Only</span>
        </button>
        <button
          type="button"
          class={remoteViewOpen ? "nav-item nav-item-active" : "nav-item"}
          onclick={openRemoteView}
        >
          <span>Available (GitHub)</span>
        </button>
      </nav>

      <div class="sidebar-footer">
        <p class="footer-label">Library Root</p>
        <p class="footer-path" title={prefs.root_path}>{prefs.root_path}</p>
        <div class="footer-actions">
          <button
            type="button"
            class="change-folder-btn"
            disabled={pickingFolder}
            onclick={handleChooseFolder}
          >
            {pickingFolder ? "Choosing…" : "Change folder"}
          </button>
          <button
            type="button"
            class="change-folder-btn"
            disabled={pickingFolder}
            onclick={handleImportParentWorkspaces}
          >
            Import profiles…
          </button>
          <button
            type="button"
            class="change-folder-btn"
            disabled={syncingNow}
            onclick={handleSyncNow}
          >
            {syncingNow ? "Syncing all…" : "Sync all now"}
          </button>
          <button
            type="button"
            class="change-folder-btn"
            onclick={() => (settingsOpen = true)}
          >
            Settings
          </button>
        </div>
        {#if prefs.last_sync_at}
          <p class="last-sync-note">
            Last sync: {new Date(prefs.last_sync_at).toLocaleTimeString()}
          </p>
        {/if}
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
      <p class="loading-state">Loading MyGitStore…</p>
    {:else if !prefs?.root_path}
      <EmptyState
        onChooseFolder={handleChooseFolder}
        onImportParent={handleImportParentWorkspaces}
        busy={pickingFolder}
      />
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
    {:else if remoteViewOpen}
      <RemoteReposView
        owner={remoteOwner}
        accounts={prefs?.github_accounts ?? []}
        repos={remoteRepos}
        loading={loadingRemote}
        error={remoteError}
        {cloningNames}
        onLoad={(nextOwner) => loadRemoteCatalog(nextOwner)}
        onClone={handleCloneRemoteRepo}
        onOpenSettings={() => (settingsOpen = true)}
      />
    {:else if selectedRepo}
      <RepoDetailView
        repo={selectedRepo}
        detail={repoDetail}
        loading={loadingDetail}
        githubActivity={repoGithub}
        {loadingGithub}
        {githubError}
        action={actions[selectedRepo.path] ?? null}
        onBack={() => {
          selectedRepo = null;
          repoDetail = null;
          repoGithub = null;
          githubError = null;
        }}
        onRefresh={() => selectedRepo && openRepoDetail(selectedRepo)}
        onAction={handleAction}
        onOpenEditor={handleOpenEditor}
        onOpenTerminal={handleOpenTerminal}
        onOpenFolder={handleOpenFolder}
      />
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
        onSelectRepo={openRepoDetail}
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

  {#if settingsOpen}
    <SettingsModal
      preferredEditor={prefs?.preferred_editor ?? null}
      preferredTerminal={prefs?.preferred_terminal ?? null}
      autoSyncEnabled={prefs?.auto_sync_enabled ?? true}
      autoSyncIntervalMins={prefs?.auto_sync_interval_mins ?? 15}
      keepInTray={prefs?.keep_in_tray ?? true}
      launchAgentEnabled={prefs?.launch_agent_enabled ?? false}
      githubAccounts={prefs?.github_accounts ?? []}
      saving={savingSettings}
      onSave={handleSaveToolPrefs}
      onClose={() => (settingsOpen = false)}
    />
  {/if}
</div>

<style>
  .app-frame {
    height: 100vh;
    overflow: hidden;
    display: grid;
    grid-template-columns: 230px minmax(0, 1fr);
  }

  .sidebar {
    height: 100vh;
    overflow-y: auto;
    background: var(--sidebar-bg);
    border-right: 1px solid var(--border);
    padding: 1.1rem 0.9rem;
    display: flex;
    flex-direction: column;
    gap: 1.15rem;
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
    display: grid;
    place-items: center;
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

  .workspace-panel {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .workspace-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 0.4rem;
  }

  .workspace-heading {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted);
  }

  .workspace-add-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.1rem 0.3rem;
    border-radius: 6px;
  }

  .workspace-add-btn:hover:not(:disabled) {
    background: var(--accent-soft);
  }

  .workspace-list {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .workspace-row {
    display: flex;
    align-items: center;
    border-radius: 10px;
    transition: background 0.12s ease;
  }

  .workspace-row:hover {
    background: var(--border);
  }

  .workspace-row-active {
    background: var(--accent-soft);
  }

  .workspace-switch-btn {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text);
    padding: 0.45rem 0.65rem;
    font-size: 0.86rem;
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    cursor: pointer;
    text-align: left;
  }

  .workspace-row-active .workspace-switch-btn {
    color: var(--accent);
    font-weight: 650;
  }

  .workspace-dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--muted);
    opacity: 0.45;
    flex-shrink: 0;
  }

  .workspace-row-active .workspace-dot {
    background: var(--accent);
    opacity: 1;
  }

  .workspace-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .workspace-remove-btn {
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 0.95rem;
    padding: 0.2rem 0.45rem;
    cursor: pointer;
    border-radius: 6px;
  }

  .workspace-remove-btn:hover {
    color: var(--danger-text);
  }

  .footer-actions {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .last-sync-note {
    margin: 0.55rem 0 0;
    font-size: 0.72rem;
    color: var(--muted);
    text-align: center;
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
    padding: 0.75rem;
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
    height: 100vh;
    overflow-y: auto;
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
      height: auto;
      overflow: visible;
      grid-template-columns: 1fr;
    }

    .sidebar {
      height: auto;
      border-right: none;
      border-bottom: 1px solid var(--border);
    }

    .content {
      height: auto;
      overflow-y: visible;
    }
  }
</style>
