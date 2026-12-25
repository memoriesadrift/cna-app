// Registers the service worker of a production build (`vite.config.ts`) and
// reports new versions. A new version is never applied, and the page never
// reloaded, unless the player asks: it may be in the middle of a game.
import { mount, unmount } from "svelte";
import UpdatePrompt from "./UpdatePrompt.svelte";

export function registerServiceWorker(): void {
  if (!import.meta.env.PROD || !("serviceWorker" in navigator)) return;

  let prompt: ReturnType<typeof mount> | undefined;

  function offer(registration: ServiceWorkerRegistration) {
    prompt ??= mount(UpdatePrompt, {
      target: document.body,
      props: {
        onreload: () => apply(registration),
        onlater: () => {
          if (prompt) void unmount(prompt);
          prompt = undefined;
        },
      },
    });
  }

  /** Activates the waiting version, then reloads this tab only. */
  function apply(registration: ServiceWorkerRegistration) {
    const waiting = registration.waiting;
    // Nothing waiting: another tab has already activated it.
    if (!waiting) return location.reload();
    waiting.addEventListener("statechange", () => {
      if (waiting.state === "activated") location.reload();
    });
    waiting.postMessage({ type: "SKIP_WAITING" });
  }

  async function register() {
    const registration = await navigator.serviceWorker.register(`${import.meta.env.BASE_URL}sw.js`);
    // A new version is one installed while an older one is active; the first install is not.
    if (registration.waiting && registration.active) offer(registration);
    const watch = (worker: ServiceWorker | null) => {
      worker?.addEventListener("statechange", () => {
        if (worker.state === "installed" && registration.active && registration.active !== worker) offer(registration);
      });
    };
    watch(registration.installing);
    registration.addEventListener("updatefound", () => watch(registration.installing));
    // An installed app can stay open for days: look again when it comes back to the front.
    document.addEventListener("visibilitychange", () => {
      // Offline, the check fails and the installed version carries on.
      if (document.visibilityState === "visible") registration.update().catch(() => {});
    });
  }

  // After `load`, so precaching does not compete with the first visit's own WASM fetch.
  const start = () => void register().catch((e: unknown) => console.warn("Offline support is unavailable:", e));
  if (document.readyState === "complete") start();
  else window.addEventListener("load", start, { once: true });
}
