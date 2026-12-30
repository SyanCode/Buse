import { useState } from "react";
import type { Material, Spool } from "../bridge";
import { weight } from "../format";
import { spoolName, useBuse } from "../store";
import { useSpeech } from "../text";
import { Button, Field, Select, Sheet, Swatch, Switch } from "../ui";

const NEW: Spool = {
  id: 0,
  material: "pla",
  brand: "",
  colorName: "",
  color: "8A8D8F",
  transparent: false,
  remaining: 1000,
  nozzle: null,
};

function SpoolForm({ spool, done }: { spool: Spool; done: () => void }) {
  const { catalogue, act } = useBuse();
  const { t } = useSpeech();
  const [draft, setDraft] = useState(spool);
  const [remaining, setRemaining] = useState(String(Math.round(spool.remaining)));
  const [nozzle, setNozzle] = useState(spool.nozzle?.toString() ?? "");
  const set = (change: Partial<Spool>) => setDraft((draft) => ({ ...draft, ...change }));
  const { heat } = catalogue.materials.find(({ id }) => id === draft.material)!;
  const badHeat = nozzle !== "" && !(+nozzle >= heat.nozzleMin && +nozzle <= heat.nozzleMax);
  const badWeight = !(+remaining >= 0 && remaining !== "");
  const save = async () => {
    const saved = await act({
      do: "saveSpool",
      spool: { ...draft, remaining: +remaining, nozzle: nozzle ? Math.round(+nozzle) : null },
    });
    if (saved !== undefined) done();
  };
  return (
    <form
      className="stack"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <h3>{spool.id ? t.spools.editTitle : t.spools.addTitle}</h3>
      <Select<Material>
        label={t.spools.material}
        value={draft.material}
        options={catalogue.materials.map(({ id }) => [id, t.material[id]])}
        onChange={(material) => {
          set({ material });
          setNozzle("");
        }}
      />
      <Field label={t.spools.brand} value={draft.brand} onChange={(brand) => set({ brand })} />
      <fieldset className="colors">
        <legend>{t.spools.color}</legend>
        <div>
          {t.spools.presets.map(([colorName, color]) => (
            <label key={color} title={colorName}>
              <input
                type="radio"
                name="color"
                aria-label={colorName}
                checked={!draft.transparent && draft.color === color}
                onChange={() => set({ color, colorName, transparent: false })}
              />
              <Swatch spool={{ color, transparent: false }} />
            </label>
          ))}
          <input
            type="color"
            aria-label={t.spools.color}
            value={`#${draft.color.toLowerCase()}`}
            onChange={(event) => set({ color: event.target.value.slice(1).toUpperCase() })}
          />
        </div>
      </fieldset>
      <Field
        label={t.spools.colorName}
        value={draft.colorName}
        onChange={(colorName) => set({ colorName })}
      />
      <Switch
        label={t.spools.transparent}
        checked={draft.transparent}
        onChange={(transparent) => set({ transparent })}
      />
      <Field
        label={t.spools.remaining}
        type="number"
        min={0}
        value={remaining}
        onChange={setRemaining}
        invalid={badWeight}
      />
      <Field
        label={t.spools.nozzle}
        type="number"
        min={heat.nozzleMin}
        max={heat.nozzleMax}
        value={nozzle}
        placeholder={t.spools.nozzleDefault(heat.nozzle)}
        hint={t.spools.nozzleRange(heat.nozzleMin, heat.nozzleMax)}
        invalid={badHeat}
        onChange={setNozzle}
      />
      <div className="row">
        <button type="submit" className="button main" disabled={badHeat || badWeight}>
          {t.save}
        </button>
        <Button onClick={done}>{t.cancel}</Button>
      </div>
    </form>
  );
}

export function Spools({ mountedNow }: { mountedNow?: () => void }) {
  const buse = useBuse();
  const { view, act, speech } = buse;
  const { t, language } = useSpeech();
  const [editing, setEditing] = useState<Spool | null>(null);
  const [removing, setRemoving] = useState<Spool | null>(null);
  if (editing) return <SpoolForm spool={editing} done={() => setEditing(null)} />;
  return (
    <div className="stack">
      {!view.spools.length && <p>{t.spools.empty}</p>}
      <ul className="spools">
        {view.spools.map((spool) => {
          const mounted = spool.id === view.mounted?.id;
          return (
            <li key={spool.id}>
              <Swatch spool={spool} />
              <div>
                <strong>{spoolName(speech, spool)}</strong>
                <small>
                  {[spool.brand, t.spools.left(weight(spool.remaining, language))]
                    .filter(Boolean)
                    .join(" · ")}
                </small>
              </div>
              <div className="row">
                {mounted ? (
                  <span className="tag">{t.spools.mounted}</span>
                ) : (
                  <Button
                    onClick={async () => {
                      const done = await act({ do: "mount", id: spool.id });
                      if (done !== undefined) mountedNow?.();
                    }}
                  >
                    {t.spools.mount}
                  </Button>
                )}
                <Button kind="quiet" onClick={() => setEditing(spool)}>
                  {t.spools.edit}
                </Button>
                <Button kind="quiet" onClick={() => setRemoving(spool)}>
                  {t.remove}
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
      <div className="row">
        <Button
          icon="plus"
          kind={view.spools.length ? "plain" : "main"}
          onClick={() => setEditing(NEW)}
        >
          {t.spools.add}
        </Button>
      </div>
      {removing && (
        <Sheet
          center
          title={t.spools.confirmRemove(spoolName(speech, removing))}
          onClose={() => setRemoving(null)}
        >
          <div className="row">
            <Button
              kind="danger"
              onClick={async () => {
                await act({ do: "removeSpool", id: removing.id });
                setRemoving(null);
              }}
            >
              {t.remove}
            </Button>
            <Button onClick={() => setRemoving(null)}>{t.cancel}</Button>
          </div>
        </Sheet>
      )}
    </div>
  );
}
