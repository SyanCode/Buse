import { useState } from "react";
import type { Job, PrinterState } from "../bridge";
import { Camera, Photo } from "../Camera";
import { clock, degrees, duration, length } from "../format";
import { printedHeight } from "../follow";
import { Ruler } from "../Ruler";
import { spoolName, useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, IconButton, Notice, Sheet, Swatch, useNow } from "../ui";

function Temperature(props: { name: string; now: number | null; target: number | null }) {
  const { t } = useSpeech();
  if (props.now === null) return null;
  const { target } = props;
  return (
    <div>
      <dt>{props.name}</dt>
      <dd>
        {degrees(props.now)}
        {target !== null && target > 0 && Math.abs(target - props.now) > 2 && (
          <small> {t.printer.target(degrees(target))}</small>
        )}
      </dd>
    </div>
  );
}

function Readings({ state, job }: { state: PrinterState; job: Job | null }) {
  const { t, language } = useSpeech();
  const now = useNow(30_000);
  const active = ["printing", "paused", "preparing"].includes(state.phase.kind);
  const minutes = active ? state.remainingMinutes : null;
  const total = state.totalLayers ?? job?.layerCount ?? null;
  return (
    <dl className="readings">
      <div className="big">
        <dt>{t.follow.remaining}</dt>
        <dd>{minutes ? duration(minutes * 60, language) : t.follow.unknownTime}</dd>
        {minutes !== null && minutes > 0 && state.phase.kind === "printing" && (
          <dd className="hint">{t.follow.endsAt(clock(now + minutes * 60_000, language))}</dd>
        )}
      </div>
      {state.layer !== null && total !== null && total > 0 && (
        <div>
          <dt>{t.printer.layer}</dt>
          <dd>{t.follow.layerOf(state.layer, total)}</dd>
        </div>
      )}
      <Temperature name={t.printer.nozzle} now={state.nozzle} target={state.nozzleTarget} />
      <Temperature name={t.printer.bed} now={state.bed} target={state.bedTarget} />
    </dl>
  );
}

function Verdict({ job }: { job: Job }) {
  const { act } = useBuse();
  const { t } = useSpeech();
  const [reason, setReason] = useState(job.reason);
  const judge = (verdict: "good" | "bad") => act({ do: "judge", id: job.id, verdict, reason });
  return (
    <fieldset className="choices">
      <legend>{t.follow.verdict}</legend>
      <div className="options">
        {(["good", "bad"] as const).map((verdict) => (
          <label key={verdict}>
            <input
              type="radio"
              name="verdict"
              checked={job.verdict === verdict}
              onChange={() => judge(verdict)}
            />
            <span>{t.follow[verdict]}</span>
          </label>
        ))}
      </div>
      {job.verdict === "bad" && (
        <input
          type="text"
          value={reason}
          placeholder={t.follow.why}
          aria-label={t.follow.why}
          onChange={(event) => setReason(event.target.value)}
          onBlur={() => reason !== job.reason && judge("bad")}
        />
      )}
    </fieldset>
  );
}

export function StopSheet({ asked, close }: { asked: boolean; close: () => void }) {
  const { act } = useBuse();
  const { t } = useSpeech();
  return (
    <Sheet center title={t.follow.stopTitle} onClose={close}>
      {asked && <p>{t.follow.asked}</p>}
      <p>{t.follow.stopAbout}</p>
      <div className="row">
        <Button
          kind="danger"
          icon="stop"
          onClick={() => {
            void act({ do: "stop" });
            close();
          }}
        >
          {t.follow.stopConfirm}
        </Button>
        <Button onClick={close}>{t.follow.stopKeep}</Button>
      </div>
    </Sheet>
  );
}

export function Follow({ askStop }: { askStop: () => void }) {
  const { view, act, open, speech } = useBuse();
  const { t, language } = useSpeech();
  const { job, printer, printing } = view;
  const online = printer?.link === "online";
  const state = printer?.state ?? null;
  const ended = job !== null && job.status !== "running";
  if (!job && !printing) {
    return (
      <main className="nothing">
        <p>{t.follow.nothing}</p>
        <p className="hint">{t.follow.nothingAbout}</p>
      </main>
    );
  }
  const paused = state?.phase.kind === "paused";
  const layer = ended ? job.lastLayer : (state?.layer ?? job?.lastLayer ?? null);
  const done =
    job?.status === "finished"
      ? job.silhouette.height
      : printedHeight(job?.layers ?? [], layer);
  return (
    <main className="follow">
      <section className="stage" aria-label={t.camera.label}>
        {ended && job.photo ? (
          <figure className="camera">
            <Photo id={job.id} alt={job.title} />
          </figure>
        ) : (
          <Camera />
        )}
      </section>
      {job && (
        <section className="measure" aria-label={t.follow.ruler}>
          <Ruler silhouette={job.silhouette} done={done} />
          <p>{t.follow.printed(length(done, language), length(job.silhouette.height, language))}</p>
        </section>
      )}
      <section className="column" aria-labelledby="follow-title">
        <div className="scroll">
          <h1 id="follow-title">
            {ended ? t.follow.ended[job.status] : state && online ? t.printer.phase(state) : t.printer.link.lost}
          </h1>
          <p className="summary">
            {job ? (
              <>
                <Swatch spool={job.spool} /> {job.title}, {spoolName(speech, job.spool)}
              </>
            ) : (
              <>
                {state?.job} {t.follow.elsewhere}
              </>
            )}
          </p>
          {ended && <p>{t.follow.endedAbout[job.status]}</p>}
          {online && state?.error && (
            <Notice level="block">
              <p>{t.printer.error(state.error)}</p>
            </Notice>
          )}
          {job?.sticks === false && !ended && (
            <div className="question" role="group" aria-label={t.follow.sticks}>
              <h2>{t.follow.sticks}</h2>
              <p>{t.follow.sticksAbout}</p>
              <div className="row">
                <Button icon="ok" onClick={() => act({ do: "sticks" })}>
                  {t.follow.sticksYes}
                </Button>
                <Button icon="stop" onClick={askStop}>
                  {t.follow.stop}
                </Button>
              </div>
            </div>
          )}
          {!ended && online && state && <Readings state={state} job={job} />}
          {online && state?.light !== null && state?.light !== undefined && (
            <div className="row light">
              <span>{t.printer.light}</span>
              <IconButton
                icon="light"
                pressed={state.light}
                label={state.light ? t.printer.lightOff : t.printer.lightOn}
                onClick={() => act({ do: "light", on: !state.light })}
              />
            </div>
          )}
          {ended && <Verdict job={job} />}
        </div>
        <footer>
          {ended ? (
            <>
              {job.status === "failed" && (
                <Button large onClick={() => open({ name: "guide", guide: "stuck" })}>
                  {t.guide.list.stuck.title}
                </Button>
              )}
              <Button large kind="main" onClick={() => act({ do: "dismissJob" })}>
                {t.follow.done}
              </Button>
            </>
          ) : (
            <div className="pair">
              <Button
                large
                kind="main"
                icon={paused ? "resume" : "pause"}
                disabled={!online}
                onClick={() => act({ do: paused ? "resume" : "pause" })}
              >
                {paused ? t.follow.resume : t.follow.pause}
              </Button>
              <Button large icon="stop" disabled={!online} onClick={askStop}>
                {t.follow.stop}
              </Button>
            </div>
          )}
        </footer>
      </section>
    </main>
  );
}
