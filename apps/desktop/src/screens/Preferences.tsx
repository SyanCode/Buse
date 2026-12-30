import { useEffect, useState } from "react";
import { getLinks, linkBrowser, openLink, type Preferences as Values } from "../bridge";
import { clock, day } from "../format";
import { useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, CopyButton, Notice, Select, Switch } from "../ui";

const REPOSITORY = "https://github.com/SyanCode/Buse";

export function Preferences() {
  const { view, catalogue, act, attempt, open } = useBuse();
  const { t, language } = useSpeech();
  const { preferences, printer, engine, calls } = view;
  const [links, setLinks] = useState<Awaited<ReturnType<typeof getLinks>> | null>(null);
  const [newest, setNewest] = useState<string | null | undefined>(undefined);
  const set = (change: Partial<Values>) =>
    act({ do: "setPreferences", preferences: { ...preferences, ...change } });
  useEffect(() => {
    void attempt(getLinks()).then((links) => links && setLinks(links));
  }, []);
  const link = async (on: boolean) => {
    await attempt(linkBrowser(on));
    const now = await attempt(getLinks());
    if (now) setLinks(now);
  };
  const config =
    links?.assistant &&
    JSON.stringify({ mcpServers: { buse: { command: links.assistant } } }, null, 2);
  return (
    <div className="stack preferences">
      <section className="two">
        <Select
          label={t.prefs.language}
          value={preferences.language ?? "system"}
          options={[
            ["system", t.prefs.system],
            ["fr", "Français"],
            ["en", "English"],
          ]}
          onChange={(value) => set({ language: value === "system" ? null : value })}
        />
        <Select
          label={t.prefs.theme}
          value={preferences.theme ?? "system"}
          options={[
            ["system", t.prefs.themeSystem],
            ["light", t.prefs.light],
            ["dark", t.prefs.dark],
          ]}
          onChange={(value) => set({ theme: value === "system" ? null : value })}
        />
      </section>
      <section>
        <h3>{t.prefs.printer}</h3>
        <div className="row between">
          <span>
            {printer
              ? `${printer.simulated ? t.simulated : printer.serial}, ${t.printer.link[printer.link].toLowerCase()}`
              : t.printer.none}
          </span>
          <Button onClick={() => open({ name: "connect" })}>{t.spools.change}</Button>
        </div>
      </section>
      <section>
        <h3>{t.prefs.engine}</h3>
        <div className="row between">
          <span>
            {!engine.ready
              ? t.engine.missing
              : engine.ours
                ? t.engine.ready(catalogue.engine.version)
                : t.engine.other}
          </span>
          <Button onClick={() => open({ name: "engine" })}>{t.spools.change}</Button>
        </div>
      </section>
      <section>
        <h3>{t.prefs.browser}</h3>
        <p>{links?.browser ? t.prefs.browserLinked : t.prefs.browserAbout}</p>
        <div className="row">
          <Button onClick={() => link(!links?.browser)}>
            {links?.browser ? t.prefs.browserOff : t.prefs.browserOn}
          </Button>
        </div>
        {links?.browser && links.extension && (
          <>
            <p>{t.prefs.extensionSteps}</p>
            <pre>{links.extension}</pre>
            <div className="row">
              <CopyButton text={links.extension} />
            </div>
          </>
        )}
      </section>
      <section>
        <h3>{t.prefs.assistant}</h3>
        <p>{t.prefs.assistantAbout}</p>
        <Switch
          label={t.prefs.actions}
          hint={t.prefs.actionsAbout}
          checked={preferences.assistantActions}
          onChange={(assistantActions) => set({ assistantActions })}
        />
        {config ? (
          <>
            <p>{t.prefs.assistantConfig}</p>
            <pre>{config}</pre>
            <div className="row">
              <CopyButton text={config} />
            </div>
          </>
        ) : (
          links && <p className="hint">{t.prefs.assistantMissing}</p>
        )}
      </section>
      <section>
        <h3>{t.prefs.journal}</h3>
        <p className="hint">{calls.length ? t.prefs.journalAbout : t.prefs.journalEmpty}</p>
        {calls.length > 0 && (
          <table>
            <tbody>
              {calls.map((call, index) => (
                <tr key={index}>
                  <td>
                    {day(call.at, language)}, {clock(call.at, language)}
                  </td>
                  <td>{call.source}</td>
                  <td>{call.tool}</td>
                  <td>{call.result}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
      <section>
        <h3>{t.prefs.about}</h3>
        <p>{t.prefs.version(catalogue.version)}</p>
        <p>{t.prefs.independent}</p>
        <p>{t.engine.intro}</p>
        <Notice level="warn">
          <p>{t.prefs.unattended}</p>
        </Notice>
        {newest !== undefined && (
          <p role="status">{newest ? t.prefs.newVersion(newest) : t.prefs.upToDate}</p>
        )}
        <div className="row">
          {newest ? (
            <Button
              kind="main"
              onClick={() => attempt(openLink(`${REPOSITORY}/releases/latest`))}
            >
              {t.prefs.openRelease}
            </Button>
          ) : (
            <Button onClick={async () => setNewest(await act({ do: "checkUpdate" }))}>
              {t.prefs.checkUpdate}
            </Button>
          )}
          <Button kind="quiet" onClick={() => attempt(openLink(REPOSITORY))}>
            {t.prefs.source}
          </Button>
        </div>
      </section>
    </div>
  );
}
