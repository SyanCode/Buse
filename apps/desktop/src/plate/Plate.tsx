import { useEffect, useRef, useState } from "react";
import { shown } from "../accent";
import { getModel, type Item, type Spool, type Transform, type Triple } from "../bridge";
import { useSpeech } from "../text";
import type { Shape } from "./parse";
import { Scene, turn, type Actions } from "./scene";

function loadShapes(arrived: (hash: string, shape: Shape) => void) {
  const worker = new Worker(new URL("./parse.worker.ts", import.meta.url), { type: "module" });
  const asked = new Set<string>();
  worker.onmessage = ({ data }: MessageEvent<{ hash: string; shape: Shape }>) => {
    asked.delete(data.hash);
    arrived(data.hash, data.shape);
  };
  return {
    load(hash: string) {
      if (asked.has(hash)) return;
      asked.add(hash);
      void getModel(hash).then((file) => {
        // Empty when the part left the plate meanwhile.
        if (file.byteLength) worker.postMessage({ hash, file }, [file]);
        else asked.delete(hash);
      });
    },
    stop: () => worker.terminate(),
  };
}

export function Plate(props: {
  items: Item[];
  volume: Triple;
  spool: Spool | null;
  theme: "light" | "dark";
  selected: number | null;
  laying: boolean;
  actions: Actions & { remove: (id: number) => void };
}) {
  const { t } = useSpeech();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [scene, setScene] = useState<Scene | null>(null);
  const [failed, setFailed] = useState(false);
  const [arrived, setArrived] = useState(0);
  const shapes = useRef<ReturnType<typeof loadShapes>>(null);
  const actions = useRef(props.actions);
  actions.current = props.actions;

  useEffect(() => {
    let scene: Scene;
    try {
      scene = new Scene(canvas.current!, props.volume, {
        select: (id) => actions.current.select(id),
        move: (id, transform) => actions.current.move(id, transform),
        laid: () => actions.current.laid(),
      });
    } catch {
      setFailed(true);
      return;
    }
    const loader = loadShapes((hash, shape) => {
      scene.addShape(hash, shape);
      setArrived((count) => count + 1);
    });
    shapes.current = loader;
    setScene(scene);
    return () => {
      loader.stop();
      scene.dispose();
    };
    // The volume never changes while the window lives.
  }, []);

  useEffect(() => {
    const style = getComputedStyle(document.documentElement);
    const token = (name: string) => style.getPropertyValue(`--${name}`).trim();
    scene?.paint({
      ground: token("ground"),
      plate: token("surface"),
      line: token("line"),
      edge: token("edge"),
      accent: token("accent"),
      bad: token("bad"),
      part: shown(props.spool?.color ?? "a4a8aa"),
      transparent: props.spool?.transparent ?? false,
    });
  }, [scene, props.theme, props.spool?.color, props.spool?.transparent]);

  useEffect(() => {
    if (!scene) return;
    for (const { model } of props.items) if (!scene.has(model)) shapes.current?.load(model);
    scene.show(props.items, props.selected, props.laying);
  }, [scene, props.items, props.selected, props.laying, arrived]);

  const item = props.items.find((item) => item.id === props.selected);
  const move = (change: Partial<Transform>) =>
    item && props.actions.move(item.id, { ...item.transform, ...change });

  if (failed) return <p className="empty">{t.plate.noGraphics}</p>;
  return (
    <canvas
      ref={canvas}
      className="plate"
      tabIndex={0}
      role="application"
      aria-label={t.plate.label}
      onKeyDown={(event) => {
        if (!item) return;
        const { x, y, rotation } = item.transform;
        const step = event.shiftKey ? 10 : 1;
        const keys: Record<string, () => void> = {
          ArrowLeft: () => move({ x: x - step }),
          ArrowRight: () => move({ x: x + step }),
          ArrowUp: () => move({ y: y + step }),
          ArrowDown: () => move({ y: y - step }),
          r: () => move({ rotation: turn(rotation, "z") }),
          Delete: () => props.actions.remove(item.id),
        };
        const run = keys[event.key];
        if (!run) return;
        event.preventDefault();
        run();
      }}
    />
  );
}
