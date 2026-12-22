<script lang="ts">
  import { onMount } from "svelte";
  import EmptyState from "./lib/EmptyState.svelte";
  import {
    getPrefs,
    parseCommandError,
    setRootPath,
    type Prefs,
  } from "./lib/prefs";

  let prefs = $state<Prefs | null>(null);
  let loading = $state(true);
  let pickingFolder = $state(false);
  let errorMessage = $state<string | null>(null);

  async function loadInitialPrefs() {
    loading = true;
    errorMessage = null;
    try {
      prefs = await getPrefs();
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
    } catch (err) {
      const parsed = parseCommandError(err);
      if (parsed.code !== "cancelled") {
        errorMessage = parsed.message;
      }
    } finally {
      pickingFolder = false;
    }
  }

  onMount(() => {
    void loadInitialPrefs();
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
      <EmptyState
        onChooseFolder={handleChooseFolder}
        busy={pickingFolder}
      />
    {:else}
      <section class="library-placeholder" aria-labelledby="library-root-heading">
        <h2 id="library-root-heading">Library root configured</h2>
        <p class="root-path"><code>{prefs.root_path}</code></p>
        <p class="empty-library-note">
          No repositories scanned yet. Repository cards will appear here once
          library scanning is enabled (US-3).
        </p>
      </section>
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

  .library-placeholder {
    max-width: 640px;
    margin: 2rem auto;
    padding: 1.5rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  .root-path {
    color: var(--muted);
    word-break: break-all;
  }

  .empty-library-note {
    margin: 0.75rem 0 0;
    color: var(--muted);
    font-size: 0.9rem;
  }
</style>
