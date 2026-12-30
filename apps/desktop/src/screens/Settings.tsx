import { useState } from "react";
import type { Catalogue } from "../bridge";
import { useBuse } from "../store";
import { useSpeech } from "../text";
import { IconButton } from "../ui";

type Setting = Catalogue["settings"][number];

const plain = (key: string) => {
  const words = key.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};

const simplify = (text: string) =>
  text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

function Row({ setting }: { setting: Setting }) {
  const { view, catalogue, act } = useBuse();
  const { t } = useSpeech();
  const { key, kind } = setting;
  const change = view.plate.changes.find((change) => change.key === key);
  const usual = catalogue.qualities[view.plate.quality][key] ?? "";
  const value = change?.value ?? usual;
  const [draft, setDraft] = useState<string | null>(null);
  const name = t.settings.names[key] ?? plain(key);
  const say = (value: string) => {
    if (kind.type === "switch") return value === "1" ? t.yes : t.no;
    return t.settings.values[value] ?? value;
  };
  const save = (value: string) => {
    setDraft(null);
    const wanted = value.trim().replace(",", ".");
    const full = kind.type === "percent" && !wanted.endsWith("%") ? `${wanted}%` : wanted;
    if (full === (change?.value ?? usual)) return;
    void act({ do: "setSetting", key, value: full === usual ? null : full });
  };
  const unit = kind.type === "percent" ? "%" : "";
  return (
    <div className={`setting${change ? " changed" : ""}`}>
      <label htmlFor={`setting-${key}`}>
        {name}
        {change && (
          <small>
            {change.origin === "file" ? t.settings.fromFile : t.settings.byHand},{" "}
            {t.settings.usually(say(usual))}
          </small>
        )}
      </label>
      {kind.type === "switch" ? (
        <input
          id={`setting-${key}`}
          type="checkbox"
          checked={value === "1"}
          onChange={(event) => save(event.target.checked ? "1" : "0")}
        />
      ) : kind.type === "choice" ? (
        <select
          id={`setting-${key}`}
          value={value}
          onChange={(event) => save(event.target.value)}
        >
          {kind.values.map((value) => (
            <option key={value} value={value}>
              {say(value)}
            </option>
          ))}
        </select>
      ) : (
        <span className="amount">
          <input
            id={`setting-${key}`}
            type="text"
            inputMode="decimal"
            autoComplete="off"
            value={draft ?? value.replace("%", "")}
            onChange={(event) => setDraft(event.target.value)}
            onBlur={() => draft !== null && save(draft)}
            onKeyDown={(event) => event.key === "Enter" && draft !== null && save(draft)}
          />
          {unit}
        </span>
      )}
      {change ? (
        <IconButton
          icon="undo"
          label={`${t.settings.undo}, ${name}`}
          onClick={() => act({ do: "setSetting", key, value: null })}
        />
      ) : (
        <span />
      )}
    </div>
  );
}

export function AllSettings() {
  const { view, catalogue } = useBuse();
  const { t } = useSpeech();
  const [search, setSearch] = useState("");
  const wanted = simplify(search.trim());
  const matches = catalogue.settings.filter(({ key }) =>
    simplify(`${t.settings.names[key] ?? ""} ${key} ${plain(key)}`).includes(wanted),
  );
  const changed = matches.filter(({ key }) => view.plate.changes.some((it) => it.key === key));
  const rest = matches.filter((setting) => !changed.includes(setting));
  const rows = (settings: Setting[]) => settings.map((it) => <Row key={it.key} setting={it} />);
  const [common, others] = [rest.filter((it) => it.common), rest.filter((it) => !it.common)];
  return (
    <div className="stack">
      <input
        type="search"
        value={search}
        placeholder={t.settings.search}
        aria-label={t.settings.search}
        onChange={(event) => setSearch(event.target.value)}
      />
      {!matches.length && <p>{t.settings.nothing}</p>}
      {changed.length > 0 && (
        <section>
          <h3>{t.settings.changed}</h3>
          {rows(changed)}
        </section>
      )}
      {common.length > 0 && (
        <section>
          <h3>{t.settings.common}</h3>
          {rows(common)}
        </section>
      )}
      {others.length > 0 && (
        <details open={wanted !== ""}>
          <summary>{t.settings.others}</summary>
          {rows(others)}
        </details>
      )}
    </div>
  );
}
