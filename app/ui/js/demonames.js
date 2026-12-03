// Demo mode only (OpenStage Studio's tutorial videos, ui/js/demo.js): gives the window's controls the stable names Studio's
// scripts find them by, so no control has to be named by hand. The same idea as PrismQDA's demo branch (app/ui/src/demonames.ts),
// fitted to this program, whose dialogs and fields get ids made up as they open (so ids cannot name them):
//
// * a control is named by where it is and by the words the code gives it: `menu.file` and `menu.file.new-library` (the menu bar),
//   `nav.library` (the navigation), `status.undo-...` (the status bar), `dialog.new-library.create-library` (a window, by its
//   title), `palette.*`, `toast.*`, and on a page the page's name: `library.add-source`, `settings.appearance`;
// * the words are the control's accessible name as the code sets it: aria-label, its label, its own text, its title, its
//   placeholder; made plain (`Import a bibliographic file…` is `import-a-bibliographic-file`);
// * an element id the code chose (one with a hyphen, such as `ctx-project`) is used as it is;
// * two controls with the same name on screen: the second and later get `.2`, `.3`, in the order they are on the page;
// * a window is named `<its name>.window`, the page `main.page`, and an area that scrolls on its own `<where>.<class>.scroll`.
//
// The names follow the program's words, so they hold for the build the videos are made with; a reworded control gets a new name.
// A name set by hand (`data-demo-id` in the code) is kept.

const CONTROLS =
  "button, input, select, textarea, a[href], summary, [role=button], [role=tab], [role=checkbox], [role=radio], [role=switch], [role=slider], [role=option], [role=menuitem], [role=treeitem], [role=row], [role=gridcell], [role=link], [contenteditable=true], [tabindex]:not([tabindex='-1'])";
const MADE = "data-demo-named";

export function plain(words) {
  const s = String(words || "")
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/&/g, " and ")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  if (s.length <= 40) return s;
  const cut = s.slice(0, 40);
  const at = cut.lastIndexOf("-");
  return at > 20 ? cut.slice(0, at) : cut;
}

function chosenId(id) {
  return !!id && /[-_]/.test(id) && !/^(m|p|f|pal|ap)[a-z0-9]{6,}$/.test(id) && !/^(abs|chg)-/.test(id);
}

function textOf(el) {
  return (el.textContent || "").replace(/\s+/g, " ").trim();
}

/** The words that name a control, as the code gives them. */
export function wordsOf(el) {
  const aria = el.getAttribute("aria-label");
  if (aria) return aria;
  const by = el.getAttribute("aria-labelledby");
  if (by) {
    const t = by.split(/\s+/).map((id) => document.getElementById(id)).filter(Boolean).map(textOf).join(" ");
    if (t) return t;
  }
  if (el.labels && el.labels.length) {
    const t = textOf(el.labels[0]).replace(textOf(el), "").trim();
    if (t) return t;
  }
  if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement)) {
    // A menu item's own words, without the key shown beside it.
    // innerText keeps the cells of a row and a count beside a name apart ("All sources 28", not "All sources28").
    const own = (e) => (typeof e.innerText === "string" && e.innerText.trim() ? e.innerText.replace(/\s+/g, " ").trim() : textOf(e));
    const main = el.getAttribute("role") === "menuitem" && el.firstElementChild ? own(el.firstElementChild) : own(el);
    if (main) return main;
  }
  return el.getAttribute("title") || el.getAttribute("placeholder") || el.getAttribute("name") || (el instanceof HTMLInputElement ? el.type : "") || el.tagName.toLowerCase();
}

function dialogName(dlg) {
  const by = dlg.getAttribute("aria-labelledby");
  const title = by ? document.getElementById(by.split(/\s+/)[0]) : null;
  return plain(title ? textOf(title) : dlg.getAttribute("aria-label") || "window") || "window";
}

/** Where a control is: the first part of its name. */
function whereOf(el) {
  const menu = el.closest(".menu");
  if (menu) return "menu." + plain(menu.getAttribute("aria-label"));
  if (el.closest(".menubar")) return "menu";
  if (el.closest(".palette")) return "palette";
  if (el.closest(".toasts")) return "toast";
  const dlg = el.closest("[role=dialog], [role=alertdialog], dialog");
  if (dlg) return "dialog." + dialogName(dlg);
  if (el.closest("nav.nav")) return "nav";
  if (el.closest(".contextbar")) return "context";
  if (el.closest("footer.statusbar")) return "status";
  const view = el.closest("[id^=view-]");
  if (view) return view.id.slice(5);
  return "page";
}

function nameOf(el) {
  if (chosenId(el.id)) return el.id;
  const where = whereOf(el);
  return where + "." + (plain(wordsOf(el)) || el.tagName.toLowerCase());
}

function give(el, name, used) {
  if (used.has(name)) {
    let n = 2;
    while (used.has(`${name}.${n}`)) n++;
    name = `${name}.${n}`;
  }
  used.add(name);
  if (el.dataset.demoId !== name) el.dataset.demoId = name;
  el.setAttribute(MADE, "");
}

/** Names every control on the page now. Names made here are made again each time, so a list that changes is named afresh. */
export function nameControls(doc) {
  const used = new Set();
  const all = Array.from(doc.querySelectorAll(CONTROLS));
  for (const el of all) if (el.dataset.demoId && !el.hasAttribute(MADE)) used.add(el.dataset.demoId);
  for (const el of all) {
    if (el.dataset.demoId && !el.hasAttribute(MADE)) continue;
    give(el, nameOf(el), used);
  }
  const main = doc.querySelector("main#main");
  if (main && (!main.dataset.demoId || main.hasAttribute(MADE))) give(main, "main.page", used);
  for (const dlg of Array.from(doc.querySelectorAll("[role=dialog], [role=alertdialog], dialog"))) {
    if (dlg.dataset.demoId && !dlg.hasAttribute(MADE)) continue;
    give(dlg, (dlg.classList.contains("palette") ? "palette" : "dialog." + dialogName(dlg)) + ".window", used);
  }
  // An area that scrolls on its own (a list of sources, a PDF, a long window's content) while its content is longer than it.
  const view = doc.defaultView;
  for (const area of Array.from(doc.querySelectorAll("div[class], section[class], ul[class], table[class]"))) {
    if (area.dataset.demoId && !area.hasAttribute(MADE)) continue;
    if (area.hasAttribute(MADE) && area.dataset.demoId?.endsWith(".scroll")) { used.add(area.dataset.demoId); continue; }
    if (!view || area.scrollHeight <= area.clientHeight + 1) continue;
    const overflow = view.getComputedStyle(area).overflowY;
    if (overflow !== "auto" && overflow !== "scroll") continue;
    give(area, `${whereOf(area)}.${plain(area.classList[0]) || "area"}.scroll`, used);
  }
}

/** Keeps the names up to date as the window draws: after every change to the page, once that change is done. */
export function keepControlsNamed(doc) {
  let queued = false;
  const observer = new MutationObserver(() => {
    if (!queued) {
      queued = true;
      queueMicrotask(run);
    }
  });
  function run() {
    queued = false;
    observer.disconnect();
    nameControls(doc);
    observer.observe(doc.documentElement, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["id", "role", "tabindex", "aria-label", "aria-labelledby"] });
  }
  if (doc.readyState === "loading") doc.addEventListener("DOMContentLoaded", run, { once: true });
  else run();
}
