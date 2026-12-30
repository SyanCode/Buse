import { useEffect, useId, useState } from "react";
import type { Check as Line } from "../bridge";
import { Camera } from "../Camera";
import { duration, weight } from "../format";
import { Icon } from "../icons";
import { spoolName, useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Notice, Progress, Swatch } from "../ui";

type Question = "emptyPlate" | "rightSpool" | "flowing";
const NO_ANSWER = { emptyPlate: false, rightSpool: false, flowing: false };

function CheckLine(props: {
  check: Line;
  checked: boolean;
  onAnswer: (yes: boolean) => void;
}) {
  const { act, open, mounted, speech } = useBuse();
  const { t } = useSpeech();
  const help = useId();
  const { check } = props;
  const fix = () => {
    if (check.level === "ok") return null;
    if (check.id === "declared") {
      return <Button onClick={() => act({ do: "declare" })}>{t.check.declare}</Button>;
    }
    if (check.id === "printer" && !check.online) {
      return (
        <Button onClick={() => open({ name: "connect" })}>{t.printer.connectAgain}</Button>
      );
    }
    if (check.id === "access") {
      return <Button onClick={() => open({ name: "connect" })}>{t.check.howToEnable}</Button>;
    }
    if (check.id === "filament" || check.id === "quantity" || check.id === "rightSpool") {
      return <Button onClick={() => open({ name: "spools" })}>{t.spools.change}</Button>;
    }
    if (check.id === "flowing") {
      return (
        <Button onClick={() => open({ name: "guide", guide: "load" })}>{t.check.howToLoad}</Button>
      );
    }
    return null;
  };
  if (check.level === "ask") {
    const id = check.id as Question;
    return (
      <li className={`check ask${props.checked ? " answered" : ""}`}>
        <Icon name={props.checked ? "ok" : "ask"} label={t.check.levels[props.checked ? "ok" : "ask"]} />
        <div>
          <label>
            <input
              type="checkbox"
              checked={props.checked}
              aria-describedby={help}
              onChange={(event) => props.onAnswer(event.target.checked)}
            />
            {t.check.line(check)}
          </label>
          <p id={help} className="hint">
            {id === "rightSpool"
              ? mounted && t.check.help.rightSpool(spoolName(speech, mounted))
              : t.check.help[id]}
          </p>
        </div>
        {!props.checked && fix()}
      </li>
    );
  }
  return (
    <li className={`check ${check.level}`}>
      <Icon name={check.level} label={t.check.levels[check.level]} />
      <div>
        <p>
          {t.check.line(check)}{" "}
          {check.id === "declared" && check.level !== "ok" && check.color && (
            <Swatch spool={{ color: check.color, transparent: false }} />
          )}
        </p>
        {check.id === "overhangs" && <p className="hint">{t.check.noSupports}</p>}
      </div>
      {fix()}
    </li>
  );
}

function Launching() {
  const { view, act } = useBuse();
  const { t } = useSpeech();
  const launch = view.launch!;
  if (launch.kind === "sending" || launch.kind === "starting") {
    const share = launch.kind === "sending" ? launch.sent / Math.max(1, launch.total) : null;
    return (
      <footer>
        <Progress
          value={share}
          label={
            share === null ? t.launch.starting : t.launch.sending(Math.floor(share * 100))
          }
        />
        {share !== null && (
          <Button large onClick={() => act({ do: "cancelLaunch" })}>
            {t.cancel}
          </Button>
        )}
      </footer>
    );
  }
  return (
    <footer>
      <Notice level="block">
        <p>
          {launch.kind === "refused" ? t.launch.refused(launch.code) : t.launch[launch.kind]}
        </p>
        {launch.kind === "notSent" && (
          <details>
            <summary>{t.details}</summary>
            <pre>{launch.detail}</pre>
          </details>
        )}
      </Notice>
      <Button large onClick={() => act({ do: "dismissLaunch" })}>
        {t.launch.understood}
      </Button>
    </footer>
  );
}

export function Check({ goPrepare }: { goPrepare: () => void }) {
  const { view, act, mounted } = useBuse();
  const { t, language } = useSpeech();
  const { checks, checking, launch, slicing, printer } = view;
  const [ticket, setTicket] = useState<string | null>(null);
  const [answers, setAnswers] = useState(NO_ANSWER);
  const connected = printer !== null;
  const wanted = checks !== null && connected && launch === null;

  // The core forgets the ticket when the file, the spool or the printer changes, and after each
  // print. The questions are then asked again from the start.
  useEffect(() => {
    if (!wanted || (checking && ticket)) return;
    setTicket(null);
    setAnswers(NO_ANSWER);
    let gone = false;
    void act({ do: "check" }).then((ticket) => !gone && setTicket(ticket ?? null));
    return () => {
      gone = true;
    };
  }, [wanted, checking]);

  useEffect(() => () => void act({ do: "leaveCheck" }), []);

  if (!checks || !slicing.result) {
    return (
      <main className="nothing">
        <p>{t.check.nothing}</p>
        <Button kind="main" large onClick={goPrepare}>
          {t.check.goPrepare}
        </Button>
      </main>
    );
  }
  const questions = checks.filter((check) => check.level === "ask");
  const left = questions.filter((check) => !answers[check.id as Question]).length;
  const blocked = checks.some((check) => check.level === "block");
  const time = duration(slicing.result.seconds, language);
  return (
    <main className="check-screen">
      <section className="stage" aria-label={t.camera.label}>
        <Camera />
      </section>
      <section className="column wide" aria-labelledby="check-title">
        <div className="scroll">
          <h1 id="check-title">{t.check.title}</h1>
          <p className="summary">
            {view.plate.items.map((item) => item.name).join(", ")}, {time},{" "}
            {weight(slicing.result.grams, language)}
          </p>
          <ul className="checks">
            {checks.map((check) => (
              <CheckLine
                key={check.id}
                check={check}
                checked={answers[check.id as Question] ?? false}
                onAnswer={(yes) => setAnswers((all) => ({ ...all, [check.id]: yes }))}
              />
            ))}
          </ul>
        </div>
        {launch ? (
          <Launching />
        ) : (
          <footer>
            <p className="hint" aria-live="polite">
              {blocked ? t.check.blocked : left > 0 ? t.check.remaining(left) : t.check.unattended}
            </p>
            <Button
              large
              kind="main"
              disabled={blocked || left > 0 || !ticket || !mounted}
              onClick={() => ticket && void act({ do: "print", ticket, answers })}
            >
              {printer?.simulated ? t.check.printSimulated(time) : t.check.print(time)}
            </Button>
          </footer>
        )}
      </section>
    </main>
  );
}
