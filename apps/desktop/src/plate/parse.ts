export interface Shape {
  /** Nine numbers per triangle, in mm. */
  positions: Float32Array<ArrayBuffer>;
  min: [number, number, number];
  max: [number, number, number];
}

/** Reads the binary STL the core sends. The core already refused anything malformed. */
export function parseStl(file: ArrayBuffer): Shape {
  const view = new DataView(file);
  const count = view.getUint32(80, true);
  const positions = new Float32Array(count * 9);
  const min: Shape["min"] = [Infinity, Infinity, Infinity];
  const max: Shape["max"] = [-Infinity, -Infinity, -Infinity];
  for (let triangle = 0; triangle < count; triangle++) {
    const start = 84 + triangle * 50 + 12;
    for (let index = 0; index < 9; index++) {
      const value = view.getFloat32(start + index * 4, true);
      positions[triangle * 9 + index] = value;
      const axis = (index % 3) as 0 | 1 | 2;
      if (value < min[axis]) min[axis] = value;
      if (value > max[axis]) max[axis] = value;
    }
  }
  return { positions, min, max };
}
