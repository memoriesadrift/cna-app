<script lang="ts">
  // Shown when a new version of the app has been downloaded (`pwa.ts`).
  let { onreload, onlater }: { onreload: () => void; onlater: () => void } = $props();
</script>

<div class="update" role="status" data-testid="update-prompt">
  <p>
    A new version is ready. Reloading returns you to the start screen, where Continue resumes the autosave. If the
    rules data has changed, a game saved with the old version may not load.
  </p>
  <button type="button" data-testid="update-reload" onclick={onreload}>Reload now</button>
  <button type="button" data-testid="update-later" onclick={onlater}>Later</button>
</div>

<style>
  .update {
    position: fixed;
    left: 0.8rem;
    bottom: 0.8rem;
    z-index: 200;
    max-width: min(26rem, calc(100vw - 1.6rem));
    box-sizing: border-box;
    padding: 0.6rem 0.8rem;
    background: #f4f0e6;
    color: #1b1b1b;
    border: 1px solid #b9b2a2;
    border-radius: 6px;
    box-shadow: 0 4px 16px rgba(31, 42, 51, 0.25);
    font: 14px/1.35 system-ui, sans-serif;
  }
  p {
    margin: 0 0 0.5rem;
  }
  button {
    font: inherit;
    padding: 0.3rem 0.8rem;
    margin-right: 0.4rem;
    background: #1f2a33;
    color: #f2efe6;
    border: 1px solid #0f161c;
    border-radius: 4px;
    cursor: pointer;
  }
</style>
