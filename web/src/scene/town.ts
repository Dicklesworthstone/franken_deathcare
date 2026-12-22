/**
 * One funeral company and its town on the practice night, in metres. The buildings, trees, stones and
 * vehicles are the models in this folder; the vans and the wind are worked by the engine in web/works;
 * the sun and the moon stand where they stood. The hero runs it live, and src/stills.ts photographs it.
 */
import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { mulberry } from "../model/random";
import { SIX_PM } from "../model/shift";
import * as buildings from "./buildings";
import * as campus from "./campus";
import * as cemetery from "./cemetery";
import { ContactPass, deepTarget } from "./contact";
import { corners, loop, stalls, stops, SWEEP } from "./drives";
import { lightsOn } from "./glass";
import { heavens } from "./heavens";
import { joined, type V3 } from "./kit";
import { type Lamp, lampField, type Room } from "./lamps";
import { litter } from "./leaves";
import * as land from "./land";
import { chamber } from "./machines/chamber";
import { cooler } from "./machines/cooler";
import { bends, CARE, churchAt, CREMATORY, driveOf, elm, facing, fourth, GARAGE, houses, lampsOf, main, placesOf, reach, rounded, second, SHOPS, shops, streetOf, third, type Tree, treesOf, WEST } from "./places";
import { createSky } from "./sky";
import { stuff } from "./stuff";
import { blowing, details, plant, tree, treeMaterials } from "./trees";
import * as vehicles from "./vehicles";
import type { Works } from "./works";

export interface Look {
  from: V3;
  to: V3;
  fov: number;
  /** Moves the picture inside its frame, as a share of the width and height. */
  shift?: [number, number];
}
export const looks = {
  hero: { from: [2, 27, 96], to: [37, 1, -8], fov: 31, shift: [0.12, -0.04] },
  heroTall: { from: [16, 46, 108], to: [44, 0, -4], fov: 33, shift: [0, 0.01] },
  company: { from: [6, 6, 42.5], to: [31, 3.2, 8], fov: 40 },
  door: { from: [70, 2.7, 27], to: [77.6, 2.3, 2], fov: 34 },
  cooler: { from: [27, 6.5, 32], to: [40, 1.4, 6], fov: 34 },
  cemetery: { from: [63, 5.4, -54], to: [92, 4.4, -84], fov: 44 },
  office: { from: [15.5, 3.4, 24], to: [23, 1.6, 6], fov: 34 },
  street: { from: [-66, 13, 58], to: [-14, 2, 2], fov: 34 },
  plan: { from: [-38, 128, 122], to: [18, 0, -26], fov: 36 },
} satisfies Record<string, Look>;
export type LookId = keyof typeof looks;

/** Everything that moves. */
export interface Live {
  bays: number;
  occupied: number;
  /** One entry per crew: null while parked, otherwise a place, how far through the drive in time (0 to 1), and the direction. */
  vans: ({ place: string; along: number; back: boolean } | null)[];
  /** Places where a family is waiting. */
  waiting: string[];
  /** Minutes after six in the evening. */
  minutes?: number;
}
export interface TownOptions {
  /** Contact shading and bloom. */
  bloom: boolean;
  shadows: boolean;
  samples?: number;
  works: Works;
  /** Where the camera will stay. It decides how finely each tree is drawn, and what is out of sight is left out. */
  look?: Look;
  /** The picture's width over its height, at most. */
  aspect?: number;
}
/** The town is in the Central time zone, at the latitude of Memphis. */
const [LATITUDE, LONGITUDE] = [35.15, -90.05];
const GATE: V3 = [land.toGate.x, 0, -36];
const lit = (colour: V3, power: number): V3 => [colour[0] * power, colour[1] * power, colour[2] * power];

interface Place {
  x: number;
  z: number;
  y?: number;
  turn?: number;
  size?: number;
}
const matrixOf = (p: Place) => new THREE.Matrix4().compose(new THREE.Vector3(p.x, p.y ?? 0, p.z), new THREE.Quaternion().setFromAxisAngle(THREE.Object3D.DEFAULT_UP, p.turn ?? 0), new THREE.Vector3().setScalar(p.size ?? 1));
/** Copies of one model, one draw for each of its materials. */
function repeat(model: THREE.Object3D, places: Place[]) {
  const group = new THREE.Group();
  model.updateMatrixWorld(true);
  model.traverse((o) => {
    const m = o as THREE.Mesh;
    if (!m.isMesh) return;
    const copy = new THREE.InstancedMesh(m.geometry, m.material, places.length);
    places.forEach((p, i) => copy.setMatrixAt(i, matrixOf(p).multiply(m.matrixWorld)));
    [copy.castShadow, copy.receiveShadow] = [m.castShadow, m.receiveShadow];
    copy.computeBoundingSphere();
    group.add(copy);
  });
  return group;
}
/** Gathers still meshes into one for each material. */
class Still {
  private readonly parts = new Map<THREE.Material, { list: THREE.BufferGeometry[]; shadow: boolean }>();
  readonly group = new THREE.Group();
  put(model: THREE.Object3D, at: Place) {
    const place = matrixOf(at);
    model.updateMatrixWorld(true);
    model.traverse((o) => {
      const m = o as THREE.Mesh;
      if ((m as THREE.InstancedMesh).isInstancedMesh) {
        // Already one draw for many; it only needs to be in its place.
        const copy = m.clone();
        copy.matrixAutoUpdate = false;
        copy.matrix.copy(place).multiply(m.matrixWorld);
        this.group.add(copy);
      } else if (m.isMesh) this.add(m.material as THREE.Material, m.geometry.applyMatrix4(place.clone().multiply(m.matrixWorld)), m.castShadow);
    });
  }
  add(material: THREE.Material, g: THREE.BufferGeometry, shadow = false) {
    const p = this.parts.get(material);
    if (p) p.list.push(g);
    else this.parts.set(material, { list: [g], shadow });
  }
  settle() {
    for (const [material, { list, shadow }] of this.parts) {
      const mesh = new THREE.Mesh(joined(list), material);
      [mesh.castShadow, mesh.receiveShadow] = [shadow, true];
      this.group.add(mesh);
    }
    this.parts.clear();
    return this.group;
  }
}

/** Rows of stones that follow the hill, with the lane, the trees and the standing buildings left clear. */
function stonesOf(trees: Tree[]) {
  const random = mulberry(2140);
  const old: cemetery.MonumentKind[] = ["marble", "obelisk", "urn", "marble", "celtic", "cross", "ledger", "marble", "serpentine"];
  const newer: cemetery.MonumentKind[] = ["serpentine", "slant", "flat", "companion", "bevel", "serpentine", "military", "slant", "companion"];
  const near = trees.filter((t) => t.x > 40 && t.x < 150 && t.z < -40);
  const list: { kind: cemetery.MonumentKind; variant: number; at: Place }[] = [];
  for (let z = -45; z > -121; z -= 3.35)
    for (let x = 44; x < 140; x += 1.62) {
      if (random() < 0.2 || land.fromLane(x, z) < 3.3) continue;
      if (Math.hypot(x - land.plot.x, z - land.plot.z) < 6.4 || Math.hypot(x - 92, z + 86) < 5.6 || Math.hypot(x - 74.5, z + 81) < 4.6) continue;
      if (near.some((t) => Math.hypot(t.x - x, t.z - z) < 1.5)) continue;
      // The oldest graves are on the crown of the hill; the soldiers lie together.
      const up = Math.hypot((x - 92) / 26, (z + 88) / 18);
      const kind = x > 124 && z < -84 ? "military" : up < 1 ? old[Math.floor(random() * old.length)]! : newer[Math.floor(random() * newer.length)]!;
      // Two sorts of each are enough that no neighbours match.
      list.push({ kind, variant: Math.floor(random() * Math.min(2, cemetery.variants[kind])), at: { x: x + (random() - 0.5) * 0.16, z: z + (random() - 0.5) * 0.12, y: land.ground(x, z) - 0.02, turn: (random() - 0.5) * (up < 1 ? 0.1 : 0.03) } });
      if (kind === "companion" || kind === "ledger") x += 1.1;
    }
  return list;
}

export function createTown(canvas: HTMLCanvasElement | OffscreenCanvas, options: TownOptions) {
  const { works } = options;
  const rich = options.bloom;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: !rich, powerPreference: "high-performance" });
  renderer.toneMapping = THREE.AgXToneMapping;
  renderer.toneMappingExposure = 2.2;
  renderer.shadowMap.enabled = options.shadows;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(30, 1.6, 1.5, 1400);
  const still = new Still();
  const lamps: Lamp[] = [];
  const rooms: Room[] = [];
  const stand = options.look ?? looks.hero;
  const eye = new THREE.Vector3(...stand.from);
  /** Whether something `r` metres round could come into the picture, with room for the camera to lean. */
  const sees = (() => {
    const wide = (stand.shift ? 1 + 2 * Math.abs(stand.shift[0]) : 1) * 1.08;
    const c = new THREE.PerspectiveCamera(stand.fov * 1.25, (options.aspect ?? 1.8) * wide, 0.5, 2000);
    c.position.copy(eye);
    c.lookAt(...stand.to);
    c.updateMatrixWorld();
    const f = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(c.projectionMatrix, c.matrixWorldInverse));
    const ball = new THREE.Sphere();
    return (x: number, z: number, r: number, y = 0) => f.intersectsSphere(ball.set(ball.center.set(x, y + r / 2, z), r));
  })();

  /* ---------- Ground ---------- */
  const { nursing, hospice, hospital } = stops as Record<string, land.P2>;
  const sweep = (x: number, side: "n" | "s") => [-SWEEP, SWEEP].map((d): land.Way => ({ side, at: x + d, width: 5.4 }));
  /** The drives of the houses along one side of a street. */
  const lots = (street: number, side: "n" | "s") => houses.filter((v) => streetOf(v) === street && facing(v) === (side === "s" ? 1 : -1)).map((v): land.Way => ({ side, ...driveOf(v) }));
  const g = land.lay({
    care: [{ side: "s", at: loop.in, width: 5.6 }, { side: "s", at: loop.out, width: 5.6 }],
    west: [...sweep(nursing![0], "s"), ...lots(main, "s"), ...lots(second, "n")],
    second: [...sweep(hospice![0], "s"), ...lots(second, "s"), ...lots(third, "n")],
    third: [...sweep(hospital![0], "s"), ...lots(third, "s"), ...lots(fourth, "n")],
    fourth: lots(fourth, "s"),
  });
  const [turf, concrete, asphalt, white, yellow] = [land.endless(stuff.turf("#e9dfc0"), "turf", "#7d7349", 0.6, 0.2), land.endless(stuff.concrete("#cfcdc6"), "walks", "#6b675d", 0.15, 0.14), land.endless(stuff.asphalt("#dcdbd8"), "street", "#38383a", 0.4, 0.16), stuff.flat("#d3d1c8", 0.7), stuff.flat("#c79a34", 0.7)];
  for (const x of g.lawn) still.add(turf, x);
  still.add(turf, land.ridges());
  for (const x of [...g.kerb, ...g.walk]) still.add(concrete, x);
  for (const x of [...g.road, ...g.drive]) still.add(asphalt, x);
  for (const x of g.paint) still.add(white, x);
  for (const x of g.yellow) still.add(yellow, x);
  const pave = (m: THREE.Material, c: land.P2[], y = 0.02) => still.add(m, land.patch(c, y));
  const edge = main - land.HALF - 1.5;
  // The loop past the receiving doors, the aprons, and the visitors' lot.
  const [near, wide] = [20.7, 28.8];
  pave(asphalt, [[loop.in - 2.8, edge], [loop.in - 2.8, 20.2], [16.4, 20.2], [16.4, near], [loop.out + 2.8, near], [98.4, near], [98.4, wide], [loop.out + 2.8, wide], [loop.out + 2.8, edge], [loop.out - 2.8, edge], [loop.out - 2.8, wide], [loop.in + 2.8, wide], [loop.in + 2.8, edge]]);
  pave(asphalt, land.rect(87, 98.4, -1, near), 0.021);
  pave(concrete, land.rect(49.6, 62.4, 12, near), 0.024);
  pave(concrete, land.rect(70.6, 83.4, 12, near), 0.024);
  pave(concrete, land.rect(32.6, 45.4, 12, near), 0.024);
  for (let i = 0; i <= 7; i++) pave(white, land.rect(93, 98.2, -0.6 + i * 2.8, -0.5 + i * 2.8), 0.026);
  // Drop-off drives, and the walks from the kerb to the doors.
  for (const [[x, z], street] of [[nursing!, main], [hospice!, second], [hospital!, third]] as const) {
    const s = street - land.HALF - 1.5;
    const turns = bends.filter((b) => b.z === z + 2.6).sort((a, b) => a.x - b.x).map(rounded);
    pave(asphalt, [[x - SWEEP - 2.7, s], [x - SWEEP - 2.7, z - 2.6], [x + SWEEP + 2.7, z - 2.6], [x + SWEEP + 2.7, s], [x + SWEEP - 2.7, s], ...turns[1]!.reverse(), ...turns[0]!, [x - SWEEP + 2.7, s]]);
    pave(concrete, land.rect(x - 1.6, x + 1.6, z - 2.6 - (street === third ? 7.4 : 10), z - 2.6), 0.018);
  }
  pave(concrete, land.rect(-0.4, 8, -62.2, -59.8), 0.018);
  const cars: Place[][] = [[], [], [], []];
  const random = mulberry(911);
  for (const house of houses) {
    const [[v, x, z, turn], d, { at, width }] = [house, facing(house), driveOf(house)];
    const kerb = streetOf(house) - d * (land.HALF + 1.5);
    pave(concrete, land.rect(at - width / 2, at + width / 2, Math.min(kerb, z - d * 2), Math.max(kerb, z - d * 2)), 0.019);
    pave(concrete, land.rect(x - 0.6, x + 0.6, Math.min(kerb - d * 0.6, z), Math.max(kerb - d * 0.6, z)), 0.017);
    // Beside the house, or in front of the garage on one half of its drive.
    const [side, out] = v === 3 ? [random() < 0.5 ? -1.25 : 1.25, 4.6] : [0, 1.5];
    if (random() < 0.7) cars[Math.floor(random() * 4)]!.push({ x: at + side, z: z + d * (out + random() * 2), y: v === 3 ? 0.03 : 0.02, turn: random() < 0.6 ? (turn ? 0 : Math.PI) : turn });
  }
  for (const i of [0, 2, 3, 5]) cars[(i * 3) % 4]!.push({ x: 95.6, z: 0.9 + i * 2.8, y: 0.02, turn: i % 2 ? WEST : -WEST });
  for (const [x, z, t] of [[-118, main - land.HALF + 1.05, WEST], [-131, main - land.HALF + 1.05, WEST], [-101, main - land.HALF + 1.05, WEST], [-146, main + land.HALF - 1.05, -WEST]] as const) cars[Math.floor(random() * 4)]!.push({ x, z, y: -land.KERB, turn: t });

  /* ---------- Buildings ---------- */
  const [care, chapel, garage] = [campus.careCenter(), campus.crematory(), campus.garage()];
  const inside = (at: V3, x0: number, x1: number, z0: number, z1: number, high: number, light: V3) => rooms.push({ low: [at[0] + x0, 0.02, at[2] + z0], high: [at[0] + x1, high, at[2] + z1], light });
  inside(CARE, -19.8, 5.9, -14.8, -0.16, 3.4, lit([1, 0.74, 0.5], 3));
  inside(CARE, 6.16, 19.84, -14.84, -0.16, 4.1, lit([0.88, 0.96, 1], 4.4));
  inside(CREMATORY, -7.3, 7.3, -13.4, -0.16, 4.4, lit([1, 0.82, 0.62], 3.6));
  inside(GARAGE, -5.9, 5.9, -7.8, -0.16, 3.2, lit([0.95, 0.96, 1], 3));
  const settled = (model: THREE.Object3D, at: Place) => still.put(model, at);
  /** A model that is only made if it will be seen. */
  const seen = (model: () => THREE.Object3D, at: Place, r: number) => sees(at.x, at.z, r, at.y) && settled(model(), at);
  const visible = (places: Place[], r: number) => places.filter((p) => sees(p.x, p.z, r, p.y));
  settled(care.group, { x: CARE[0], z: CARE[2] });
  settled(chapel.group, { x: CREMATORY[0], z: CREMATORY[2] });
  settled(garage.group, { x: GARAGE[0], z: GARAGE[2] });
  seen(buildings.nursingHome, placesOf.nursing, 26);
  seen(buildings.hospice, placesOf.hospice, 24);
  seen(buildings.hospital, placesOf.hospital, 42);
  seen(buildings.examiner, placesOf.examiner, 24);
  seen(buildings.church, churchAt, 26);
  for (const v of [0, 1, 2, 3, 4, 5] as const) {
    const at = visible(houses.filter(([k]) => k === v).map(([, x, z, turn]) => ({ x, z, turn })), 14);
    if (at.length) scene.add(repeat(buildings.house(v), at));
  }
  for (const v of [0, 1, 2, 3] as const) {
    const at = visible(shops.filter(([k]) => k === v).map(([, x]) => ({ x, z: SHOPS })), 18);
    if (at.length) scene.add(repeat(buildings.shop(v), at));
    const parked = visible(cars[v]!, 4);
    for (const close of [true, false]) {
      const here = parked.filter((p) => Math.hypot(p.x - eye.x, p.z - eye.z) < (rich ? 45 : 25) === close);
      if (here.length) scene.add(repeat(vehicles.car(v, close), here));
    }
  }

  /* ---------- Machines that are really there ---------- */
  const fridge = cooler(works, 3);
  fridge.group.position.set(CARE[0] + 12.5, campus.FLOOR, CARE[2] - 12.3);
  const oven = chamber(works, false);
  oven.group.position.set(CREMATORY[0], campus.FLOOR, CREMATORY[2] - 7.6);
  scene.add(fridge.group, oven.group);

  /* ---------- Cemetery ---------- */
  const trees = treesOf();
  seen(() => cemetery.gateway(6.4), { x: GATE[0], z: GATE[2] }, 8);
  settled(cemetery.fence([[42, -36], [99.9, -36]]), { x: 0, z: 0 });
  settled(cemetery.fence([[108.1, -36], [146, -36]]), { x: 0, z: 0 });
  const above = (x: number, z: number) => land.ground(x, z);
  seen(cemetery.mausoleum, { x: 92, z: -87, y: above(92, -86) - 0.15 }, 8);
  seen(cemetery.columbarium, { x: 74.5, z: -81, y: above(74.5, -80) - 0.05, turn: 0.5 }, 7);
  settled(cemetery.bench(0), { x: 78.5, z: -77, y: above(78.5, -77), turn: Math.PI + 0.5 });
  settled(cemetery.bench(1), { x: 99, z: -80, y: above(99, -80), turn: -0.6 });
  seen(cemetery.graveside, { x: land.plot.x, z: land.plot.z, y: above(land.plot.x, land.plot.z) }, 5);
  seen(cemetery.chairs, { x: land.plot.x, z: land.plot.z + 3.4, y: above(land.plot.x, land.plot.z), turn: Math.PI }, 5);
  settled(cemetery.flagpole(), { x: 113, z: -30 });
  still.add(asphalt, land.ribbon(land.lane.getSpacedPoints(300), 1.75, 0.07));
  const stones = new Map<string, { kind: cemetery.MonumentKind; variant: number; places: Place[] }>();
  for (const s of stonesOf(trees)) {
    if (!sees(s.at.x, s.at.z, 2, s.at.y)) continue;
    const key = s.kind + s.variant;
    if (!stones.has(key)) stones.set(key, { ...s, places: [] });
    stones.get(key)!.places.push(s.at);
  }
  for (const { kind, variant, places } of stones.values()) scene.add(repeat(cemetery.monument(kind, variant), places));
  const posts: Place[] = [0.09, 0.2, 0.31, 0.43, 0.56, 0.69, 0.82, 0.94].map((t) => {
    const [p, d] = [land.lane.getPointAt(t), land.lane.getTangentAt(t)];
    const [x, z] = [p.x - d.z * 2.5, p.z + d.x * 2.5];
    return { x, z, y: above(x, z) };
  });
  const lanterns = visible(posts, 4);
  if (lanterns.length) scene.add(repeat(cemetery.lantern(), lanterns));
  for (const p of posts) lamps.push({ at: [p.x, p.y! + 3.3, p.z], light: lit([1, 0.72, 0.44], 46) });

  /* ---------- Street lamps, and lamps at the doors ---------- */
  const lampPlaces: Place[] = lampsOf();
  const lamp = land.streetLamp();
  const post = new THREE.Group();
  for (const [m, list] of [[lamp.materials.steel, lamp.steel], [lamp.materials.head, [lamp.head]], [lamp.materials.lens, [lamp.lens]]] as const) {
    const mesh = new THREE.Mesh(joined([...list]), m);
    mesh.castShadow = m !== lamp.materials.lens;
    post.add(mesh);
  }
  const inSight = visible(lampPlaces, 9);
  if (inSight.length) scene.add(repeat(post, inSight));
  const head = new THREE.Vector3();
  for (const p of lampPlaces) {
    head.set(...lamp.light).applyMatrix4(matrixOf(p));
    lamps.push({ at: [head.x, head.y, head.z], light: lit([1, 0.79, 0.56], 150) });
  }
  const door = (x: number, z: number, turn: number, high: number, out: number, power: number) => {
    const [fx, fz] = [Math.sin(turn), Math.cos(turn)];
    lamps.push({ at: [x + fx * out, high, z + fz * out], light: lit([1, 0.66, 0.36], power), face: [fx, fz] });
  };
  for (const [, x, z, turn] of houses) door(x, z, turn, 2.6, 0.9, 5);
  for (const [, x] of shops) door(x, SHOPS, 0, 3, 1, 16);
  for (const [x, high, out, power] of [[CARE[0] - 15.5, 3.3, 3.4, 22], [CARE[0] - 6.5, 2, 1.2, 9], [CARE[0] + 1, 2, 1.2, 7], [CARE[0] + 10, 3.6, 1.4, 16], [CARE[0] + 16, 3.6, 1.4, 16], [CREMATORY[0], 3.6, 1.6, 22], [GARAGE[0] - 3.6, 3.2, 1.4, 11], [GARAGE[0] + 3.6, 3.2, 1.4, 11]] as const) door(x, 12, 0, high, out, power);
  door(placesOf.nursing.x, placesOf.nursing.z, 0, 3, 5, 24);
  door(placesOf.hospice.x, placesOf.hospice.z, 0, 3, 5.5, 20);
  door(placesOf.hospital.x, placesOf.hospital.z, 0, 4, 6.5, 60);
  door(placesOf.examiner.x, placesOf.examiner.z, WEST, 3.4, 5, 24);
  door(churchAt.x, churchAt.z, 0, 3, 1.5, 14);
  lamps.push({ at: [land.plot.x + 3.6, above(land.plot.x, land.plot.z) + 2.6, land.plot.z + 1.6], light: lit([1, 0.7, 0.42], 7) });
  scene.add(still.settle());

  /* ---------- Trees and the wind in them ---------- */
  const species = new Map<string, { kind: number; seed: number; level: keyof typeof details; places: { x: number; y: number; z: number; turn: number; size: number }[] }>();
  trees.forEach((t, i) => {
    if (!sees(t.x, t.z, 11 * t.size + 3, land.ground(t.x, t.z))) return;
    const d = Math.hypot(t.x - eye.x, 6 - eye.y, t.z - eye.z);
    const level = d < 30 && rich ? "near" : d < (rich ? 85 : 45) ? "middle" : d < (rich ? 215 : 130) ? "far" : "distant";
    const seed = level === "distant" ? 11 : 11 + (i % 2) * 12;
    const key = `${t.kind} ${seed} ${level}`;
    if (!species.has(key)) species.set(key, { kind: t.kind, seed, level, places: [] });
    species.get(key)!.places.push({ x: t.x, y: land.ground(t.x, t.z) - 0.05, z: t.z, turn: (i * 2.39996) % (Math.PI * 2), size: t.size });
  });
  const plantings = [...species.values()].map((s) => {
    const [shape] = tree(s.kind, s.seed, [details[s.level]]);
    return { ...s, shape: shape! };
  });
  // One wind for every tree near enough to see move; the woods on the ridges stand still.
  const moving = plantings.filter((p) => p.level !== "distant");
  const wood = works.plant(moving.flatMap((p) => p.places.flatMap((at) => [p.kind, p.shape.height * at.size, at.x, at.z])), 3.4, 5);
  const crowns = plantings.map((p) => {
    const stand = wood.stands.find((s) => s.species === p.kind);
    const made = plant({ shape: p.shape, materials: treeMaterials(p.kind, p.shape.height, stand?.shape ?? [0, 0.09, 0.33, 0.66, 1], true), places: p.places }, options.shadows && p.level !== "distant");
    scene.add(made.group);
    return { ...made, count: p.places.length, moves: p.level !== "distant" };
  });

  // What has come down already lies under them.
  const lying = new THREE.PlaneGeometry(1, 1, 6, 6).rotateX(-Math.PI / 2);
  for (const kind of [0, 1, 2] as const) {
    const under = trees.filter((t) => t.kind === kind && t.x > -170 && t.x < 165 && t.z > -170 && sees(t.x, t.z, 9));
    if (!under.length) continue;
    const leaves = new THREE.MeshStandardMaterial({ map: litter(kind, 11), alphaTest: 0.5, roughness: 0.9, polygonOffset: true, polygonOffsetFactor: -1 });
    const list = under.map((t, i) => {
      const width = 9 + 8 * t.size;
      const sheet = lying.clone().applyMatrix4(matrixOf({ x: t.x, z: t.z, turn: i * 1.7 }).scale(new THREE.Vector3(width, 1, width)));
      const p = sheet.getAttribute("position") as THREE.BufferAttribute;
      for (let k = 0; k < p.count; k++) p.setY(k, land.ground(p.getX(k), p.getZ(k)) + 0.03);
      return sheet;
    });
    const carpet = new THREE.Mesh(joined(list), leaves);
    carpet.receiveShadow = true;
    scene.add(carpet);
  }

  /* ---------- Vans ---------- */
  const vans = stalls.map((_, i) => {
    const v = rich ? vehicles.van() : vehicles.vanFar();
    scene.add(v.group);
    // Shadows are drawn once every few minutes of the night, and a van would drive out of its own.
    v.group.traverse((o) => (o.castShadow = false));
    // A lamp's mirror and lens throw most of its light far down the road, so it doesn't fall off as a bare bulb's does.
    const beam = new THREE.SpotLight(0xfff0d8, 0, 55, 0.52, 1, 0);
    beam.position.set(0, 0.75, 2.35);
    beam.target.position.set(0, -0.5, 14);
    v.body.add(beam, beam.target);
    // Shade under the body, which no lamp reaches.
    const dark = new THREE.Mesh(new THREE.PlaneGeometry(2.5, 5.9).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: smudge(), transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, color: 0x000000 }));
    dark.position.y = 0.012;
    v.group.add(dark);
    const machine = works.machine("van");
    machine.set("cruise", 11.5);
    return { ...v, beam, i, machine, way: "" };
  });
  /** Stands a van a share of the way along one of its drives, unless it is there already. */
  const put = (i: number, place: string, back: boolean, share: number) => {
    const v = vans[i]!;
    const way = `${place} ${back}`;
    if (v.way !== way) {
      v.way = way;
      v.machine.course(corners(place, back, i));
    }
    if (Math.abs(v.machine.state.progress! - share) > 0.012) {
      v.machine.set("place", share);
      v.machine.step(0);
    }
    return v.machine;
  };
  /** The street is a kerb below the lawns and drives. */
  const under = (x: number, z: number) => {
    const depth = Math.max(
      ...land.across.map((s, i) => land.HALF + 0.1 - Math.abs(z - s) - (i && x > elm + land.HALF ? 99 : 0)),
      ...land.up.map((s) => land.HALF + 0.1 - Math.abs(x - s) - (z > main ? 99 : 0)),
    );
    return 0.02 - (land.KERB + 0.02) * THREE.MathUtils.smoothstep(depth, -1.5, 0.1);
  };

  /* ---------- Sky, sun, moon and lamps ---------- */
  const sky = createSky({ sunRound: 60 });
  sky.dome.scale.setScalar(1200);
  scene.add(sky.dome);
  const beam = new THREE.DirectionalLight(0xffffff, 1);
  beam.castShadow = options.shadows;
  beam.shadow.mapSize.set(4096, 4096);
  Object.assign(beam.shadow.camera, { left: -150, right: 150, top: 130, bottom: -130, near: 20, far: 620 });
  beam.shadow.bias = -0.0004;
  beam.shadow.normalBias = 0.12;
  beam.shadow.radius = 3;
  beam.target.position.set(20, 0, -40);
  scene.add(beam, beam.target);
  scene.fog = new THREE.FogExp2(0x10141c, 0.0016);
  const walls = (x: number, z: number, wide: number, deep: number, top: number, turn = 0) => {
    const c = Math.cos(turn);
    const [half, back] = [wide / 2, deep * c];
    return Math.abs(c) < 0.5 ? { low: [x, z - half] as land.P2, high: [x + deep, z + half] as land.P2, top } : { low: [x - half, Math.min(z, z - back)] as land.P2, high: [x + half, Math.max(z, z - back)] as land.P2, top };
  };
  const at = placesOf;
  const field = lampField(
    [-170, -170, 165, 70],
    lamps,
    rooms,
    [
      walls(CARE[0], CARE[2], 40, 15, 4.3), walls(GARAGE[0], GARAGE[2], 12, 7.9, 3.4), walls(CREMATORY[0], CREMATORY[2], 15, 13.6, 4.8),
      walls(at.nursing.x, at.nursing.z, 38, 11, 12), walls(at.hospice.x, at.hospice.z, 30, 15, 3.6), walls(at.hospital.x, at.hospital.z, 56, 27, 22), walls(at.examiner.x, at.examiner.z + 4, 26, 18, 5, WEST), walls(churchAt.x, churchAt.z, 9, 19, 7), walls(-124.2, SHOPS, 63, 14, 5),
      ...houses.map(([v, x, z, turn]) => {
        const [left, right, back] = reach[v];
        return walls(x, z, left + right - 1, back - 0.6, 5, turn);
      }),
    ],
    trees.filter((t) => t.x > -180 && t.x < 170 && t.z > -180).map((t) => {
      const [high, wide] = [[18, 6.5], [18, 5.6], [22, 7], [22, 3.6], [25, 4.6], [9, 2], [13, 5.6]][t.kind]! as [number, number];
      return { at: [t.x, high * t.size * 0.6, t.z] as V3, radius: Math.min(wide, high * 0.4) * t.size, thick: [0.22, 0.2, 0.05, 0.4, 0.3, 0.6, 0.25][t.kind]! };
    }),
  );
  field.light(scene);
  lightsOn(1);
  // One porch light left on for a family that waits.
  const porch = new THREE.PointLight(0xffb066, 0, 22, 1.8);
  scene.add(porch);
  renderer.shadowMap.autoUpdate = false;
  let shone = Infinity;
  function shine(minutes: number) {
    if (Math.abs(minutes - shone) < 4) return;
    shone = minutes;
    const { sun, moon } = heavens(SIX_PM + minutes * 60, LATITUDE, LONGITUDE);
    const light = sky.set(sun.height, { sunRound: sun.round, moon });
    beam.color.copy(light.color);
    beam.intensity = light.strength * 2.2;
    beam.position.copy(light.from).multiplyScalar(300).add(beam.target.position);
    scene.environment = sky.surround(renderer);
    scene.environmentIntensity = sun.height < -6 ? 5 : 1.7;
    (scene.fog as THREE.FogExp2).color.copy(light.horizon).multiplyScalar(0.8);
    renderer.shadowMap.needsUpdate = true;
  }

  /* ---------- Camera, size and frame ---------- */
  let composer: EffectComposer | undefined;
  if (rich) {
    composer = new EffectComposer(renderer, deepTarget(options.samples ?? 4));
    composer.addPass(new RenderPass(scene, camera));
    const shade = new ContactPass(camera);
    [shade.reach, shade.strength] = [1.1, 1.3];
    composer.addPass(shade);
    composer.addPass(new UnrealBloomPass(new THREE.Vector2(4, 4), 0.24, 0.5, 1));
    composer.addPass(new OutputPass());
  }
  let [w, h] = [1, 1];
  let look: Look = options.look ?? looks.hero;
  const goal = new THREE.Vector3();
  const aim = (dx = 0, dy = 0) => {
    eye.set(...look.from);
    goal.set(...look.to);
    const away = eye.clone().sub(goal).applyAxisAngle(THREE.Object3D.DEFAULT_UP, dx);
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
  const spots: Record<string, V3> = {
    cooler: [CARE[0] + 13, 0, CARE[2] - 6],
    crematory: [CREMATORY[0], 0, CREMATORY[2] - 2],
    grave: [land.plot.x, above(land.plot.x, land.plot.z), land.plot.z],
    nursing: [placesOf.nursing.x, 0, placesOf.nursing.z],
    hospice: [placesOf.hospice.x, 0, placesOf.hospice.z],
    home: [placesOf.home.x, 0, placesOf.home.z],
    hospital: [placesOf.hospital.x, 0, placesOf.hospital.z],
    examiner: [placesOf.examiner.x, 0, placesOf.examiner.z],
  };
  const projected = new THREE.Vector3();
  let [kept, held, time] = [-1, 0, 0];

  return {
    renderer,
    scene,
    /** Sizes the picture in CSS pixels. */
    size(width: number, height: number, ratio: number) {
      [w, h] = [width, height];
      renderer.setPixelRatio(ratio);
      renderer.setSize(w, h, false);
      composer?.setPixelRatio(ratio);
      composer?.setSize(w, h);
      aim();
    },
    look(next: Look) {
      look = next;
      aim();
    },
    /** Leans the camera a little: radians around the scene, and metres up. */
    lean: aim,
    show(live: Live, seconds: number) {
      const passed = Math.min(0.1, Math.max(0, seconds - time));
      time = seconds;
      shine(live.minutes ?? 0);
      const full = Math.min(3, live.occupied);
      if (full !== kept) {
        fridge.machine.set("fill", (kept = full));
        fridge.step(1 / 60);
      }
      // Leaves need no more than thirty new positions a second.
      held += passed;
      if (held >= 1 / 30 || !seconds) {
        const wind = wood.blow(Math.max(held, 1 / 60));
        blowing.value += held;
        held = 0;
        let i = 0;
        for (const c of crowns) {
          if (!c.moves) continue;
          (c.wind.array as Float32Array).set(wind.subarray(i, (i += c.count * 4)));
          c.wind.needsUpdate = true;
        }
      }
      vans.forEach((v) => {
        const trip = live.vans[v.i];
        v.group.visible = v.i < live.vans.length;
        // Parked, it stands where its last drive ended, or where the next will start.
        const home = v.way.endsWith("true") && v.machine.state.progress! > 0.99;
        const p = (trip ? put(v.i, trip.place, trip.back, trip.along) : home ? v.machine : put(v.i, "nursing", false, 0)).state as Record<string, number>;
        v.group.position.set(p.x!, under(p.x!, p.z!), p.z!);
        v.group.rotation.y = p.heading!;
        v.body.position.y = p.heave!;
        v.body.rotation.set(p.pitch!, 0, p.roll!);
        v.wheels.forEach((wheel, k) => wheel.rotation.set(p[`spin${k}`]!, k === 0 ? p.steerLeft! : k === 1 ? p.steerRight! : 0, 0, "YXZ"));
        v.steering[0].rotation.y = p.steerLeft!;
        v.steering[1].rotation.y = p.steerRight!;
        const on = !!trip;
        const blink = on && (seconds * 1.5) % 1 < 0.55;
        // Turning toward greater headings is turning left.
        vehicles.shine(v.lamps, { head: on ? 7 : 0, tail: on ? 1.3 : 0, brake: on && p.pull! < -0.25 ? 5 : 0, indicatorLeft: blink && p.turning! > 0 ? 5 : 0, indicatorRight: blink && p.turning! < 0 ? 5 : 0 });
        v.beam.intensity = on ? 22 : 0;
      });
      const waits = live.waiting[0];
      porch.intensity = waits ? 40 : 0;
      if (waits) {
        const p = placesOf[waits as keyof typeof placesOf] as Place;
        porch.position.set(p.x + Math.sin(p.turn ?? 0) * 3.2, 3, p.z + Math.cos(p.turn ?? 0) * 3.2);
      }
    },
    /** Drives a van on from a share of its way, and says how much of it is then behind it: 1 when it has stopped at the end. */
    drive(van: number, place: string, back: boolean, share: number, seconds: number) {
      const m = put(van, place, back, share);
      m.set("go", 1);
      // The engine takes a quarter of a second at a time.
      for (let left = seconds; left > 1e-9; left -= 0.25) m.step(Math.min(0.25, left));
      return m.state.going ? Math.min(0.9999, m.state.progress!) : 1;
    },
    /** Builds every shader the scene needs, side by side where the browser can. */
    async ready() {
      shine(0);
      await renderer.compileAsync(scene, camera);
    },
    render() {
      if (composer) composer.render();
      else renderer.render(scene, camera);
    },
    /** Where a named spot, or a van, falls in the picture, in CSS pixels. */
    find(id: string, height: number): [x: number, y: number, inside: boolean] {
      if (/^van\d$/.test(id)) projected.copy(vans[Number(id.slice(3))]!.group.position);
      else projected.set(...spots[id]!);
      projected.y += height;
      projected.project(camera);
      const [x, y] = [((projected.x + 1) / 2) * w, ((1 - projected.y) / 2) * h];
      return [x, y, projected.z < 1 && x > 0 && x < w && y > 0 && y < h];
    },
    exposure(v: number) {
      renderer.toneMappingExposure = v;
    },
    dispose() {
      composer?.dispose();
      field.dispose();
      sky.dispose();
      renderer.dispose();
    },
  };
}
export type Town = ReturnType<typeof createTown>;

/** A soft dark patch. */
function smudge() {
  const n = 32;
  const data = new Uint8Array(n * n * 4);
  for (let i = 0; i < n * n; i++) {
    const [x, y] = [((i % n) + 0.5) / n - 0.5, (Math.floor(i / n) + 0.5) / n - 0.5];
    const d = Math.max(0, 1 - Math.hypot(Math.max(0, Math.abs(x) - 0.26), Math.max(0, Math.abs(y) - 0.34)) / 0.17);
    data.set([255, 255, 255, 205 * d * d * (3 - 2 * d)], i * 4);
  }
  const t = new THREE.DataTexture(data, n, n);
  t.minFilter = t.magFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  return t;
}
