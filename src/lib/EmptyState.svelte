<script lang="ts">
  interface Props {
    onChooseFolder?: () => void;
    busy?: boolean;
    statusMessage?: string | null;
  }

  let { onChooseFolder, busy = false, statusMessage = null }: Props = $props();
</script>

<section class="empty-state" aria-labelledby="onboarding-title">
  <div class="icon-badge" aria-hidden="true">
    <svg
      width="32"
      height="32"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path
        d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"
      />
    </svg>
  </div>

  <h2 id="onboarding-title">Choose your library folder</h2>
  <p class="subtitle">
    Point MyPlaystore to the directory where your local git repositories live
    (for example, <code>Documents/Github</code>) to browse and update them like
    a store shelf.
  </p>

  <button
    type="button"
    class="primary-btn"
    disabled={busy}
    onclick={onChooseFolder}
  >
    {busy ? "Choosing folder…" : "Choose folder"}
  </button>

  {#if statusMessage}
    <p class="status-note" role="status">{statusMessage}</p>
  {/if}
</section>

<style>
  .empty-state {
    max-width: 480px;
    margin: 4rem auto;
    padding: 2.5rem 2rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    text-align: center;
  }

  .icon-badge {
    width: 56px;
    height: 56px;
    margin: 0 auto 1.25rem;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
  }

  h2 {
    margin: 0 0 0.65rem;
    font-size: 1.35rem;
    font-weight: 650;
  }

  .subtitle {
    margin: 0 0 1.5rem;
    color: var(--muted);
    font-size: 0.95rem;
  }

  code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas,
      monospace;
    font-size: 0.88em;
    padding: 0.1rem 0.35rem;
    border-radius: 4px;
    background: color-mix(in srgb, var(--muted) 14%, transparent);
  }

  .primary-btn {
    appearance: none;
    border: none;
    border-radius: 8px;
    padding: 0.65rem 1.25rem;
    font-size: 0.95rem;
    font-weight: 600;
    cursor: pointer;
    background: var(--accent);
    color: var(--accent-text);
  }

  .primary-btn:hover {
    background: var(--accent-hover);
  }

  .status-note {
    margin: 1rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
  }
</style>
