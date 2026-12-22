<script lang="ts">
  import { onMount } from "svelte";
  import EmptyState from "./lib/EmptyState.svelte";
  import { getPrefs, type Prefs } from "./lib/prefs";

  let prefs = $state<Prefs | null>(null);
  let loading = $state(true);
  let startupError = $state<string | null>(null);
  let pickerNotice = $state<string | null>(null);

  async function loadInitialPrefs() {
    loading = true;
    startupError = null;
    try {
      prefs = await getPrefs();
    } catch (err) {
      startupError =
        err instanceof Error
          ? err.message
          : "Unable to load MyPlaystore preferences.";
    } finally {
      loading = false;
    }
  }

  function handleChooseFolder() {
    pickerNotice =
      "Folder selection will be enabled in the next step (US-2).";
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
  </header>

  <main class="content">
    {#if startupError}
      <div class="error-banner" role="alert">
        <strong>Could not start library view:</strong>
        <span>{startupError}</span>
        <button type="button" class="retry-btn" onclick={loadInitialPrefs}>
          Retry
        </button>
      </div>
    {:else if loading}
      <p class="loading-state">Loading MyPlaystore…</p>
    {:else if !prefs?.root_path}
      <EmptyState
        onChooseFolder={handleChooseFolder}
        statusMessage={pickerNotice}
      />
    {:else}
      <section class="library-placeholder">
        <h2>Library root configured</h2>
        <p class="root-path"><code>{prefs.root_path}</code></p>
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
    margin: 2rem auto;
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
  }
</style>
