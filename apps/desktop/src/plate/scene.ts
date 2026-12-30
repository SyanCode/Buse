import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { Item, Quaternion, Transform, Triple } from "../bridge";
import type { Shape } from "./parse";

export interface Colors {
  ground: string;
  plate: string;
  line: string;
  edge: string;
  accent: string;
  bad: string;
  part: string;
  transparent: boolean;
}

export interface Actions {
  select(id: number | null): void;
  move(id: number, transform: Transform): void;
  laid(): void;
}

interface Part {
  item: Item;
  mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
  extent: { x: number; y: number };
}

const DOWN = new THREE.Vector3(0, 0, -1);
const STEP = Math.PI / 4;

const turned = (rotation: Quaternion, by: THREE.Quaternion): Quaternion =>
  by.multiply(new THREE.Quaternion(...rotation)).normalize().toArray() as Quaternion;

/** Turns by 45° around an axis of the plate. */
export function turn(rotation: Quaternion, axis: "x" | "y" | "z", angle = STEP): Quaternion {
  const direction = new THREE.Vector3(+(axis === "x"), +(axis === "y"), +(axis === "z"));
  return turned(rotation, new THREE.Quaternion().setFromAxisAngle(direction, angle));
}

/** Turns so that a face, given by its direction, lies on the plate. */
export const layOn = (rotation: Quaternion, normal: Triple): Quaternion =>
  turned(rotation, new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(...normal), DOWN));

/** Where a part goes around its origin once turned and scaled. */
export function extent(positions: Float32Array, { rotation, scale }: Transform) {
  const m = new THREE.Matrix4().makeRotationFromQuaternion(new THREE.Quaternion(...rotation));
  const [a, b, c, , d, e, f, , g, h, i] = m.elements;
  let [west, east, south, north, low] = [Infinity, -Infinity, Infinity, -Infinity, Infinity];
  for (let at = 0; at < positions.length; at += 3) {
    const [px, py, pz] = [positions[at]!, positions[at + 1]!, positions[at + 2]!];
    const x = a * px + d * py + g * pz;
    const y = b * px + e * py + h * pz;
    const z = c * px + f * py + i * pz;
    if (x < west) west = x;
    if (x > east) east = x;
    if (y < south) south = y;
    if (y > north) north = y;
    if (z < low) low = z;
  }
  return {
    /** The middle of its base, from its origin. */
    x: ((west + east) / 2) * scale,
    y: ((south + north) / 2) * scale,
    lowest: low * scale,
  };
}

/** The plate in 3D. It draws only when something changed. */
export class Scene {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly camera = new THREE.PerspectiveCamera(35, 1, 1, 3000);
  private readonly scene = new THREE.Scene();
  private readonly controls: OrbitControls;
  private readonly plate: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>;
  private readonly grid: THREE.LineSegments<THREE.BufferGeometry, THREE.LineBasicMaterial>;
  private readonly border: THREE.LineLoop<THREE.BufferGeometry, THREE.LineBasicMaterial>;
  private readonly frame = new THREE.Box3Helper(new THREE.Box3());
  private readonly material = new THREE.MeshLambertMaterial({
    flatShading: true,
    side: THREE.DoubleSide,
  });
  private readonly shapes = new Map<string, THREE.BufferGeometry>();
  private readonly parts = new Map<number, Part>();
  private readonly watcher: ResizeObserver;
  private colors: Colors | null = null;
  private selected: number | null = null;
  private laying = false;
  private waiting = 0;
  private drag: { part: Part; plane: THREE.Plane; from: THREE.Vector3; moved: boolean } | null =
    null;
  /** Where an empty click started: a longer move turns the view instead. */
  private press: { x: number; y: number } | null = null;

  /** Throws when the computer has no usable 3D. */
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly volume: Triple,
    private readonly actions: Actions,
  ) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
    this.camera.up.set(0, 0, 1);
    const [width, depth] = volume;
    const light = new THREE.DirectionalLight(0xffffff, 1.9);
    light.position.set(-0.6, 0.9, 1);
    this.camera.add(light, light.target);
    light.target.position.set(0, 0, -1);
    this.scene.add(this.camera, new THREE.HemisphereLight(0xffffff, 0x8a8a8a, 1.5));

    this.plate = new THREE.Mesh(
      new THREE.PlaneGeometry(width, depth).translate(width / 2, depth / 2, -0.05),
      new THREE.MeshBasicMaterial({ polygonOffset: true, polygonOffsetFactor: 1 }),
    );
    const lines: THREE.Vector3[] = [];
    for (let at = 10; at < width; at += 10) {
      lines.push(new THREE.Vector3(at, 0, 0), new THREE.Vector3(at, depth, 0));
      lines.push(new THREE.Vector3(0, at, 0), new THREE.Vector3(width, at, 0));
    }
    this.grid = new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(lines),
      new THREE.LineBasicMaterial(),
    );
    const corners = [
      [0, 0],
      [width, 0],
      [width, depth],
      [0, depth],
    ].map(([x, y]) => new THREE.Vector3(x, y, 0));
    this.border = new THREE.LineLoop(
      new THREE.BufferGeometry().setFromPoints(corners),
      new THREE.LineBasicMaterial(),
    );
    this.frame.visible = false;
    this.scene.add(this.plate, this.grid, this.border, this.frame);

    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.minDistance = 60;
    this.controls.maxDistance = 900;
    this.controls.maxPolarAngle = Math.PI * 0.55;
    this.controls.addEventListener("change", this.draw);
    this.home();

    canvas.addEventListener("pointerdown", this.pointerDown, { capture: true });
    canvas.addEventListener("pointermove", this.pointerMove);
    canvas.addEventListener("pointerup", this.pointerUp);
    canvas.addEventListener("pointercancel", this.pointerUp);
    this.watcher = new ResizeObserver(this.resize);
    this.watcher.observe(canvas.parentElement!);
  }

  private home() {
    const [width, depth] = this.volume;
    this.camera.position.set(width * 0.5 - 130, -270, 250);
    this.controls.target.set(width / 2, depth / 2 - 4, 14);
    this.controls.update();
  }

  private readonly resize = () => {
    const { clientWidth, clientHeight } = this.canvas.parentElement!;
    if (!clientWidth || !clientHeight) return;
    this.renderer.setSize(clientWidth, clientHeight);
    this.camera.aspect = clientWidth / clientHeight;
    // In a narrow window, the whole plate still shows.
    this.camera.fov = this.camera.aspect < 1.2 ? 35 * (1.2 / this.camera.aspect) : 35;
    this.camera.updateProjectionMatrix();
    this.renderer.render(this.scene, this.camera);
  };

  readonly draw = () => {
    this.waiting ||= requestAnimationFrame(() => {
      this.waiting = 0;
      this.renderer.render(this.scene, this.camera);
    });
  };

  paint(colors: Colors) {
    this.colors = colors;
    this.scene.background = new THREE.Color(colors.ground);
    this.plate.material.color.set(colors.plate);
    this.grid.material.color.set(colors.line);
    this.border.material.color.set(colors.edge);
    this.material.color.set(colors.part);
    const see = colors.transparent;
    if (this.material.transparent !== see) this.material.needsUpdate = true;
    this.material.transparent = see;
    this.material.opacity = see ? 0.45 : 1;
    this.material.depthWrite = !see;
    this.outline();
  }

  has = (model: string) => this.shapes.has(model);

  addShape(model: string, { positions, min, max }: Shape) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.boundingBox = new THREE.Box3(new THREE.Vector3(...min), new THREE.Vector3(...max));
    geometry.boundingSphere = geometry.boundingBox.getBoundingSphere(new THREE.Sphere());
    this.shapes.set(model, geometry);
  }

  /** Shows these parts. Those whose shape has not arrived yet are left out. */
  show(items: Item[], selected: number | null, laying: boolean) {
    this.selected = selected;
    this.laying = laying;
    this.canvas.style.cursor = laying ? "crosshair" : "";
    const known = new Set(items.map((item) => item.id));
    for (const [id, part] of this.parts) {
      if (!known.has(id)) {
        this.scene.remove(part.mesh);
        this.parts.delete(id);
      }
    }
    for (const item of items) {
      const geometry = this.shapes.get(item.model);
      if (!geometry) continue;
      let part = this.parts.get(item.id);
      if (!part) {
        part = { item, mesh: new THREE.Mesh(geometry, this.material), extent: { x: 0, y: 0 } };
        this.parts.set(item.id, part);
        this.scene.add(part.mesh);
        this.place(part, item, true);
      } else if (this.drag?.part !== part) {
        this.place(part, item, false);
      }
    }
    const used = new Set(items.map((item) => item.model));
    for (const [model, geometry] of this.shapes) {
      if (!used.has(model)) {
        geometry.dispose();
        this.shapes.delete(model);
      }
    }
    this.outline();
  }

  private place(part: Part, item: Item, fresh: boolean) {
    const { rotation, scale, x, y } = item.transform;
    const { mesh } = part;
    const before = part.item.transform;
    const reshaped =
      fresh || scale !== before.scale || rotation.some((v, i) => v !== before.rotation[i]);
    part.item = item;
    mesh.quaternion.set(...rotation);
    mesh.scale.setScalar(scale);
    mesh.position.x = x;
    mesh.position.y = y;
    if (reshaped) {
      const positions = mesh.geometry.getAttribute("position").array as Float32Array;
      const { lowest, ...middle } = extent(positions, item.transform);
      mesh.position.z = -lowest;
      part.extent = middle;
    }
  }

  /** A box around the chosen part, and in the alert colour around one that does not fit. */
  private outline() {
    const chosen = this.selected === null ? undefined : this.parts.get(this.selected);
    const part = chosen ?? [...this.parts.values()].find(({ item }) => !item.fits);
    this.frame.visible = part !== undefined;
    if (part && this.colors) {
      const [width, depth, height] = part.item.size;
      const x = part.mesh.position.x + part.extent.x;
      const y = part.mesh.position.y + part.extent.y;
      this.frame.box.min.set(x - width / 2, y - depth / 2, 0);
      this.frame.box.max.set(x + width / 2, y + depth / 2, height);
      const material = this.frame.material as THREE.LineBasicMaterial;
      material.color.set(part.item.fits ? this.colors.accent : this.colors.bad);
    }
    this.draw();
  }

  private partOf(mesh: THREE.Object3D): Part | undefined {
    return [...this.parts.values()].find((part) => part.mesh === mesh);
  }

  private ray(event: PointerEvent): THREE.Raycaster {
    const { left, top, width, height } = this.canvas.getBoundingClientRect();
    const point = new THREE.Vector2(
      ((event.clientX - left) / width) * 2 - 1,
      1 - ((event.clientY - top) / height) * 2,
    );
    const caster = new THREE.Raycaster();
    caster.setFromCamera(point, this.camera);
    return caster;
  }

  private readonly pointerDown = (event: PointerEvent) => {
    if (event.button !== 0) return;
    this.press = { x: event.clientX, y: event.clientY };
    const meshes = [...this.parts.values()].map((part) => part.mesh);
    const [hit] = this.ray(event).intersectObjects(meshes, false);
    const part = hit && this.partOf(hit.object);
    if (!part) return;
    this.controls.enabled = false;
    if (this.laying) {
      const normal = hit.face!.normal.clone().transformDirection(part.mesh.matrixWorld);
      // Some files have faces turned inside out: the one looked at faces the viewer.
      if (normal.dot(this.ray(event).ray.direction) > 0) normal.negate();
      const rotation = layOn(part.item.transform.rotation, normal.toArray() as Triple);
      this.actions.select(part.item.id);
      this.actions.move(part.item.id, { ...part.item.transform, rotation });
      this.actions.laid();
      return;
    }
    this.actions.select(part.item.id);
    this.canvas.setPointerCapture(event.pointerId);
    const plane = new THREE.Plane(new THREE.Vector3(0, 0, 1), -hit.point.z);
    this.drag = { part, plane, from: hit.point.clone().sub(part.mesh.position), moved: false };
  };

  private readonly pointerMove = (event: PointerEvent) => {
    if (!this.drag) return;
    const { part, plane, from } = this.drag;
    const far = Math.hypot(event.clientX - this.press!.x, event.clientY - this.press!.y) > 3;
    if (!this.drag.moved && !far) return;
    this.drag.moved = true;
    const point = this.ray(event).ray.intersectPlane(plane, new THREE.Vector3());
    if (!point) return;
    const [width, depth] = this.volume;
    part.mesh.position.x = THREE.MathUtils.clamp(point.x - from.x, 0, width);
    part.mesh.position.y = THREE.MathUtils.clamp(point.y - from.y, 0, depth);
    this.outline();
  };

  private readonly pointerUp = (event: PointerEvent) => {
    this.controls.enabled = true;
    const press = this.press;
    this.press = null;
    if (!this.drag) {
      const still = press && Math.hypot(event.clientX - press.x, event.clientY - press.y) < 3;
      if (still && event.type === "pointerup" && !this.laying) this.actions.select(null);
      return;
    }
    const { part, moved } = this.drag;
    this.drag = null;
    if (moved) {
      const { x, y } = part.mesh.position;
      this.actions.move(part.item.id, { ...part.item.transform, x, y });
    }
  };

  dispose() {
    cancelAnimationFrame(this.waiting);
    this.watcher.disconnect();
    this.controls.dispose();
    this.canvas.removeEventListener("pointerdown", this.pointerDown, { capture: true });
    this.canvas.removeEventListener("pointermove", this.pointerMove);
    this.canvas.removeEventListener("pointerup", this.pointerUp);
    this.canvas.removeEventListener("pointercancel", this.pointerUp);
    this.shapes.forEach((geometry) => geometry.dispose());
    this.renderer.dispose();
  }
}
