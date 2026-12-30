import { useEffect, useState } from "react";
import { chooseProgram, openLink } from "../bridge";
import { megabytes } from "../format";
import { Icon } from "../icons";
import { useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Field, Notice, Progress } from "../ui";

const ORCA = "https://github.com/OrcaSlicer/OrcaSlicer";

export function Connect() {
  const { view, act } = useBuse();
  const { t } = useSpeech();
  const { printer, search } = view;
  const real = printer && !printer.simulated ? printer : null;
  const [host, setHost] = useState(real?.host ?? "");
  const [serial, setSerial] = useState(real?.serial ?? "");
  const [code, setCode] = useState("");
  const [manual, setManual] = useState(false);
  const online = printer?.link === "online";
  const refused = printer?.link === "codeRefused" || printer?.link === "wrongPrinter";

  useEffect(() => {
    // The first look is free of any click. It never touches the printers it finds.
    if (!printer && search.found === null && !search.running) void act({ do: "search" });
  }, []);

  const connect = async () => {
    const done = await act({ do: "connect", host: host.trim(), serial: serial.trim(), code });
    if (done !== undefined) setCode("");
  };

  if (printer && !refused) {
    return (
      <div className="stack">
        <Notice level={online ? "ok" : "warn"}>
          <p>
            <strong>{printer.simulated ? t.simulated : printer.serial}</strong>
          </p>
          <p>{t.printer.link[printer.link]}</p>
        </Notice>
        {!printer.simulated && (
          <>
            <h3>{t.connect.access}</h3>
            <p>{t.connect.accessRead}</p>
            <p>{t.connect.accessFull}</p>
            <Notice level="warn">
              <p>{t.connect.accessWarning}</p>
            </Notice>
            {printer.state && <p>{t.connect.mode[printer.state.developerMode]}</p>}
          </>
        )}
        <div className="row">
          {!online && (
            <Button icon="turn" onClick={() => act({ do: "reconnect" })}>
              {t.printer.connectAgain}
            </Button>
          )}
          <Button onClick={() => act({ do: "disconnect" })}>
            {printer.simulated ? t.connect.leaveDemo : t.connect.forget}
          </Button>
        </div>
      </div>
    );
  }

  const found = search.found ?? [];
  const typing = manual || refused || (search.found !== null && !search.running && !found.length);
  const chosen = found.find((device) => device.serial === serial);
  return (
    <div className="stack">
      {refused && (
        <Notice level="block">
          <p>{t.printer[printer.link as "codeRefused" | "wrongPrinter"]}</p>
        </Notice>
      )}
      {!refused && <p>{t.connect.intro}</p>}
      {search.running && <Progress value={null} label={t.connect.searching} />}
      {!search.running && !refused && !found.length && <p>{t.connect.nothing}</p>}
      {found.length > 0 && (
        <fieldset className="list">
          <legend>{t.connect.found}</legend>
          {found.map((device) => (
            <label key={device.serial}>
              <input
                type="radio"
                name="device"
                checked={device.serial === serial}
                disabled={device.a1Mini === false}
                onChange={() => {
                  setSerial(device.serial);
                  setHost(device.host);
                  setManual(false);
                }}
              />
              <span>
                {device.name ?? device.serial}
                <small>
                  {device.a1Mini === false
                    ? t.connect.notA1Mini
                    : `${device.serial} · ${device.host}`}
                </small>
              </span>
            </label>
          ))}
        </fieldset>
      )}
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          void connect();
        }}
      >
        {typing && (
          <>
            <Field label={t.connect.host} value={host} onChange={setHost} />
            <Field label={t.connect.serial} value={serial} onChange={setSerial} />
          </>
        )}
        {(typing || chosen) && (
          <>
            <Field
              label={t.connect.code}
              type="password"
              value={code}
              onChange={setCode}
              hint={t.connect.codeHint}
            />
            <div className="row">
              <button
                type="submit"
                className="button main"
                disabled={!host.trim() || !serial.trim() || !code}
              >
                {t.connect.connect}
              </button>
            </div>
          </>
        )}
      </form>
      <div className="row">
        {!search.running && (
          <Button icon="search" onClick={() => act({ do: "search" })}>
            {t.connect.search}
          </Button>
        )}
        {!typing && (
          <Button kind="quiet" onClick={() => setManual(true)}>
            {t.connect.manual}
          </Button>
        )}
        {refused && (
          <Button kind="quiet" onClick={() => act({ do: "disconnect" })}>
            {t.connect.forget}
          </Button>
        )}
      </div>
      {!refused && (
        <div className="aside">
          <Button icon="nozzle" onClick={() => act({ do: "demo" })}>
            {t.connect.demo}
          </Button>
          <p className="hint">{t.connect.demoHint}</p>
        </div>
      )}
    </div>
  );
}

export function Engine() {
  const { view, catalogue, act, attempt } = useBuse();
  const { t } = useSpeech();
  const { engine } = view;
  const { version, size } = catalogue.engine;
  const receiving = engine.received !== null;
  const choose = async () => {
    const path = await attempt(chooseProgram());
    if (path) await act({ do: "chooseEngine", path });
  };
  return (
    <div className="stack">
      <p>{t.engine.intro}</p>
      {engine.ready && (
        <Notice level="ok">
          <p>{engine.ours ? t.engine.ready(version) : t.engine.other}</p>
          {!engine.ours && engine.path && <p className="path">{engine.path}</p>}
        </Notice>
      )}
      {engine.error && (
        <Notice level="block">
          <p>{t.engine.error[engine.error.kind]}</p>
          {"detail" in engine.error && (
            <details>
              <summary>{t.details}</summary>
              <pre>{engine.error.detail}</pre>
            </details>
          )}
        </Notice>
      )}
      {receiving ? (
        <>
          <Progress
            value={size && engine.received! < size ? engine.received! / size : null}
            label={
              size && engine.received! < size
                ? t.engine.received(megabytes(engine.received!), megabytes(size))
                : t.engine.unpacking
            }
          />
          <div className="row">
            <Button onClick={() => act({ do: "cancelInstall" })}>{t.cancel}</Button>
          </div>
        </>
      ) : (
        <>
          {!engine.ready && <p className="hint">{t.engine.origin}</p>}
          <div className="row">
            {!engine.ready && (
              <Button kind="main" onClick={() => act({ do: "installEngine" })}>
                {t.engine.install(size && megabytes(size))}
              </Button>
            )}
            <Button icon="open" onClick={choose}>
              {t.engine.choose}
            </Button>
            {!engine.ours && engine.path && (
              <Button onClick={() => act({ do: "chooseEngine", path: null })}>
                {t.engine.useOurs}
              </Button>
            )}
          </div>
        </>
      )}
      <button type="button" className="link" onClick={() => attempt(openLink(ORCA))}>
        {t.engine.code}
        <Icon name="link" />
      </button>
    </div>
  );
}
