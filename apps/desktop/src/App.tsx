import { useEffect, useRef, useState } from "react";
import { ask, chooseModel, onDrop, onMinimized, type View } from "./bridge";
import { Logo } from "./Logo";
import { Check } from "./screens/Check";
import { Follow, StopSheet } from "./screens/Follow";
import { Guide, Guides } from "./screens/Guides";
import { History } from "./screens/History";
import { Prepare } from "./screens/Prepare";
import { Preferences } from "./screens/Preferences";
import { AllSettings } from "./screens/Settings";
import { Connect, Engine } from "./screens/Setup";
import { Spools } from "./screens/Spools";
import { Welcome } from "./screens/Welcome";
import {
  BuseContext,
  languageOf,
  mountedSpool,
  PictureProvider,
  useBuse,
  useCore,
  type Buse,
  type Panel,
} from "./store";
import { SpeechContext, useSpeech } from "./text";
import { useTheme } from "./theme";
import { IconButton, Notice, Sheet, useNow } from "./ui";

type Moment = "prepare" | "print" | "follow";
const MOMENTS: Moment[] = ["prepare", "print", "follow"];

/** Whether someone can see the window. The camera stops otherwise. */
function useVisible(): boolean {
  const [shown, setShown] = useState(!document.hidden);
  const [minimized, setMinimized] = useState(false);
  useEffect(() => {
    const change = () => setShown(!document.hidden);
    document.addEventListener("visibilitychange", change);
    const stop = onMinimized(setMinimized);
    return () => {
      document.removeEventListener("visibilitychange", change);
      void stop.then((stop) => stop());
    };
  }, []);
  return shown && !minimized;
}

function PrinterStatus() {
  const { view, open } = useBuse();
  const { t } = useSpeech();
  const { printer } = view;
  const online = printer?.link === "online";
  const text = !printer
    ? t.printer.none
    : online && printer.state
      ? t.printer.phase(printer.state)
      : t.printer.link[printer.link];
  return (
    <button type="button" className="status" onClick={() => open({ name: "connect" })}>
      {printer?.simulated && <span className="tag">{t.simulated}</span>}
      {text}
    </button>
  );
}

/** Said on every screen: old values must never pass for current ones. */
function LinkTrouble() {
  const { view, open } = useBuse();
  const { t } = useSpeech();
  const { printer } = view;
  const trouble = printer !== null && printer.link !== "online" && printer.link !== "connecting";
  const now = useNow(trouble ? 5000 : null);
  if (!trouble) return null;
  if (printer.link === "lost") {
    const age = printer.heardAt && t.printer.ago((now - printer.heardAt) / 1000);
    return (
      <Notice level="warn">
        <p>
          {age ? `${t.printer.lost} ${t.printer.lastKnown(age)}` : t.printer.neverHeard}
        </p>
      </Notice>
    );
  }
  return (
    <Notice
      level="block"
      action={
        <button type="button" className="button plain" onClick={() => open({ name: "connect" })}>
          {t.printer.enterCode}
        </button>
      }
    >
      <p>{t.printer[printer.link as "codeRefused" | "wrongPrinter"]}</p>
    </Notice>
  );
}

function Panels({ panel }: { panel: Panel }) {
  const { open } = useBuse();
  const { t } = useSpeech();
  const close = () => open(null);
  switch (panel.name) {
    case "history":
      return (
        <Sheet wide title={t.history} onClose={close}>
          <History close={close} />
        </Sheet>
      );
    case "guides":
      return (
        <Sheet title={t.guides} onClose={close}>
          <Guides open={(guide) => open({ name: "guide", guide })} />
        </Sheet>
      );
    case "guide":
      return (
        <Sheet key={panel.guide} title={t.guide.list[panel.guide].title} onClose={close}>
          <Guide name={panel.guide} done={close} />
        </Sheet>
      );
    case "preferences":
      return (
        <Sheet wide title={t.preferences} onClose={close}>
          <Preferences />
        </Sheet>
      );
    case "connect":
      return (
        <Sheet title={t.connect.title} onClose={close}>
          <Connect />
        </Sheet>
      );
    case "engine":
      return (
        <Sheet title={t.engine.title} onClose={close}>
          <Engine />
        </Sheet>
      );
    case "spools":
      return (
        <Sheet title={t.spools.all} onClose={close}>
          <Spools mountedNow={close} />
        </Sheet>
      );
    case "settings":
      return (
        <Sheet wide title={t.settings.title} onClose={close}>
          <AllSettings />
        </Sheet>
      );
  }
}

const busy = (view: View) => view.printing || view.job !== null;

function Window({ theme }: { theme: "light" | "dark" }) {
  const { view, act, attempt, open } = useBuse();
  const { t } = useSpeech();
  const [moment, setMoment] = useState<Moment>(busy(view) ? "follow" : "prepare");
  const [stopping, setStopping] = useState(false);
  const [over, setOver] = useState(false);

  const bring = async (paths: string[]) => {
    setMoment("prepare");
    for (const path of paths) await act({ do: "import", path, replace: false });
  };
  const openFile = async () => {
    const path = await attempt(chooseModel());
    if (path) await bring([path]);
  };
  const latest = useRef({ bring, openFile });
  latest.current = { bring, openFile };

  useEffect(() => {
    const stop = onDrop(setOver, (paths) => void latest.current.bring(paths));
    const key = (event: KeyboardEvent) => {
      if (event.key !== "o" || !(event.ctrlKey || event.metaKey)) return;
      event.preventDefault();
      void latest.current.openFile();
    };
    addEventListener("keydown", key);
    return () => {
      removeEventListener("keydown", key);
      void stop.then((stop) => stop());
    };
  }, []);

  const { asked } = view;
  useEffect(() => {
    if (asked === "stop") setStopping(true);
    else if (asked) {
      open(null);
      setMoment(asked);
      void act({ do: "dismissAsked" });
    }
  }, [asked]);

  // Not before the printer accepted: a refusal is said on the screen that asked.
  const running = view.job?.status === "running" && view.launch === null;
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else if (running) setMoment("follow");
  }, [running]);

  const visible = useVisible();
  const online = view.printer?.link === "online";
  const watching = visible && online && moment !== "prepare";
  useEffect(() => {
    // Not worth a message: the camera says itself when it has no image.
    void ask({ do: "watch", on: watching }).catch(() => undefined);
  }, [watching]);

  return (
    <>
      <header className="top">
        <Logo />
        <nav aria-label="Buse">
          {MOMENTS.map((name) => (
            <button
              key={name}
              type="button"
              aria-current={name === moment ? "page" : undefined}
              onClick={() => setMoment(name)}
            >
              {t.moments[name]}
            </button>
          ))}
        </nav>
        <PrinterStatus />
        <div className="menu">
          {(["history", "guides", "preferences"] as const).map((name) => (
            <button key={name} type="button" onClick={() => open({ name })}>
              {t[name]}
            </button>
          ))}
        </div>
      </header>
      <LinkTrouble />
      {moment === "prepare" && (
        <Prepare theme={theme} goCheck={() => setMoment("print")} openFile={openFile} />
      )}
      {moment === "print" && <Check goPrepare={() => setMoment("prepare")} />}
      {moment === "follow" && <Follow askStop={() => setStopping(true)} />}
      {stopping && (
        <StopSheet
          asked={asked === "stop"}
          close={() => {
            setStopping(false);
            if (asked === "stop") void act({ do: "dismissAsked" });
          }}
        />
      )}
      {over && <div className="dropping">{t.plate.dropHere}</div>}
    </>
  );
}

export function App() {
  const { view, catalogue, failure, dismissFailure, act, attempt } = useCore();
  const [panel, setPanel] = useState<Panel | null>(null);
  const mounted = view && mountedSpool(view);
  const theme = useTheme(view?.preferences.theme ?? null, mounted);
  const speech = view && languageOf(view);
  useEffect(() => {
    if (speech) document.documentElement.lang = speech.language;
  }, [speech?.language]);
  if (!view || !catalogue || !speech) return null;
  const buse: Buse = { view, catalogue, speech, act, attempt, open: setPanel, mounted };
  const { preferences } = view;
  return (
    <SpeechContext value={speech}>
      <BuseContext value={buse}>
        <PictureProvider>
          {preferences.warned ? (
            <Window theme={theme} />
          ) : (
            <Welcome
              done={() =>
                act({ do: "setPreferences", preferences: { ...preferences, warned: true } })
              }
            />
          )}
          {panel && <Panels panel={panel} />}
          {failure && (
            <div className="failure" popover="manual" ref={(node) => node?.showPopover()}>
              <Notice
                level="block"
                action={
                  <IconButton icon="block" label={speech.t.close} onClick={dismissFailure} />
                }
              >
                <p>{speech.t.failure(failure)}</p>
              </Notice>
            </div>
          )}
        </PictureProvider>
      </BuseContext>
    </SpeechContext>
  );
}
