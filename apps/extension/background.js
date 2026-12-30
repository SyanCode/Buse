// Adds "Open in Buse" to the right click on a link to a 3D file. Pages are neither read nor changed.

import { EXTENSIONS, openInBuse, report } from "./buse.js";

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "open",
    title: chrome.i18n.getMessage("open"),
    contexts: ["link"],
    targetUrlPatterns: EXTENSIONS.flatMap((extension) =>
      [extension, extension.toUpperCase()].flatMap((end) => [
        `*://*/*.${end}`,
        `*://*/*.${end}?*`,
      ]),
    ),
  });
});

chrome.contextMenus.onClicked.addListener(async ({ linkUrl, pageUrl }) => {
  try {
    // An ordinary download: if the site asks for an account, it fails like any other.
    const id = await chrome.downloads.download({ url: linkUrl });
    // The worker can be stopped before the end, so what it waits for is stored.
    await chrome.storage.session.set({ [`download-${id}`]: pageUrl ?? "" });
    const [item] = await chrome.downloads.search({ id });
    if (item?.state !== "in_progress") await finish(id);
  } catch {
    await report(chrome.i18n.getMessage("errorDownload"));
  }
});

chrome.downloads.onChanged.addListener(({ id, state }) => {
  if (state && state.current !== "in_progress") return finish(id);
});

// The end of a short download is noticed twice, at the same moment.
const finishing = new Set();

/** Runs once for each download asked from the menu, and never for the others. */
async function finish(id) {
  if (finishing.has(id)) return;
  finishing.add(id);
  await open(id);
  finishing.delete(id);
}

async function open(id) {
  const key = `download-${id}`;
  const { [key]: page } = await chrome.storage.session.get(key);
  if (page === undefined) return;
  await chrome.storage.session.remove(key);
  const [item] = await chrome.downloads.search({ id });
  await report(
    item?.state === "complete"
      ? await openInBuse(item.filename, page)
      : chrome.i18n.getMessage("errorDownload"),
  );
}
