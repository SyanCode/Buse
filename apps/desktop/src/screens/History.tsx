import type { Print } from "../bridge";
import { Photo } from "../Camera";
import { day, duration, weight } from "../format";
import { spoolName, useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Swatch } from "../ui";

function Past({ print, again }: { print: Print; again: () => void }) {
  const { act, speech } = useBuse();
  const { t, language } = useSpeech();
  const lasted = print.ended ? (print.ended - print.started) / 1000 : print.seconds;
  const unfinished = print.status !== "finished" && print.lastLayer > 0;
  return (
    <li>
      <div className="thumbnail">
        {print.photo ? <Photo id={print.id} alt={print.title} /> : <small>{t.past.noPhoto}</small>}
      </div>
      <div>
        <h3>{print.title}</h3>
        <p>
          {[
            t.past.status[print.status],
            print.verdict && t.follow[print.verdict].toLowerCase(),
            print.simulated && t.simulated.toLowerCase(),
          ]
            .filter(Boolean)
            .join(", ")}
        </p>
        <p className="hint">
          {day(print.started, language)} · {duration(lasted, language)} ·{" "}
          {weight(print.grams, language)}
          {unfinished && ` · ${t.past.stoppedAt(print.lastLayer, print.layerCount)}`}
        </p>
        <p className="hint">
          <Swatch spool={print.spool} /> {spoolName(speech, print.spool)} ·{" "}
          {t.quality.names[print.quality]}
          {print.changes.length > 0 && ` · ${t.settings.count(print.changes.length)}`}
        </p>
        {print.changes.length > 0 && (
          <details>
            <summary>{t.details}</summary>
            <ul>
              {print.changes.map((change) => (
                <li key={change.key}>
                  {t.past.change({
                    ...change,
                    key: t.settings.names[change.key] ?? change.key,
                    value: t.settings.values[change.value] ?? change.value,
                  })}
                </li>
              ))}
            </ul>
          </details>
        )}
        {print.reason && <p>{print.reason}</p>}
        <div className="row">
          <Button icon="turn" onClick={again}>
            {t.past.again}
          </Button>
          <Button kind="quiet" onClick={() => act({ do: "forget", id: print.id })}>
            {t.past.forget}
          </Button>
        </div>
      </div>
    </li>
  );
}

export function History({ close }: { close: () => void }) {
  const { view, act } = useBuse();
  const { t } = useSpeech();
  const past = view.history.filter((print) => print.status !== "running");
  if (!past.length) return <p className="empty">{t.past.empty}</p>;
  return (
    <div className="stack">
      <p className="hint">{t.past.againAbout}</p>
      <ul className="history">
        {past.map((print) => (
          <Past
            key={print.id}
            print={print}
            again={async () => {
              if ((await act({ do: "again", id: print.id })) !== undefined) close();
            }}
          />
        ))}
      </ul>
    </div>
  );
}
