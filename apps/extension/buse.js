// What the menu and the popup share: which files are models, and how they reach Buse.

const HOST = "io.github.syancode.buse";
export const EXTENSIONS = ["stl", "3mf", "step", "stp", "obj"];

const ERRORS = {
  not_found: "errorNotFound",
  format: "errorFormat",
  already_sliced: "errorSliced",
  too_big: "errorTooBig",
  unreadable: "errorUnreadable",
  empty: "errorEmpty",
  closed: "errorClosed",
};

function siteOf(url) {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return null;
  }
}

/** Opens a downloaded file in Buse. Returns the sentence that says what went wrong, or null. */
export async function openInBuse(path, page) {
  const source = page ? { site: siteOf(page), url: page } : {};
  let answer;
  try {
    answer = await chrome.runtime.sendNativeMessage(HOST, { path, source });
  } catch {
    // The browser does not know the program: Buse is missing, or was not allowed in its settings.
    return chrome.i18n.getMessage("errorNotLinked");
  }
  if (answer?.opened) return null;
  return chrome.i18n.getMessage(ERRORS[answer?.error] ?? "errorOther");
}

/** Remembers a problem until the popup shows it. */
export async function report(problem) {
  await chrome.storage.session.set({ problem });
  await chrome.action.setBadgeText({ text: problem ? "!" : "" });
}
