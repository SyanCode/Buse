import { useState, type ReactNode } from "react";
import { useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Notice } from "../ui";
import { Logo } from "../Logo";
import { Connect, Engine } from "./Setup";
import { Spools } from "./Spools";

/** Four things to settle once. Each can wait, except the safety note. */
export function Welcome({ done }: { done: () => void }) {
  const { view, mounted } = useBuse();
  const { t } = useSpeech();
  const [step, setStep] = useState(0);
  const steps: { title: string; body: ReactNode; ready: boolean }[] = [
    {
      title: t.welcome.title,
      ready: true,
      body: (
        <div className="stack">
          <Notice level="warn">
            <p>{t.welcome.safety}</p>
            <p>{t.welcome.safetyMore}</p>
          </Notice>
          <p className="hint">{t.prefs.independent}</p>
        </div>
      ),
    },
    { title: t.connect.title, ready: view.printer?.link === "online", body: <Connect /> },
    { title: t.engine.title, ready: view.engine.ready, body: <Engine /> },
    { title: t.spools.title, ready: mounted !== null, body: <Spools /> },
  ];
  const { title, body, ready } = steps[step]!;
  const last = step === steps.length - 1;
  return (
    <main className="welcome">
      <Logo />
      <section aria-labelledby="welcome-title">
        <p className="hint">{t.welcome.step(step + 1, steps.length)}</p>
        <h1 id="welcome-title">{title}</h1>
        {body}
        <footer className="row">
          <Button
            large
            kind={ready ? "main" : "plain"}
            onClick={() => (last ? done() : setStep(step + 1))}
          >
            {step === 0
              ? t.welcome.understood
              : !ready
                ? t.welcome.later
                : last
                  ? t.welcome.finish
                  : t.next}
          </Button>
          {step > 0 && (
            <Button kind="quiet" onClick={() => setStep(step - 1)}>
              {t.back}
            </Button>
          )}
        </footer>
      </section>
    </main>
  );
}
