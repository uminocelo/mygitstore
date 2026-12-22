<script lang="ts">
  interface Props {
    onChooseFolder?: () => void;
    busy?: boolean;
    statusMessage?: string | null;
  }

  let { onChooseFolder, busy = false, statusMessage = null }: Props = $props();
</script>

<section class="empty-state" aria-labelledby="onboarding-title">
  <div class="store-emblem" aria-hidden="true">
    <svg
      width="36"
      height="36"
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

  <p class="eyebrow">Welcome to MyPlaystore</p>
  <h2 id="onboarding-title">Choose your library folder</h2>
  <p class="subtitle">
    Point MyPlaystore to the directory where your local git repositories live
    (such as <code>Documents/Github</code>) to browse, check updates, and sync
    them from one App Store–style shelf.
  </p>

  <button
    type="button"
    class="primary-pill"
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
    max-width: 520px;
    margin: 4.5rem auto;
    padding: 3rem 2.5rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 22px;
    box-shadow: var(--shadow-card);
    text-align: center;
  }

  .store-emblem {
    width: 72px;
    height: 72px;
    margin: 0 auto 1.35rem;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, #0a84ff, #5e5ce6);
    color: #ffffff;
    box-shadow: 0 10px 24px rgba(10, 132, 255, 0.28);
  }

  .eyebrow {
    margin: 0 0 0.35rem;
    font-size: 0.78rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--accent);
  }

  h2 {
    margin: 0 0 0.7rem;
    font-size: 1.55rem;
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .subtitle {
    margin: 0 0 1.75rem;
    color: var(--muted);
    font-size: 0.96rem;
  }

  code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas,
      monospace;
    font-size: 0.88em;
    padding: 0.12rem 0.4rem;
    border-radius: 6px;
    background: var(--pill-bg);
  }

  .primary-pill {
    appearance: none;
    border: none;
    border-radius: 999px;
    padding: 0.72rem 1.6rem;
    font-size: 0.95rem;
    font-weight: 600;
    cursor: pointer;
    background: var(--accent);
    color: var(--accent-text);
    transition: background 0.15s ease, transform 0.12s ease;
  }

  .primary-pill:hover:not(:disabled) {
    background: var(--accent-hover);
    transform: translateY(-1px);
  }

  .primary-pill:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .status-note {
    margin: 1rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
  }
</style>
