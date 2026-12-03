// OpenStage Studio's demo mode, for its tutorial videos (app/src-tauri/src/demo.rs). Off unless the window was started with
// Studio's flags, which make the shell set the page global __OPENSTAGE_DEMO_HOOK__ before this page runs. Then Studio's hook
// (demohook/, a copy made by tools/demo-hook-sync.mjs) lets Studio's player press and type in the window, open a demo stage by
// name and put the window back to a known state, and every control is given a stable name (demonames.js).

import { startDemoHook } from "./demohook/demo-hook.js";
import { keepControlsNamed } from "./demonames.js";

export function inDemoMode() {
  return "__OPENSTAGE_DEMO_HOOK__" in window;
}

/** The page's clipboard is the program's own in demo mode: a take never reads or replaces the person's. */
function ownClipboard() {
  let copied = "";
  try {
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: {
        writeText: (text) => { copied = String(text); return Promise.resolve(); },
        readText: async () => (await window.__TAURI__.core.invoke("demo_copied")) || copied,
      },
    });
  } catch (_) {
    // The window keeps the system's clipboard.
  }
}

async function closeEverything() {
  const dom = await import("./dom.js");
  for (let i = 0; i < 10 && dom.topDialog(); i++) dom.closeTopDialog();
  document.querySelector(".palette")?.remove();
  document.querySelectorAll(".menubar .menu").forEach((m) => m.remove());
  document.querySelectorAll(".menubar [aria-expanded=true]").forEach((t) => t.setAttribute("aria-expanded", "false"));
  document.querySelectorAll(".toasts > *").forEach((t) => t.remove());
  document.activeElement?.blur?.();
}

/** Start the hook, in demo mode only. */
export function startDemo() {
  if (!inDemoMode()) return;
  keepControlsNamed(document);
  ownClipboard();
  startDemoHook({
    program: "Prism Reference Manager",
    loadDemo: async (name) => {
      const app = await import("./app.js");
      const { call } = await import("./api.js");
      await closeEverything();
      try { localStorage.clear(); } catch (_) {}
      const stage = await window.__TAURI__.core.invoke("demo_load", { name });
      if (stage.library) {
        await call("library.open", { path: stage.library });
        // The PDFs' text is read now, before the take starts, so no background job shows during it.
        const list = await call("files.unindexed");
        if (list.length) {
          const { indexAll } = await import("./views/reader.js");
          await indexAll(null, { list });
        }
      }
      // Each page as it first opens: no search, no choice, the first tab (the pages keep these while the program runs).
      for (const v of ["library", "cite", "notes", "reader"]) (await import(`./views/${v}.js`)).demoReset?.();
      app.S.project = null;
      app.S.manuscriptId = "";
      app.S.jobs = [];
      await app.refresh();
      app.go(stage.library ? stage.view || "projects" : "welcome", stage.params || {});
      await new Promise((r) => setTimeout(r, 120));
      await closeEverything();
    },
    reset: closeEverything,
    busy: () => {
      try {
        return !!document.querySelector(".statusbar button[title^='Background jobs: pause']");
      } catch (_) {
        return false;
      }
    },
  });
}
