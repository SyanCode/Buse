import { useState, type ReactNode } from "react";
import { useBuse } from "../store";
import { useSpeech } from "../text";
import { degrees } from "../format";
import { Icon } from "../icons";
import { Button } from "../ui";

export type GuideName = "load" | "clean" | "stuck";
export const GUIDES: GuideName[] = ["load", "clean", "stuck"];

/** `s` is a plain line, `f` a filled shape in the accent colour, `h` the part to look at. */
const s = (d: string) => <path d={d} />;
const f = (d: string) => <path className="f" d={d} />;
const h = (d: string) => <path className="h" d={d} />;

const HEAD = "M74 20h52v36H74zM88 56l6 14h12l6-14M96 70v8h8v-8";
const PLATE = "M40 118h120l-14-26H54z";
const DRAWINGS: Record<GuideName, ReactNode[]> = {
  load: [
    // Cutting at an angle.
    <>
      {f("M10 66h88l-10 12H10z")}
      {h("M108 40L76 104")}
      {s("M118 24a10 10 0 1 0 .1 0M66 108a10 10 0 1 0 .1 0M140 66h50v12h-58z")}
    </>,
    <>
      {s("M100 26a42 42 0 1 0 .1 0M100 56a12 12 0 1 0 .1 0M100 68v62M76 130h48")}
      {h("M142 68v44M136 104l6 10 6-10")}
      {f("M100 34a34 34 0 1 0 .1 0M100 52a16 16 0 1 1-.1 0z")}
    </>,
    <>
      {s("M74 66h52v40H74zM88 106l6 14h12l6-14M94 66V30M106 66V30")}
      {f("M97 8h6v70h-6z")}
      {h("M128 14v30M122 36l6 10 6-10")}
    </>,
    <>
      {s("M40 26h120v90H40zM52 38h96v66H52z")}
      {f("M94 48h12v24H94z")}
      {h("M88 72h24l-12 18z")}
    </>,
    <>
      {s(HEAD)}
      {f("M98 78h4v24c0 8 10 6 10 14s-20 8-20 0 6-6 6-14z")}
      {h("M150 84h-30M128 78l-10 6 10 6")}
    </>,
  ],
  clean: [
    <>
      {s(PLATE)}
      {s("M92 22h16v40a14 14 0 1 1-16 0z")}
      {f("M100 62a9 9 0 1 0 .1 0")}
      {h("M126 26v26M120 44l6 10 6-10")}
    </>,
    <>
      {h("M30 96Q100 44 170 96")}
      {s("M30 102Q100 50 170 102")}
      {f("M84 56l6-14h20l6 14Q100 60 84 56z")}
      {s("M24 116v-10M176 116v-10")}
    </>,
    <>
      {s("M44 66h112v52H44z")}
      {s("M100 14v14M84 28h32v10H84z")}
      {h("M88 44v14M100 44v14M112 44v14")}
      {f("M70 92a8 8 0 1 0 .1 0M96 98a6 6 0 1 0 .1 0M124 86a9 9 0 1 0 .1 0")}
    </>,
    <>
      {s("M36 40h128v76H36z")}
      {f("M60 56h50l12 26-50 8z")}
      {h("M132 100h20M144 92l10 8-10 8")}
    </>,
    <>
      {s(PLATE)}
      {f("M54 62h92l14 20H40z")}
      {h("M100 22v26M94 40l6 10 6-10")}
    </>,
  ],
  stuck: [
    <>
      {s("M40 26h120v90H40z")}
      {h("M88 50v42M112 50v42")}
    </>,
    <>
      {s("M80 26a42 42 0 1 0 .1 0M80 56a12 12 0 1 0 .1 0")}
      {h("M122 68c30 0 20 30 38 22s-6-26-14-8 10 34 34 34")}
    </>,
    <>
      {s("M74 66h52v40H74zM88 106l6 14h12l6-14M94 66V20M106 66V20")}
      {f("M97 10h6v34h-6z")}
      {h("M136 44h-20M124 38l-10 6 10 6")}
    </>,
    <>
      {f("M10 66h78v12H10z")}
      {h("M108 40L84 104")}
      {s("M118 24a10 10 0 1 0 .1 0M74 108a10 10 0 1 0 .1 0M130 66c12-6 14 14 26 8s10-8 22-6")}
    </>,
    <>
      {s(HEAD)}
      {h("M88 92l24 24M112 92l-24 24")}
    </>,
  ],
};

function State() {
  const { view } = useBuse();
  const { t } = useSpeech();
  const { printer } = view;
  const state = printer?.link === "online" ? printer.state : null;
  return (
    <p className="guide-state">
      <strong>{t.guide.state}</strong>{" "}
      {!printer
        ? t.printer.none
        : !state
          ? t.printer.link[printer.link]
          : [
              t.printer.phase(state),
              state.nozzle !== null && `${t.printer.nozzle} ${degrees(state.nozzle)}`,
              state.bed !== null && `${t.printer.bed} ${degrees(state.bed)}`,
            ]
              .filter(Boolean)
              .join(" · ")}
    </p>
  );
}

export function Guide({ name, done }: { name: GuideName; done: () => void }) {
  const { act, view } = useBuse();
  const { t } = useSpeech();
  const [step, setStep] = useState(0);
  const guide = t.guide.list[name];
  const last = step === guide.steps.length - 1;
  const asks = last && "question" in guide && view.mounted !== null;
  const answer = async (yes: boolean) => {
    await act({ do: "flowing", yes });
    if (yes) done();
    else if (name === "load") setStep(0);
  };
  return (
    <div className="guide">
      <svg viewBox="0 0 200 144" aria-hidden>
        {DRAWINGS[name][step]}
      </svg>
      <div aria-live="polite">
        <p className="hint">{t.guide.step(step + 1, guide.steps.length)}</p>
        <p className="guide-text">{guide.steps[step]}</p>
      </div>
      <State />
      {asks ? (
        <div role="group" aria-label={guide.question}>
          <p>{guide.question}</p>
          <div className="row">
            <Button kind="main" onClick={() => answer(true)}>
              {t.yes}
            </Button>
            <Button onClick={() => answer(false)}>{t.no}</Button>
            <Button kind="quiet" onClick={() => setStep(step - 1)}>
              {t.back}
            </Button>
          </div>
        </div>
      ) : (
        <div className="row">
          <Button kind="main" onClick={() => (last ? done() : setStep(step + 1))}>
            {last ? t.guide.done : t.next}
          </Button>
          {step > 0 && (
            <Button kind="quiet" onClick={() => setStep(step - 1)}>
              {t.back}
            </Button>
          )}
        </div>
      )}
    </div>
  );
}

export function Guides({ open }: { open: (guide: GuideName) => void }) {
  const { t } = useSpeech();
  return (
    <ul className="guides">
      {GUIDES.map((name) => (
        <li key={name}>
          <button type="button" onClick={() => open(name)}>
            {t.guide.list[name].title}
            <Icon name="next" />
          </button>
        </li>
      ))}
    </ul>
  );
}
