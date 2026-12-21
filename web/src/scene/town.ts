/**
 * The miniature: one funeral company and its town at night, built from code.
 * One unit is about two metres. The hero runs it live; src/stills.ts photographs it for posters and share images.
 */
import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { mulberry } from "../model/random";

type V3 = [number, number, number];
export interface Look {
  from: V3;
  to: V3;
  fov: number;
  /** Moves the picture inside its frame, as a share of the width and height. */
  shift?: [number, number];
}
/** Cameras. `day` lifts the moonlight for pictures that need more shape. */
export const looks = {
  hero: { from: [-7, 29, 64], to: [17, 1.5, -6], fov: 31, shift: [0.12, -0.05] },
  heroTall: { from: [2, 34, 62], to: [19, 0.5, -5], fov: 33, shift: [0, 0.01] },
  company: { from: [-9, 7.5, 33], to: [9.5, 2.6, 3], fov: 34 },
  door: { from: [29.5, 3.6, 25], to: [35.2, 3.3, 4], fov: 33 },
  cooler: { from: [14.4, 7.2, 18.5], to: [21.9, 0.9, 3], fov: 32 },
  cemetery: { from: [17, 13.5, 2], to: [42, 5.5, -37], fov: 36 },
  office: { from: [17.2, 5.2, 13.2], to: [15.2, 1.1, 2.6], fov: 34 },
  street: { from: [-27, 12, 29], to: [2, 1, -8], fov: 33 },
  plan: { from: [-16, 74, 52], to: [4, 0, -14], fov: 34 },
} satisfies Record<string, Look>;
export type LookId = keyof typeof looks;

/** Everything that moves. */
export interface Live {
  bays: number;
  occupied: number;
  /** One entry per crew: null while parked, otherwise a place, how far along the road (0 to 1), and the direction. */
  vans: ({ place: string; along: number; back: boolean } | null)[];
  /** Places where a family is waiting. */
  waiting: string[];
}

const INK = 0x07090d;
/** The haze at the horizon. */
const HAZE = new THREE.Color(0x141826);
const WARM = new THREE.Color(1, 0.7, 0.36);

/* ---------- The land ---------- */
const hillAt = (x: number, z: number) => {
  const d = ((x - 40) / 27) ** 2 + ((z + 34) / 19) ** 2;
  return 7.5 * Math.exp(-d * 1.5);
};
const far = (x: number, z: number) => Math.max(0, (Math.hypot(x, z * 1.1) - 70) / 60) ** 1.6 * 2.6 * (0.6 + 0.4 * Math.sin(x * 0.07 + 1) * Math.cos(z * 0.05));
const ground = (x: number, z: number) => hillAt(x, z) + far(x, z);

/** Streets: two families of straight roads. */
const ACROSS = [18, -6, -24, -43];
const ALONG = [-54, -37, -20, -2];
const spots: Record<string, V3> = {
  hospital: [-28.5, 0, -15],
  hospice: [-11, 0, -34],
  nursing: [-11, 0, 6],
  home: [-28, 0, -34],
  examiner: [-46, 0, -33],
  garage: [11.8, 0, 14.2],
  care: [6, 0, 6],
  cooler: [21.6, 0, 3.2],
  crematory: [37, 0, 4],
  cemetery: [40, 0, -32],
  grave: [31, 0, -21],
  office: [14.8, 0, 6],
};
/** Road corners from the forecourt to each place's door. */
const roads: Record<string, [number, number][]> = {
  hospital: [[11.8, 15], [11.8, 18], [-2, 18], [-2, -6], [-28.5, -6], [-28.5, -9]],
  hospice: [[11.8, 15], [11.8, 18], [-2, 18], [-2, -24], [-11, -24], [-11, -28]],
  nursing: [[11.8, 15], [11.8, 18], [-11, 18], [-11, 12]],
  home: [[11.8, 15], [11.8, 18], [-20, 18], [-20, -24], [-28, -24], [-28, -28]],
  examiner: [[11.8, 15], [11.8, 18], [-37, 18], [-37, -24], [-46, -24], [-46, -27]],
};

export function createTown(canvas: HTMLCanvasElement, options: { bloom: boolean; shadows: boolean; samples?: number }) {
  const random = mulberry(41);
  const pick = <T>(list: T[]) => list[Math.floor(random() * list.length)]!;
  const between = (a: number, b: number) => a + (b - a) * random();

  const renderer = new THREE.WebGLRenderer({ canvas, antialias: !options.bloom, alpha: false, powerPreference: "high-performance" });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.12;
  renderer.shadowMap.enabled = options.shadows;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(INK);
  scene.fog = new THREE.Fog(HAZE, 62, 190);
  const camera = new THREE.PerspectiveCamera(30, 1.6, 1, 400);

  /* ---------- Materials ---------- */
  const solid = (color: number, roughness = 0.85, metalness = 0) => new THREE.MeshStandardMaterial({ color, roughness, metalness });
  const lit = (r: number, g: number, b: number) => new THREE.MeshBasicMaterial({ color: new THREE.Color(r, g, b), fog: true });
  const mat = {
    road: solid(0x1a1f27, 0.94),
    paving: solid(0x2b2f35, 0.9),
    kerb: solid(0x464c56, 0.9),
    wallA: solid(0x59616c),
    wallB: solid(0x6b6358),
    wallC: solid(0x505f5a),
    wallD: solid(0x746f69),
    white: solid(0x9da2a8, 0.75),
    cream: solid(0xb7ab97, 0.75),
    brick: solid(0x6b584f, 0.92),
    roofA: solid(0x262b33, 0.8),
    roofB: solid(0x35302e, 0.8),
    roofC: solid(0x2a3431, 0.8),
    glass: solid(0x202b3a, 0.25, 0.2),
    line: lit(0.2, 0.19, 0.16),
    grout: solid(0x565f68, 0.8),
    frame: solid(0x2b2620, 0.7),
    floor: solid(0x8c7f6c, 0.7),
    tile: solid(0x7b848c, 0.6),
    wood: solid(0x5a3d28, 0.6),
    steel: solid(0x7d8894, 0.35, 0.6),
    stone: solid(0x8d929b, 0.8),
    stoneB: solid(0x6e747e, 0.85),
    dark: solid(0x0e1115, 0.7),
    ink: lit(0.012, 0.05, 0.055),
    trunk: solid(0x2c231c),
    van: solid(0x39424f, 0.32, 0.35),
    win: lit(1.25, 0.62, 0.17),
    winDim: lit(0.5, 0.25, 0.085),
    winCool: lit(0.42, 0.66, 0.95),
    lamp: lit(3.4, 2.2, 1.05),
    flame: lit(4.2, 1.75, 0.5),
    screen: lit(0.16, 0.72, 0.66),
    tail: lit(2.4, 0.16, 0.12),
  };
  type Mat = keyof typeof mat;

  /* ---------- A kit of parts, merged by material ---------- */
  const batches = new Map<Mat, THREE.BufferGeometry[]>();
  const m4 = new THREE.Matrix4();
  const quat = new THREE.Quaternion();
  const up = new THREE.Vector3(0, 1, 0);
  const place = (x: number, y: number, z: number, turn = 0, s: V3 = [1, 1, 1]) =>
    m4.compose(new THREE.Vector3(x, y, z), quat.setFromAxisAngle(up, turn), new THREE.Vector3(...s)).clone();
  /** A frame of reference: parts of a building are given relative to its own middle and turn. */
  let frame = new THREE.Matrix4();
  const at = (x: number, z: number, turn: number, build: () => void, y = ground(x, z)) => {
    const outer = frame;
    frame = outer.clone().multiply(place(x, y, z, turn));
    build();
    frame = outer;
  };
  const add = (geometry: THREE.BufferGeometry, matrix: THREE.Matrix4, m: Mat) => {
    const g = geometry.index ? geometry.toNonIndexed() : geometry.clone();
    for (const name of Object.keys(g.attributes)) if (name !== "position" && name !== "normal") g.deleteAttribute(name);
    g.applyMatrix4(frame.clone().multiply(matrix));
    const list = batches.get(m);
    if (list) list.push(g);
    else batches.set(m, [g]);
  };
  const cube = new THREE.BoxGeometry(1, 1, 1);
  const pane = new THREE.PlaneGeometry(1, 1);
  const tube = new THREE.CylinderGeometry(1, 1, 1, 14);
  const box = (x: number, y: number, z: number, w: number, h: number, d: number, m: Mat) => add(cube, place(x, y + h / 2, z, 0, [w, h, d]), m);
  const post = (x: number, y: number, z: number, r: number, h: number, m: Mat) => add(tube, place(x, y + h / 2, z, 0, [r, h, r]), m);
  /** A glowing pane on a wall that faces `turn`. */
  const win = (x: number, y: number, z: number, w: number, h: number, turn: number, m: Mat = "win") => add(pane, place(x, y, z, turn, [w, h, 1]), m);
  const prism = (() => {
    // A gable roof one unit long, wide and high, ridge along x.
    const [l, r, t] = [-0.5, 0.5, 1];
    const p = [
      [l, 0, r, r, 0, r, r, t, 0, l, 0, r, r, t, 0, l, t, 0],
      [r, 0, l, l, 0, l, l, t, 0, r, 0, l, l, t, 0, r, t, 0],
      [l, 0, l, l, 0, r, l, t, 0],
      [r, 0, r, r, 0, l, r, t, 0],
    ].flat();
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
    g.computeVertexNormals();
    return g;
  })();
  const gable = (x: number, y: number, z: number, w: number, d: number, h: number, m: Mat, turn = 0) => add(prism, place(x, y, z, turn, [w, h, d]), m);

  /* ---------- Lights that glow: one draw for all of them ---------- */
  const glows: { at: V3; color: THREE.Color; size: number }[] = [];
  const pools: { at: V3; size: number; color: THREE.Color }[] = [];
  const world = new THREE.Vector3();
  const glow = (x: number, y: number, z: number, size: number, color = WARM, strength = 1) => {
    world.set(x, y, z).applyMatrix4(frame);
    glows.push({ at: [world.x, world.y, world.z], color: color.clone().multiplyScalar(strength), size });
  };
  const pool = (x: number, z: number, size: number, color = WARM, strength = 1, y = 0.07) => {
    world.set(x, y, z).applyMatrix4(frame);
    pools.push({ at: [world.x, world.y, world.z], size, color: color.clone().multiplyScalar(strength) });
  };
  const lampPost = (x: number, z: number, h = 2.3, strength = 1) => {
    if (!options.bloom) strength *= 1.25;
    const y = ground(x, z);
    post(x, y, z, 0.05, h, "dark");
    box(x, y + h, z, 0.24, 0.12, 0.24, "lamp");
    glow(x, y + h, z, 1.5, WARM, 0.6 * strength);
    pool(x, z, 6.4, WARM, 0.34 * strength, y + 0.08);
  };

  /* ---------- Ground ---------- */
  {
    const g = new THREE.PlaneGeometry(320, 260, 160, 130);
    g.rotateX(-Math.PI / 2);
    g.translate(0, 0, -50);
    const p = g.attributes.position!;
    const c = new Float32Array(p.count * 3);
    const grass = new THREE.Color(0x1a2623);
    const lawn = new THREE.Color(0x2a4035);
    const tone = new THREE.Color();
    for (let i = 0; i < p.count; i++) {
      const [x, z] = [p.getX(i), p.getZ(i)];
      p.setY(i, ground(x, z) - 0.02);
      tone.copy(grass).lerp(lawn, Math.min(1, hillAt(x, z) / 3) * 0.85 + 0.15 * Math.sin(x * 0.31) * Math.sin(z * 0.27));
      tone.toArray(c, i * 3);
    }
    g.setAttribute("color", new THREE.BufferAttribute(c, 3));
    g.computeVertexNormals();
    const land = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.98 }));
    land.receiveShadow = true;
    scene.add(land);
  }

  /* ---------- Roads ---------- */
  for (const z of ACROSS) {
    box(-20, 0, z, 150, 0.05, 2.9, "road");
    box(-20, 0, z + 1.75, 150, 0.09, 0.5, "kerb");
    box(-20, 0, z - 1.75, 150, 0.09, 0.5, "kerb");
  }
  for (const x of ALONG) {
    box(x, 0, -28, 2.9, 0.06, 96, "road");
    for (let i = 0; i < ACROSS.length; i++) {
      const [a, b] = [ACROSS[i]! - 2, (ACROSS[i + 1] ?? -75) + 2];
      box(x + 1.75, 0, (a + b) / 2, 0.5, 0.1, a - b, "kerb");
      box(x - 1.75, 0, (a + b) / 2, 0.5, 0.1, a - b, "kerb");
    }
  }
  for (const z of ACROSS) for (let x = -72; x <= 54; x += 9) if (!ALONG.some((a) => Math.abs(a - x) < 3)) lampPost(x, z + (x % 2 ? 2.4 : -2.4), 2.3, z === 18 || x > -40 ? 1 : 0.8);
  // Dashes down the middle of each street.
  for (const z of ACROSS) for (let x = -76; x < 56; x += 3.2) if (!ALONG.some((a) => Math.abs(a - x) < 2.6)) box(x, 0.052, z, 1.2, 0.004, 0.09, "line");
  for (const x of ALONG) for (let z = 14; z > -74; z -= 3.2) if (!ACROSS.some((a) => Math.abs(a - z) < 2.6)) box(x, 0.062, z, 0.09, 0.004, 1.2, "line");
  for (const x of ALONG) for (let z = 10; z > -70; z -= 9) if (!ACROSS.some((a) => Math.abs(a - z) < 3)) lampPost(x + 2.4, z);

  /* ---------- Houses ---------- */
  const walls: Mat[] = ["wallA", "wallB", "wallC", "wallD"];
  const roofs: Mat[] = ["roofA", "roofB", "roofC"];
  const house = (x: number, z: number, turn: number) =>
    at(x, z, turn, () => {
      const [w, d, h] = [between(3.4, 4.6), between(3, 3.7), between(1.9, 2.7)];
      const wall = pick(walls);
      const roof = pick(roofs);
      box(0, 0, 0, w, h, d, wall);
      gable(0, h, 0, w + 0.5, d + 0.6, between(1.1, 1.7), roof);
      if (random() < 0.5) at(w / 4, d / 2, 0, () => { box(0, 0, 0.4, w * 0.42, h * 0.82, 1.3, wall); gable(0, h * 0.82, 0.4, 1.7, w * 0.5, 0.8, roof, Math.PI / 2); }, 0);
      if (random() < 0.6) box(-w / 3, h, -d / 5, 0.38, 1.7, 0.38, "brick");
      const awake = random();
      for (const [px, pz, t, n] of [[0, d / 2 + 0.02, 0, w], [0, -d / 2 - 0.02, Math.PI, w], [w / 2 + 0.02, 0, Math.PI / 2, d], [-w / 2 - 0.02, 0, -Math.PI / 2, d]] as const)
        for (const s of [-0.27, 0.27]) {
          const on = random() < awake * 0.62;
          const [ox, oz] = t === 0 || t === Math.PI ? [s * n, 0] : [0, s * n];
          win(px + ox, h * 0.55, pz + oz, 0.52, 0.68, t, on ? (random() < 0.7 ? "win" : "winDim") : ("glass" as Mat));
        }
      if (random() < 0.55) { glow(0, h * 0.7, d / 2 + 0.3, 0.8, WARM, 0.5); pool(0, d / 2 + 0.9, 2.6, WARM, 0.22); }
    });
  /** Trees are drawn together, so only their places are kept here. */
  const trees: { x: number; z: number; s: number; kind: 0 | 1 }[] = [];
  const clear: [number, number, number, number][] = [];
  const free = (x: number, z: number, gap = 0) =>
    !clear.some(([x0, x1, z0, z1]) => x > x0 - gap && x < x1 + gap && z > z0 - gap && z < z1 + gap) &&
    !ACROSS.some((r) => Math.abs(r - z) < 2.7 + gap) &&
    !ALONG.some((r) => Math.abs(r - x) < 2.7 + gap);
  const reserve = (x: number, z: number, w: number, d: number) => clear.push([x - w / 2, x + w / 2, z - d / 2, z + d / 2]);

  /* ---------- Places people are called to ---------- */
  const block = (x: number, z: number, w: number, d: number, floors: number, wall: Mat, bright: number, glass: Mat = "winCool") =>
    at(x, z, 0, () => {
      const h = floors * 1.35 + 0.5;
      box(0, 0, 0, w, h, d, wall);
      box(0, h, 0, w + 0.3, 0.25, d + 0.3, "roofA");
      box(w * 0.2, h, -d * 0.1, w * 0.24, 0.8, d * 0.3, "steel");
      for (let f = 0; f < floors; f++)
        for (const [n, fixed, t] of [[w, d / 2 + 0.02, 0], [d, w / 2 + 0.02, Math.PI / 2], [d, w / 2 + 0.02, -Math.PI / 2]] as const) {
          const count = Math.floor(n / 1.05);
          for (let k = 0; k < count; k++) {
            const o = (k + 0.5) * (n / count) - n / 2;
            const m: Mat = random() < bright ? (random() < 0.66 ? glass : "win") : "glass";
            if (t === 0) win(o, f * 1.35 + 1.05, fixed, 0.62, 0.72, 0, m);
            else win(Math.sign(t) * fixed, f * 1.35 + 1.05, o, 0.62, 0.72, t, m);
          }
        }
    });
  reserve(-28.5, -15, 14, 13);
  block(-31, -17, 7.5, 6, 6, "white", 0.62);
  block(-25, -14.5, 6.5, 6.5, 3, "wallA", 0.6);
  at(-28.5, -9.6, 0, () => { box(0, 1.9, 0, 5.4, 0.2, 2.2, "white"); post(-2.3, 0, 0.8, 0.1, 1.9, "steel"); post(2.3, 0, 0.8, 0.1, 1.9, "steel"); win(0, 1.0, -1.35, 4, 1.7, 0, "winCool"); box(0, 2.1, 1.0, 2.6, 0.5, 0.12, "winCool" as Mat); pool(0, 0.6, 9, new THREE.Color(0.6, 0.85, 1), 0.5); }, 0);
  reserve(-11, -34, 12, 10);
  at(-11, -34, 0, () => { box(0, 0, 0, 9, 2.3, 4.4, "cream"); gable(0, 2.3, 0, 9.8, 5.2, 1.9, "roofB"); box(3, 0, 3, 2.6, 2.1, 3, "cream"); gable(3, 2.1, 3, 3.6, 3.2, 1.2, "roofB", Math.PI / 2); for (const x of [-3.6, -2.2, -0.8, 0.6]) win(x, 1.25, 2.23, 0.8, 1.1, 0); pool(-1, 4.2, 9, WARM, 0.42); });
  reserve(-11, 6, 13, 10);
  block(-11, 5, 10.5, 5.4, 2, "cream", 0.55, "win");
  at(-11, 8.6, 0, () => { box(0, 1.7, 0, 3.4, 0.18, 2, "cream"); post(-1.4, 0, 0.8, 0.09, 1.7, "white"); post(1.4, 0, 0.8, 0.09, 1.7, "white"); win(0, 0.85, -0.86, 2, 1.4, 0); pool(0, 0.9, 7, WARM, 0.5); }, 0);
  reserve(-46, -33, 10, 9);
  block(-46, -33.5, 8, 6, 2, "wallA", 0.3);

  /* ---------- The town ---------- */
  reserve(20, 6, 47, 21);
  for (const [x0, x1] of [[-71, -56], [-52, -39], [-35, -22], [-18, -4], [0, 13]] as const)
    for (const [z0, z1] of [[-4, 16], [-22, -8], [-41, -26], [-58, -45]] as const)
      for (let x = x0 + 2.4; x < x1 - 1; x += 5.8)
        for (const [z, turn] of [[z1 - 3.4, 0], [z0 + 3.4, Math.PI]] as const)
          if (free(x, z, 1.4) && ground(x, z) < 0.6) { house(x + between(-0.4, 0.4), z + between(-0.4, 0.4), turn); reserve(x, z, 5, 5); }
  for (let i = 0; i < 520; i++) {
    const [x, z] = [between(-74, 14), between(-66, 16)];
    if (free(x, z, -0.7) && ground(x, z) < 2) trees.push({ x, z, s: between(0.7, 1.35), kind: random() < 0.72 ? 0 : 1 });
  }
  // Beyond the last street the town goes on as lights.
  for (let i = 0; i < 700; i++) {
    const [x, z] = [between(-150, 130), -72 - 78 * random() ** 1.3];
    glows.push({ at: [x, ground(x, z) + between(0.6, 2.6), z], color: (random() < 0.8 ? WARM : new THREE.Color(0.6, 0.8, 1)).clone().multiplyScalar(between(0.25, 0.8)), size: between(0.6, 1.3) });
  }

  /* ---------- The care center: a house in front, and a wing with its roof off ---------- */
  box(15.4, 0, 8.4, 31, 0.12, 14.2, "paving");
  at(5.6, 5, 0, () => {
    box(0, 0, 0, 10.4, 3.6, 7.6, "cream");
    gable(0, 3.6, 0, 11.4, 8.8, 2.9, "roofA");
    // Porch: six columns under a pediment.
    box(0, 0.1, 5.1, 7.4, 0.28, 2.8, "stone");
    for (let i = 0; i < 6; i++) post(-3 + i * 1.2, 0.35, 6.1, 0.15, 2.9, "white");
    box(0, 3.2, 5.1, 7.5, 0.34, 2.9, "white");
    add(prism, place(0, 3.54, 5.1, Math.PI / 2, [2.9, 1.5, 7.5]), "roofA");
    win(0, 4.1, 6.58, 1.1, 0.42, 0, "win");
    win(0, 1.55, 3.82, 1.5, 2.5, 0, "win");
    for (const x of [-4.1, -2.3, 2.3, 4.1]) win(x, 1.8, 3.82, 0.95, 1.8, 0);
    for (const z of [-2.2, 0, 2.2]) win(-5.22, 1.8, z, 0.95, 1.8, -Math.PI / 2);
    for (const x of [-4.1, -2.3, 2.3, 4.1]) { box(x, 0.9, 3.84, 0.05, 1.8, 0.04, "frame"); for (const y of [1.45, 2.1]) box(x, y, 3.84, 0.95, 0.05, 0.04, "frame"); box(x, 2.72, 3.86, 1.2, 0.12, 0.12, "white"); box(x, 0.8, 3.88, 1.2, 0.1, 0.18, "white"); }
    for (const z of [-2.2, 0, 2.2]) { box(-5.24, 0.9, z, 0.04, 1.8, 0.05, "frame"); for (const y of [1.45, 2.1]) box(-5.24, y, z, 0.04, 0.05, 0.95, "frame"); }
    box(0, 0.3, 3.86, 0.06, 2.5, 0.05, "frame");
    for (const x of [-1.6, 1.6]) { box(x, 2.6, 6.55, 0.2, 0.34, 0.2, "lamp"); glow(x, 2.7, 6.7, 1.6, WARM, 0.8); }
    pool(0, 7.6, 12, WARM, 0.75, 0.16);
    box(-3.2, 5.0, -1.4, 0.8, 2.3, 0.8, "brick");
  }, 0);
  // The wing: floor, low back and side walls, rooms open to the sky.
  const [wx0, wx1, wz0, wz1, wh] = [11.4, 28.6, 0.6, 9.4, 2.7];
  box((wx0 + wx1) / 2, 0.1, (wz0 + wz1) / 2, wx1 - wx0, 0.12, wz1 - wz0, "floor");
  box(22.7, 0.2, 4.4, 11.4, 0.05, 7.2, "tile");
  box((wx0 + wx1) / 2, 0, wz0, wx1 - wx0 + 0.3, wh, 0.3, "cream");
  box(wx1, 0, (wz0 + wz1) / 2, 0.3, wh, wz1 - wz0, "cream");
  box(16.8, 0, 3.4, 0.24, wh, 5.6, "cream");
  box((wx0 + wx1) / 2, 0, wz1, wx1 - wx0 + 0.3, 0.75, 0.3, "cream");
  box(wx1, wh, (wz0 + wz1) / 2, 0.4, 0.1, wz1 - wz0 + 0.4, "white");
  box((wx0 + wx1) / 2, wh, wz0, wx1 - wx0 + 0.5, 0.1, 0.42, "white");
  // The office, where the agent's screens are.
  box(13.6, 0.2, 3.1, 3.4, 0.72, 1.1, "wood");
  for (const [x, w] of [[12.6, 0.95], [13.7, 0.95], [14.75, 0.8]] as const) { box(x, 0.98, 2.85, w, 0.62, 0.07, "dark"); win(x, 1.3, 2.9, w - 0.1, 0.52, 0, "screen"); }
  win(14.1, 1.75, 0.78, 3.6, 1.25, 0, "screen");
  // Something to read on the screens: rows, a chart, and the one line that waits.
  for (let i = 0; i < 5; i++) box(13.05 + (i % 2) * 0.12, 2.13 - i * 0.19, 0.79, 1.15 - (i % 3) * 0.22, 0.055, 0.012, "ink");
  for (let i = 0; i < 9; i++) box(14.35 + i * 0.16, 1.32, 0.79, 0.09, 0.16 + 0.42 * Math.abs(Math.sin(i * 1.7)), 0.012, "ink");
  box(15, 2.12, 0.79, 1.3, 0.09, 0.014, "win");
  for (const x of [12.6, 13.7, 14.75]) for (let i = 0; i < 4; i++) box(x - 0.12 + (i % 2) * 0.05, 1.46 - i * 0.1, 2.905, 0.46 - (i % 3) * 0.1, 0.03, 0.008, "ink");
  glow(14.1, 1.7, 1.1, 2.2, new THREE.Color(0.2, 0.9, 0.8), 0.16);
  for (const x of [13.1, 14.4]) { box(x, 0.2, 4.4, 0.62, 0.42, 0.62, "dark"); box(x, 0.6, 4.7, 0.62, 0.72, 0.1, "dark"); }
  // A table for a family, and a lamp.
  add(tube, place(14.1, 0.75, 7, 0, [0.95, 0.09, 0.95]), "wood");
  post(14.1, 0.2, 7, 0.12, 0.6, "wood");
  for (let i = 0; i < 4; i++) { const a = i * (Math.PI / 2) + 0.6; box(14.1 + Math.cos(a) * 1.45, 0.2, 7 + Math.sin(a) * 1.45, 0.55, 0.5, 0.55, "wallB"); }
  box(14.1, 0.8, 7, 0.16, 0.3, 0.16, "lamp");
  glow(14.1, 1.1, 7, 1.7, WARM, 0.7);
  pool(14.1, 7, 5, WARM, 0.55, 0.26);
  // The cooler room: tiled floor, a strip of light over the bays, a steel table, cabinets and a sink.
  for (let x = 17.8; x < 28.4; x += 1.05) box(x, 0.25, 4.4, 0.03, 0.006, 7.2, "grout");
  for (let z = 1.4; z < 8; z += 1.05) box(22.7, 0.25, z, 11.4, 0.006, 0.03, "grout");
  box(22.8, 2.5, 0.95, 10.2, 0.07, 0.34, "winCool");
  box(27.9, 0.2, 5.6, 0.9, 0.95, 4.2, "steel");
  box(27.9, 1.15, 5.6, 1, 0.06, 4.3, "white");
  for (const z of [4.1, 5.1, 6.1, 7.1]) box(27.44, 0.3, z, 0.02, 0.75, 0.9, "white");
  for (const x of [21.6, 23.2]) for (const z of [6, 6.7]) post(x, 0.25, z, 0.035, 0.85, "steel");
  box(22.4, 1.08, 6.35, 2.1, 0.07, 0.95, "steel");
  box(18, 0.2, 8.4, 1.6, 0.9, 0.7, "white");
  box(20.4, 0.2, 8.5, 1.2, 1.25, 0.6, "wallA");
  // Low planting along the front of the wing.
  for (let x = 12.2; x < 28; x += 0.72) if (Math.abs(x - 20) > 1.4) trees.push({ x, z: 10.25, s: 0.24, kind: 0 });
  lampPost(30, 12.4);
  lampPost(-0.4, 13.4);

  /* ---------- Cooler bays: three high, eight across ---------- */
  const MOST = 24;
  const bayCase = new THREE.InstancedMesh(new THREE.BoxGeometry(1.12, 0.66, 1.7), mat.steel, MOST);
  const bayFace = new THREE.InstancedMesh(new THREE.PlaneGeometry(1.0, 0.54), new THREE.MeshBasicMaterial({ color: 0xffffff }), MOST);
  const bayPull = new THREE.InstancedMesh(new THREE.BoxGeometry(0.34, 0.05, 0.06), mat.white, MOST);
  const bayX = (i: number) => 18.3 + Math.floor(i / 3) * 1.26;
  const bayY = (i: number) => 0.58 + (i % 3) * 0.75;
  for (let i = 0; i < MOST; i++) {
    bayCase.setMatrixAt(i, place(bayX(i), bayY(i), 1.75));
    bayFace.setMatrixAt(i, place(bayX(i), bayY(i), 2.615));
    bayPull.setMatrixAt(i, place(bayX(i), bayY(i), 2.65));
    bayFace.setColorAt(i, new THREE.Color(0, 0, 0));
  }
  bayCase.castShadow = bayCase.receiveShadow = true;
  scene.add(bayCase, bayFace, bayPull);

  /* ---------- The crematory ---------- */
  box(37, 0, 6.4, 13, 0.12, 13, "paving");
  at(37, 3.6, 0, () => {
    box(0, 0, 0, 9.6, 3.9, 6.4, "brick");
    box(0, 3.9, 0, 10, 0.3, 6.8, "stone");
    box(-2.9, 4.2, -0.8, 2.4, 0.7, 2.2, "steel");
    post(2.4, 4.0, -1, 0.42, 4.4, "steel");
    post(2.4, 8.3, -1, 0.5, 0.22, "dark");
    // The door that waits for a signature.
    box(-0.4, 0.1, 3.16, 3.7, 3.15, 0.24, "stone");
    box(-0.4, 0.1, 3.26, 3.1, 2.75, 0.2, "wood");
    for (const y of [0.75, 1.4, 2.05]) box(-0.4, y, 3.37, 3.1, 0.05, 0.03, "dark");
    box(-0.4, 3.42, 3.36, 0.5, 0.42, 0.34, "flame");
    glow(-0.4, 3.6, 3.7, 3.4, new THREE.Color(1, 0.47, 0.13), 0.95);
    pool(-0.4, 5.2, 9.5, new THREE.Color(1, 0.5, 0.18), 1.0, 0.16);
    win(3.4, 2.2, 3.24, 1.1, 1.3, 0, "winDim");
    win(-3.7, 2.2, 3.24, 1.1, 1.3, 0, "winDim");
  }, 0);
  lampPost(44.6, 11);

  /* ---------- The cemetery ---------- */
  const graves: { x: number; z: number; s: number; turn: number; kind: 0 | 1 | 2 }[] = [];
  const lane = (x: number) => -26 + 3.4 * Math.sin((x - 20) / 9);
  for (let x = 8; x < 74; x += 0.55) {
    const z = lane(x);
    add(cube, place(x, ground(x, z) + 0.03, z, -Math.atan((lane(x + 0.2) - lane(x - 0.2)) / 0.4), [0.75, 0.05, 1.7]), "kerb");
  }
  for (let x = 12; x < 70; x += 7.5) lampPost(x, lane(x) + 1.7, 1.9, 0.95);
  for (let row = -55; row < -10; row += 2.35)
    for (let x = 13; x < 70; x += 1.28) {
      const z = row + 0.5 * Math.sin(x * 0.4);
      const inside = ((x - 41) / 28) ** 2 + ((z + 33) / 21) ** 2;
      if (inside > 1 || Math.abs(z - lane(x)) < 1.8 || Math.hypot(x - 45, z + 39) < 6.2 || random() < 0.13) continue;
      graves.push({ x: x + between(-0.1, 0.1), z, s: between(0.78, 1.25), turn: between(-0.07, 0.07), kind: random() < 0.74 ? 0 : random() < 0.6 ? 1 : 2 });
      if (random() < 0.085) { const y = ground(x, z); glows.push({ at: [x, y + 0.22, z + 0.5], color: new THREE.Color(1, 0.52, 0.18), size: 0.75 }); pools.push({ at: [x, y + 0.09, z + 0.5], size: 1.5, color: new THREE.Color(1, 0.52, 0.18).multiplyScalar(0.6) }); }
    }
  // An iron fence along the front, with stone gateposts where the lane comes in.
  for (let x = 15; x < 69; x += 0.62) {
    const z = -11.4 - 3 * ((x - 41) / 28) ** 4;
    post(x, ground(x, z), z, 0.025, 1.05, "dark");
  }
  for (let x = 15; x < 69; x += 2) {
    const z = -11.4 - 3 * ((x - 41) / 28) ** 4;
    for (const y of [0.25, 0.9]) box(x + 0.95, ground(x + 0.95, z) + y, z, 2.05, 0.05, 0.05, "dark");
    box(x, ground(x, z), z, 0.3, 1.25, 0.3, "stoneB");
  }
  // A mausoleum on the rise.
  at(45, -39, 0, () => {
    box(0, -0.5, 0, 8, 0.9, 6.4, "stone");
    box(0, 0.4, -0.4, 6.4, 3.3, 4.4, "stone");
    for (let i = 0; i < 4; i++) post(-2.5 + i * 1.667, 0.4, 2.4, 0.22, 3.1, "white");
    box(0, 3.5, 0.3, 7.2, 0.4, 5.8, "white");
    add(prism, place(0, 3.9, 0.3, Math.PI / 2, [5.8, 1.5, 7.2]), "roofA");
    win(0, 1.8, 1.83, 1.4, 2.6, 0);
    pool(0, 4.4, 9, WARM, 0.7, 0.35);
    glow(0, 2.2, 2.3, 2.6, WARM, 0.4);
  });
  for (let i = 0; i < 150; i++) {
    const a = random() * Math.PI * 2;
    const r = between(0.96, 1.18);
    const [x, z] = [41 + 28 * r * Math.cos(a), -33 + 21 * r * Math.sin(a)];
    if (z < -9 && !(z > -19 && x > 20 && x < 64) && Math.abs(z - lane(x)) > 2.4) trees.push({ x, z, s: between(0.9, 1.6), kind: random() < 0.45 ? 0 : 1 });
  }
  for (let i = 0; i < 34; i++) {
    const [x, z] = [between(18, 64), between(-50, -24)];
    if (Math.abs(z - lane(x)) > 2.4 && Math.hypot(x - 45, z + 39) > 7) trees.push({ x, z, s: between(0.8, 1.3), kind: random() < 0.35 ? 0 : 1 });
  }

  /* ---------- Sky: a dark dome with haze low down ---------- */
  {
    const dome = new THREE.Mesh(
      new THREE.SphereGeometry(300, 32, 24),
      new THREE.ShaderMaterial({
        side: THREE.BackSide,
        depthWrite: false,
        fog: false,
        uniforms: { ink: { value: new THREE.Color(INK) }, haze: { value: HAZE }, glow: { value: new THREE.Color(0x1c1a24) } },
        vertexShader: `varying vec3 d; void main(){ d=position; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }`,
        fragmentShader: `varying vec3 d; uniform vec3 ink; uniform vec3 haze; uniform vec3 glow; void main(){ vec3 n=normalize(d); float up=smoothstep(-.02,.3,n.y); float low=exp(-pow(max(0.,n.y+.01)*11.,2.)); gl_FragColor=vec4(mix(haze,ink,up)+glow*low*.5,1.); }`,
      }),
    );
    dome.renderOrder = -1;
    scene.add(dome);
  }

  /* ---------- Turn the kit into meshes ---------- */
  const flat = new Set<Mat>(["win", "winDim", "winCool", "lamp", "flame", "screen", "tail", "glass", "line", "ink"]);
  for (const [name, list] of batches) {
    const mesh = new THREE.Mesh(mergeGeometries(list), mat[name]);
    mesh.castShadow = !flat.has(name) && name !== "road" && name !== "kerb";
    mesh.receiveShadow = !flat.has(name);
    scene.add(mesh);
  }
  const instanced = (geometry: THREE.BufferGeometry, material: THREE.Material, list: THREE.Matrix4[]) => {
    const mesh = new THREE.InstancedMesh(geometry, material, list.length);
    list.forEach((m, i) => mesh.setMatrixAt(i, m));
    mesh.castShadow = mesh.receiveShadow = true;
    scene.add(mesh);
    return mesh;
  };
  const tinted = (mesh: THREE.InstancedMesh, base: number, by: number) => {
    const c = new THREE.Color();
    for (let i = 0; i < mesh.count; i++) mesh.setColorAt(i, c.setHex(base).multiplyScalar(1 + (random() - 0.5) * by));
  };
  const leaf = new THREE.MeshStandardMaterial({ roughness: 0.95, flatShading: true });
  const round = trees.filter((t) => t.kind === 0);
  const tall = trees.filter((t) => t.kind === 1);
  // A crown is five lumps; a conifer is four skirts.
  const lump = (rad: number, x: number, y: number, z: number) => new THREE.IcosahedronGeometry(rad, 1).translate(x, y, z).toNonIndexed();
  const crown = mergeGeometries([lump(0.95, 0, 0.1, 0), lump(0.68, 0.62, -0.16, 0.25), lump(0.66, -0.58, -0.1, 0.32), lump(0.62, 0.1, 0.62, -0.3), lump(0.7, -0.12, -0.12, -0.62)])!;
  const skirt = (rad: number, h: number, y: number) => new THREE.ConeGeometry(rad, h, 9).translate(0, y, 0).toNonIndexed();
  const conifer = mergeGeometries([skirt(0.98, 1.7, -1.1), skirt(0.8, 1.6, -0.2), skirt(0.58, 1.5, 0.7), skirt(0.34, 1.3, 1.6)])!;
  tinted(instanced(crown, leaf, round.map((t) => place(t.x, ground(t.x, t.z) + 1.9 * t.s, t.z, t.x * 3, [t.s, t.s * 1.12, t.s]))), 0x3a5545, 0.7);
  tinted(instanced(conifer, leaf, tall.map((t) => place(t.x, ground(t.x, t.z) + 2.5 * t.s, t.z, t.x, [t.s, t.s, t.s]))), 0x2c4a3d, 0.6);
  instanced(new THREE.CylinderGeometry(0.13, 0.17, 1.1, 5), mat.trunk, trees.filter((t) => t.s > 0.4).map((t) => place(t.x, ground(t.x, t.z) + 0.5 * t.s, t.z, 0, [t.s, t.s, t.s])));
  // Upright tablets with round tops, flat markers, and obelisks.
  const tablet = (() => {
    const s = new THREE.Shape();
    s.moveTo(-0.3, 0);
    s.lineTo(-0.3, 0.55);
    s.absarc(0, 0.55, 0.3, Math.PI, 0, true);
    s.lineTo(0.3, 0);
    s.closePath();
    const g = new THREE.ExtrudeGeometry(s, { depth: 0.14, bevelEnabled: false, curveSegments: 8 });
    g.translate(0, 0, -0.07);
    return g;
  })();
  const stone = new THREE.MeshStandardMaterial({ roughness: 0.8 });
  const on = (k: 0 | 1 | 2) => graves.filter((g) => g.kind === k).map((g) => place(g.x, ground(g.x, g.z), g.z, g.turn, [g.s, g.s, g.s]));
  tinted(instanced(tablet, stone, on(0)), 0x9aa1ab, 0.5);
  tinted(instanced(new THREE.BoxGeometry(0.7, 0.16, 0.42).translate(0, 0.08, 0), stone, on(1)), 0x858c96, 0.4);
  tinted(instanced(new THREE.CylinderGeometry(0.1, 0.22, 1.7, 4).translate(0, 0.85, 0), stone, on(2)), 0xa7adb6, 0.3);

  /* ---------- Glow ---------- */
  const spot = (() => {
    const c = document.createElement("canvas");
    c.width = c.height = 128;
    const g = c.getContext("2d")!;
    const f = g.createRadialGradient(64, 64, 0, 64, 64, 64);
    f.addColorStop(0, "rgba(255,255,255,1)");
    f.addColorStop(0.14, "rgba(255,255,255,.55)");
    f.addColorStop(0.42, "rgba(255,255,255,.14)");
    f.addColorStop(1, "rgba(255,255,255,0)");
    g.fillStyle = f;
    g.fillRect(0, 0, 128, 128);
    return new THREE.CanvasTexture(c);
  })();
  const additive = { map: spot, blending: THREE.AdditiveBlending, depthWrite: false, transparent: true, fog: true } as const;
  {
    const quadUv = new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2);
    const mesh = new THREE.InstancedMesh(quadUv, new THREE.MeshBasicMaterial({ ...additive, polygonOffset: true, polygonOffsetFactor: -2 }), pools.length);
    pools.forEach((p, i) => {
      mesh.setMatrixAt(i, place(...p.at, 0, [p.size, 1, p.size]));
      mesh.setColorAt(i, p.color);
    });
    mesh.renderOrder = 1;
    scene.add(mesh);
  }
  const spriteMaterial = new THREE.ShaderMaterial({
    uniforms: { map: { value: spot }, scale: { value: 600 }, near: { value: 74 }, far: { value: 175 } },
    vertexShader: `attribute float size; attribute vec3 tint; uniform float scale; varying vec3 vTint; varying float vDepth;
      void main(){ vTint=tint; vec4 p=modelViewMatrix*vec4(position,1.); vDepth=-p.z; gl_Position=projectionMatrix*p; gl_PointSize=max(1.5,size*scale/vDepth); }`,
    fragmentShader: `uniform sampler2D map; uniform float near; uniform float far; varying vec3 vTint; varying float vDepth;
      void main(){ float a=texture2D(map,gl_PointCoord).a; gl_FragColor=vec4(vTint*a*(1.-smoothstep(near,far,vDepth)*.9),1.); }`,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
    transparent: true,
  });
  const points = (list: typeof glows) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(list.flatMap((p) => p.at), 3));
    g.setAttribute("tint", new THREE.Float32BufferAttribute(list.flatMap((p) => p.color.toArray()), 3));
    g.setAttribute("size", new THREE.Float32BufferAttribute(list.map((p) => p.size), 1));
    const mesh = new THREE.Points(g, spriteMaterial);
    mesh.frustumCulled = false;
    mesh.renderOrder = 2;
    scene.add(mesh);
    return mesh;
  };
  points(glows);

  /* ---------- Vans ---------- */
  const beam = (() => {
    const c = document.createElement("canvas");
    c.width = 128;
    c.height = 128;
    const g = c.getContext("2d")!;
    const f = g.createRadialGradient(64, 128, 2, 64, 128, 124);
    f.addColorStop(0, "rgba(255,240,210,.62)");
    f.addColorStop(0.35, "rgba(255,226,180,.24)");
    f.addColorStop(1, "rgba(255,220,170,0)");
    g.fillStyle = f;
    g.filter = "blur(5px)";
    g.beginPath();
    g.moveTo(52, 128);
    g.lineTo(10, 0);
    g.lineTo(118, 0);
    g.lineTo(76, 128);
    g.fill();
    return new THREE.CanvasTexture(c);
  })();
  const vans = Array.from({ length: 4 }, (_, i) => {
    const van = new THREE.Group();
    const part = (w: number, h: number, d: number, x: number, y: number, z: number, m: THREE.Material) => {
      const mesh = new THREE.Mesh(cube, m);
      mesh.scale.set(w, h, d);
      mesh.position.set(x, y, z);
      mesh.castShadow = m === mat.van;
      van.add(mesh);
      return mesh;
    };
    // The nose points along +z.
    part(1.06, 0.98, 1.9, 0, 0.78, -0.28, mat.van);
    part(1.02, 0.62, 0.66, 0, 0.6, 0.94, mat.van);
    part(0.94, 0.4, 0.05, 0, 1.02, 0.7, mat.glass);
    for (const x of [-0.54, 0.54]) { part(0.02, 0.34, 1.3, x, 1.0, -0.3, mat.glass); part(0.02, 0.05, 2.4, x, 0.62, 0, mat.steel); }
    part(0.92, 0.04, 1.6, 0, 1.28, -0.28, mat.steel);
    for (const x of [-0.54, 0.54]) for (const z of [-0.8, 0.8]) part(0.12, 0.42, 0.42, x, 0.3, z, mat.dark);
    const lights = new THREE.Group();
    for (const x of [-0.36, 0.36]) {
      const head = new THREE.Mesh(cube, mat.lamp);
      head.scale.set(0.2, 0.12, 0.05);
      head.position.set(x, 0.6, 1.29);
      const tail = new THREE.Mesh(cube, mat.tail);
      tail.scale.set(0.12, 0.26, 0.04);
      tail.position.set(x * 1.2, 0.74, -1.25);
      lights.add(head, tail);
    }
    const throwing = new THREE.Mesh(
      new THREE.PlaneGeometry(5.4, 7.5).rotateX(-Math.PI / 2).rotateY(Math.PI).translate(0, 0.14, 5),
      new THREE.MeshBasicMaterial({ map: beam, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -3 }),
    );
    throwing.renderOrder = 1;
    lights.add(throwing);
    van.add(lights);
    van.userData.lights = lights;
    van.userData.park = [18.6 + i * 2.1, 12.6];
    scene.add(van);
    return van;
  });
  const curves = Object.fromEntries(
    Object.entries(roads).map(([id, corners]) => {
      // Straight runs joined by rounded corners, on the right-hand side of the road.
      const path = new THREE.CurvePath<THREE.Vector3>();
      const p = corners.map(([x, z]) => new THREE.Vector3(x, 0.05, z));
      let from = p[0]!;
      for (let i = 1; i < p.length - 1; i++) {
        const [a, b, c] = [p[i - 1]!, p[i]!, p[i + 1]!];
        const r = Math.min(1.5, a.distanceTo(b) / 2, b.distanceTo(c) / 2);
        const start = b.clone().add(a.clone().sub(b).setLength(r));
        const end = b.clone().add(c.clone().sub(b).setLength(r));
        path.add(new THREE.LineCurve3(from, start));
        path.add(new THREE.QuadraticBezierCurve3(start, b, end));
        from = end;
      }
      path.add(new THREE.LineCurve3(from, p.at(-1)!));
      path.arcLengthDivisions = 400;
      return [id, path];
    }),
  );

  /* ---------- People waiting: a light at the door that breathes ---------- */
  const calls = points(Object.keys(roads).map((id) => ({ at: [spots[id]![0], 3.2, spots[id]![2] + 4] as V3, color: new THREE.Color(1, 0.3, 0.28), size: 0 })));
  const callIds = Object.keys(roads);

  /* ---------- Light ---------- */
  scene.add(new THREE.HemisphereLight(0x7391c6, 0x1d2320, 1.15));
  const moon = new THREE.DirectionalLight(0xb4c8ff, 2.3);
  moon.position.set(-38, 58, 22);
  moon.target.position.set(6, 0, -12);
  moon.castShadow = options.shadows;
  moon.shadow.mapSize.set(4096, 4096);
  Object.assign(moon.shadow.camera, { left: -72, right: 62, top: 52, bottom: -52, near: 5, far: 150 });
  moon.shadow.bias = -0.0006;
  moon.shadow.normalBias = 0.05;
  moon.shadow.radius = 3;
  scene.add(moon, moon.target);
  const lampAt = (x: number, y: number, z: number, color: number, power: number, reach: number) => {
    const l = new THREE.PointLight(color, power, reach, 1.7);
    l.position.set(x, y, z);
    scene.add(l);
    return l;
  };
  lampAt(5.6, 3, 13, 0xffb35c, 34, 16);
  lampAt(14.2, 2.6, 6.2, 0xffc182, 15, 11);
  const coolLight = lampAt(22.6, 3.1, 5.8, 0xc9f2ee, 14, 13);
  lampAt(36.6, 3.5, 10.4, 0xff9a52, 30, 16);
  lampAt(45, 9, -32, 0xffb868, 30, 18);
  lampAt(-28.5, 3, -5.5, 0xa9d4ff, 30, 18);

  /* ---------- Camera, size and frame ---------- */
  let composer: EffectComposer | undefined;
  let bloom: UnrealBloomPass | undefined;
  if (options.bloom) {
    composer = new EffectComposer(renderer, new THREE.WebGLRenderTarget(4, 4, { type: THREE.HalfFloatType, samples: options.samples ?? 4 }));
    composer.addPass(new RenderPass(scene, camera));
    bloom = new UnrealBloomPass(new THREE.Vector2(4, 4), 0.36, 0.6, 0.92);
    composer.addPass(bloom);
    composer.addPass(new OutputPass());
  }
  let [w, h] = [1, 1];
  let look: Look = looks.hero as unknown as Look;
  const eye = new THREE.Vector3();
  const goal = new THREE.Vector3();
  const aim = (dx = 0, dy = 0) => {
    eye.set(...look.from);
    goal.set(...look.to);
    const away = eye.clone().sub(goal);
    away.applyAxisAngle(up, dx);
    camera.position.copy(goal).add(away);
    camera.position.y += dy;
    camera.fov = look.fov;
    camera.aspect = w / h;
    camera.lookAt(goal);
    const [sx, sy] = look.shift ?? [0, 0];
    if (sx || sy) camera.setViewOffset(w, h, -sx * w, -sy * h, w, h);
    else camera.clearViewOffset();
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  };

  const hue = { full: new THREE.Color(0.1, 0.78, 0.66), empty: new THREE.Color(0.07, 0.1, 0.12), over: new THREE.Color(1.5, 0.26, 0.24) };
  const projected = new THREE.Vector3();
  const ahead = new THREE.Vector3();
  if (options.shadows) renderer.shadowMap.autoUpdate = false;

  return {
    renderer,
    /** Sizes the picture in CSS pixels. */
    size(width: number, height: number, ratio: number) {
      [w, h] = [width, height];
      renderer.setPixelRatio(ratio);
      renderer.setSize(w, h, false);
      composer?.setPixelRatio(ratio);
      composer?.setSize(w, h);
      spriteMaterial.uniforms.scale!.value = (h * ratio) / (2 * Math.tan((look.fov * Math.PI) / 360));
      renderer.shadowMap.needsUpdate = true;
      aim();
    },
    look(next: Look) {
      look = next;
      spriteMaterial.uniforms.scale!.value = (h * renderer.getPixelRatio()) / (2 * Math.tan((look.fov * Math.PI) / 360));
      aim();
    },
    /** Leans the camera a little: radians around the scene, and units up. */
    lean: aim,
    show(live: Live, seconds: number) {
      const over = live.occupied > live.bays;
      for (let i = 0; i < MOST; i++) {
        const there = i < live.bays;
        bayCase.setMatrixAt(i, place(bayX(i), bayY(i), 1.75, 0, there ? [1, 1, 1] : [0, 0, 0]));
        bayFace.setMatrixAt(i, place(bayX(i), bayY(i), 2.615, 0, there ? [1, 1, 1] : [0, 0, 0]));
        bayPull.setMatrixAt(i, place(bayX(i), bayY(i), 2.65, 0, there ? [1, 1, 1] : [0, 0, 0]));
        bayFace.setColorAt(i, i < live.occupied ? (over ? hue.over : hue.full) : hue.empty);
      }
      bayCase.instanceMatrix.needsUpdate = bayFace.instanceMatrix.needsUpdate = bayPull.instanceMatrix.needsUpdate = true;
      bayFace.instanceColor!.needsUpdate = true;
      coolLight.color.setHex(over ? 0xffb0a6 : 0xc9f2ee);
      coolLight.intensity = 9 + 6 * Math.min(1, live.occupied / Math.max(1, live.bays));
      vans.forEach((van, i) => {
        van.visible = i < live.vans.length;
        const trip = live.vans[i];
        const lights = van.userData.lights as THREE.Group;
        lights.visible = !!trip;
        if (!trip) {
          const [x, z] = van.userData.park as [number, number];
          van.position.set(x, 0.12, z);
          van.rotation.y = 0;
          return;
        }
        const path = curves[trip.place]!;
        const t = Math.min(0.9995, Math.max(0.0005, trip.along));
        path.getPointAt(t, van.position);
        path.getTangentAt(t, ahead);
        if (trip.back) ahead.negate();
        // Keep to the right of the road.
        van.position.x += -ahead.z * 0.66;
        van.position.z += ahead.x * 0.66;
        van.rotation.y = Math.atan2(ahead.x, ahead.z);
      });
      const size = calls.geometry.attributes.size!;
      callIds.forEach((id, i) => size.setX(i, live.waiting.includes(id) ? 7 + 1.6 * Math.sin(seconds * 3.2) : 0));
      size.needsUpdate = true;
    },
    render() {
      if (composer) composer.render();
      else renderer.render(scene, camera);
    },
    /** Where a named spot, or a van, falls in the picture, in CSS pixels. */
    find(id: string, height: number): [x: number, y: number, inside: boolean] {
      if (/^van\d$/.test(id)) projected.copy(vans[Number(id.slice(3))]!.position);
      else projected.set(...spots[id]!);
      projected.y = (id.startsWith("van") ? projected.y : ground(projected.x, projected.z)) + height;
      projected.project(camera);
      const [x, y] = [((projected.x + 1) / 2) * w, ((1 - projected.y) / 2) * h];
      return [x, y, projected.z < 1 && x > 0 && x < w && y > 0 && y < h];
    },
    bloomBy(strength: number, radius = 0.6, threshold = 0.92) {
      if (bloom) Object.assign(bloom, { strength, radius, threshold });
    },
    exposure(v: number) {
      renderer.toneMappingExposure = v;
    },
    dispose() {
      composer?.dispose();
      renderer.dispose();
    },
  };
}
export type Town = ReturnType<typeof createTown>;
