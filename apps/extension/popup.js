// The last 3D files of the browser's own downloads, to open them in Buse.

import { EXTENSIONS, openInBuse, report } from "./buse.js";

const text = (name) => chrome.i18n.getMessage(name);
const problem = document.getElementById("problem");

function show(sentence) {
  problem.hidden = !sentence;
  problem.textContent = sentence ?? "";
}

function row(item) {
  const name = item.filename.split(/[\\/]/).pop();
  const button = document.createElement("button");
  button.textContent = text("openShort");
  button.setAttribute("aria-label", `${text("open")}, ${name}`);
  button.addEventListener("click", async () => {
    button.disabled = true;
    const sentence = await openInBuse(item.filename, item.referrer);
    button.disabled = false;
    show(sentence);
    if (!sentence) window.close();
  });
  const label = document.createElement("span");
  label.textContent = name;
  const line = document.createElement("li");
  line.append(label, button);
  return line;
}

document.documentElement.lang = chrome.i18n.getUILanguage();
document.getElementById("title").textContent = text("recent");
document.getElementById("help").textContent = text("help");

const stored = await chrome.storage.session.get("problem");
show(stored.problem);
await report(null);

const recent = await chrome.downloads.search({
  filenameRegex: `\\.(${EXTENSIONS.join("|")})$`,
  state: "complete",
  orderBy: ["-startTime"],
  limit: 20,
});
const files = recent.filter((item) => item.exists).slice(0, 5);
const list = document.getElementById("files");
list.append(...files.map(row));
if (!files.length) {
  const nothing = document.createElement("li");
  nothing.textContent = text("nothing");
  list.append(nothing);
}
