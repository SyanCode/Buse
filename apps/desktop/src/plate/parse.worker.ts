import { parseStl } from "./parse";

/** Large meshes are read here, so the window never freezes. */
onmessage = ({ data }: MessageEvent<{ hash: string; file: ArrayBuffer }>) => {
  const shape = parseStl(data.file);
  postMessage({ hash: data.hash, shape }, { transfer: [shape.positions.buffer] });
};
