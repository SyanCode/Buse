import { useState } from "react";
import type { Item, Quality } from "../bridge";
import { degrees, difference, duration, length, size, weight } from "../format";
import { Plate } from "../plate/Plate";
import { turn } from "../plate/scene";
import { spoolName, useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Choices, IconButton, Notice, Progress, Sheet, Swatch, useNow } from "../ui";

const QUALITIES: Quality[] = ["fast", "normal", "strong"];

function PartTools(props: { item: Item; laying: boolean; setLaying: (laying: boolean) => void }) {
  const { act } = useBuse();
  const { t, language } = useSpeech();
  const { item } = props;
  const { transform } = item;
  const [scale, setScale] = useState<string | null>(null);
  const resize = () => {
    const wanted = Number(scale?.replace(",", ".")) / 100;
    setScale(null);
    if (wanted > 0) void act({ do: "move", id: item.id, transform: { ...transform, scale: wanted } });
  };
  return (
    <div className="tools" role="toolbar" aria-label={item.name}>
      <span className="part-name">
        <strong>{item.name}</strong>
        <small>{size(item.size, language)}</small>
      </span>
      {(["x", "y", "z"] as const).map((axis) => (
        <IconButton
          key={axis}
          icon="turn"
          text={axis.toUpperCase()}
          label={t.plate.turnLabel(axis.toUpperCase())}
          onClick={() =>
            act({
              do: "move",
              id: item.id,
              transform: { ...transform, rotation: turn(transform.rotation, axis) },
            })
          }
        />
      ))}
      <IconButton
        icon="lay"
        label={t.plate.lay}
        pressed={props.laying}
        onClick={() => props.setLaying(!props.laying)}
      />
      <IconButton
        icon="copy"
        label={t.plate.duplicate}
        onClick={() => act({ do: "duplicate", id: item.id })}
      />
      <IconButton
        icon="trash"
        label={t.remove}
        onClick={() => act({ do: "remove", id: item.id })}
      />
      <label className="amount">
        {t.plate.scale}
        <input
          type="text"
          inputMode="decimal"
          value={scale ?? String(Math.round(transform.scale * 1000) / 10)}
          onChange={(event) => setScale(event.target.value)}
          onBlur={() => scale !== null && resize()}
          onKeyDown={(event) => event.key === "Enter" && scale !== null && resize()}
        />
        %
      </label>
    </div>
  );
}

/** What the opened file asked for, and what Buse did about it. */
function FileNotes() {
  const { view, act, mounted, speech } = useBuse();
  const { t } = useSpeech();
  const [reading, setReading] = useState(false);
  const { file, source } = view.plate;
  const family = file?.material;
  return (
    <div className="notes">
      {file && file.plates > 1 && (
        <div className="note">
          <span>{t.plate.tooManyPlates(file.plates)}</span>
          <select
            aria-label={t.plate.tooManyPlates(file.plates)}
            value={file.plate}
            onChange={(event) => act({ do: "choosePlate", index: Number(event.target.value) })}
          >
            {Array.from({ length: file.plates }, (_, index) => (
              <option key={index} value={index}>
                {t.plate.plateNumber(index + 1)}
              </option>
            ))}
          </select>
        </div>
      )}
      {family && (
        <p className="note">{t.plate.fromFile(family, mounted && spoolName(speech, mounted))}</p>
      )}
      {file && file.ignoredCode.length > 0 && (
        <div className="note">
          <span>{t.plate.ignoredCode}</span>
          <button type="button" className="link" onClick={() => setReading(true)}>
            {t.plate.showCode}
          </button>
        </div>
      )}
      {file && file.ignoredParts > 0 && (
        <p className="note">{t.plate.ignoredParts(file.ignoredParts)}</p>
      )}
      {source?.site && (
        <p className="note">
          {t.plate.from(source.site)}. {t.plate.licence}
        </p>
      )}
      {reading && file && (
        <Sheet wide title={t.plate.showCode} onClose={() => setReading(false)}>
          <p>{t.plate.ignoredCode}</p>
          {file.ignoredCode.map(([name, code]) => (
            <section key={name}>
              <h3>{name}</h3>
              <pre>{code}</pre>
            </section>
          ))}
        </Sheet>
      )}
    </div>
  );
}

function Slicing({ goCheck }: { goCheck: () => void }) {
  const { view, act, open, mounted } = useBuse();
  const { t, language } = useSpeech();
  const { since, error, result } = view.slicing;
  const now = useNow(since === null ? null : 1000);
  const { items } = view.plate;
  if (since !== null) {
    const seconds = Math.max(0, Math.round((now - since) / 1000));
    return (
      <footer>
        <Progress value={null} label={t.slice.running(seconds)} />
        <Button large onClick={() => act({ do: "cancelSlice" })}>
          {t.cancel}
        </Button>
      </footer>
    );
  }
  if (result) {
    return (
      <footer>
        <dl className="result">
          <div className="big">
            <dt>{t.slice.time}</dt>
            <dd>{duration(result.seconds, language)}</dd>
          </div>
          <div className="big">
            <dt>{t.slice.weight}</dt>
            <dd>{weight(result.grams, language)}</dd>
          </div>
          {result.height !== null && (
            <div>
              <dt>{t.slice.height}</dt>
              <dd>{length(result.height, language)}</dd>
            </div>
          )}
          <div>
            <dt>{t.slice.temperatures}</dt>
            <dd>{t.slice.temperaturesValue(degrees(result.nozzle), degrees(result.bed))}</dd>
          </div>
        </dl>
        {result.overhangs && !result.supports && (
          <Notice
            level="warn"
            action={
              <Button
                onClick={() => act({ do: "setSetting", key: "enable_support", value: "1" })}
              >
                {t.slice.addSupports}
              </Button>
            }
          >
            <p>{t.slice.overhangs}</p>
          </Notice>
        )}
        <Button large kind="main" onClick={goCheck}>
          {t.slice.check}
        </Button>
        <p className="hint">{t.slice.estimate}</p>
      </footer>
    );
  }
  return (
    <footer>
      {error && (
        <Notice level="block">
          <p>{t.slice.error(error)}</p>
          {"log" in error && (
            <details>
              <summary>{t.slice.log}</summary>
              <pre>{error.log || t.slice.noLog}</pre>
            </details>
          )}
        </Notice>
      )}
      {!mounted ? (
        <Button large kind="main" onClick={() => open({ name: "spools" })}>
          {t.spools.choose}
        </Button>
      ) : !view.engine.ready ? (
        <>
          <p>{t.engine.missing}</p>
          <Button large kind="main" onClick={() => open({ name: "engine" })}>
            {t.engine.install(null)}
          </Button>
        </>
      ) : (
        <Button
          large
          kind="main"
          disabled={!items.length || items.some((item) => !item.fits)}
          onClick={() => act({ do: "slice" })}
        >
          {t.slice.start}
        </Button>
      )}
    </footer>
  );
}

export function Prepare(props: {
  theme: "light" | "dark";
  goCheck: () => void;
  openFile: () => void;
}) {
  const { view, catalogue, act, open, mounted, speech } = useBuse();
  const { t, language } = useSpeech();
  const [chosen, setChosen] = useState<number | null>(null);
  const [laying, setLaying] = useState(false);
  const { plate, slicing } = view;
  const { items } = plate;
  const item = items.find((item) => item.id === chosen) ?? (items.length === 1 ? items[0] : undefined);
  const current = slicing.result?.seconds;
  const extra = (quality: Quality) => {
    const other = slicing.others[quality]?.seconds;
    return quality !== plate.quality && other !== undefined && current !== undefined
      ? difference(other - current, language)
      : null;
  };
  return (
    <main className="prepare">
      <section className="stage" aria-label={t.plate.parts}>
        <div className="bar">
          <Button icon={items.length ? "plus" : "open"} onClick={props.openFile}>
            {items.length ? t.plate.add : t.plate.open}
          </Button>
          {items.length > 0 && (
            <Button kind="quiet" onClick={() => act({ do: "clear" })}>
              {t.plate.clear}
            </Button>
          )}
          {plate.canRestore && (
            <Button kind="quiet" icon="undo" onClick={() => act({ do: "restore" })}>
              {t.plate.restore}
            </Button>
          )}
          {items.length > 1 && (
            <select
              aria-label={t.plate.parts}
              value={item?.id ?? ""}
              onChange={(event) => setChosen(Number(event.target.value))}
            >
              {!item && <option value="">{t.plate.parts}</option>}
              {items.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ))}
            </select>
          )}
        </div>
        <div className="view">
          <Plate
            items={items}
            volume={catalogue.volume}
            spool={mounted}
            theme={props.theme}
            selected={item?.id ?? null}
            laying={laying}
            actions={{
              select: setChosen,
              move: (id, transform) => void act({ do: "move", id, transform }),
              remove: (id) => void act({ do: "remove", id }),
              laid: () => setLaying(false),
            }}
          />
          {!items.length && <p className="drop">{t.plate.drop}</p>}
          {laying && <p className="drop">{t.plate.layHint}</p>}
        </div>
        {items
          .filter((item) => !item.fits)
          .map((item) => (
            <Notice key={item.id} level="block">
              <p>{t.plate.tooBig(item.name)}</p>
            </Notice>
          ))}
        {item && <PartTools key={item.id} item={item} laying={laying} setLaying={setLaying} />}
        <FileNotes />
      </section>
      <section className="column" aria-label={t.moments.prepare}>
        <div className="scroll">
          <div className="spool">
            <h2>{t.spools.title}</h2>
            {mounted ? (
              <p className="mounted">
                <Swatch spool={mounted} />
                <span>
                  <strong>{spoolName(speech, mounted)}</strong>
                  <small>{t.spools.left(weight(mounted.remaining, language))}</small>
                </span>
                <Button onClick={() => open({ name: "spools" })}>{t.spools.change}</Button>
              </p>
            ) : (
              <p className="mounted">
                <span>{t.spools.none}</span>
                <Button onClick={() => open({ name: "spools" })}>{t.spools.choose}</Button>
              </p>
            )}
          </div>
          <Choices
            title={t.quality.title}
            value={plate.quality}
            options={QUALITIES.map((value) => ({
              value,
              name: t.quality.names[value],
              about: t.quality.about[value],
              extra: extra(value),
            }))}
            onChange={(quality) => act({ do: "setQuality", quality })}
          />
          <Choices
            title={t.hold.title}
            value={plate.hold}
            options={[
              { value: "auto", name: t.hold.auto, about: t.hold.autoAbout },
              { value: "brim", name: t.hold.brim, about: t.hold.brimAbout },
            ]}
            onChange={(hold) => act({ do: "setHold", hold })}
          />
          <button type="button" className="link" onClick={() => open({ name: "settings" })}>
            {t.settings.open}
            {plate.changes.length > 0 && <small>{t.settings.count(plate.changes.length)}</small>}
          </button>
        </div>
        <Slicing goCheck={props.goCheck} />
      </section>
    </main>
  );
}
