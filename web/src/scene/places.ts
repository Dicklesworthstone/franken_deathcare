/** Where everything in the town stands: buildings, house lots, trees and street lamps. Nothing here draws. */
import { mulberry } from "../model/random";
import { loop, stops, SWEEP } from "./drives";
import type { V3 } from "./kit";
import * as land from "./land";

export const [main, second, third, fourth] = land.across as [number, number, number, number];
export const [elm, oak, far] = land.up as [number, number, number];
/** The turn of a building that faces west. */
export const WEST = -Math.PI / 2;
const { nursing, hospice, hospital, home } = stops as Record<string, land.P2>;
export const placesOf = {
  nursing: { x: nursing![0], z: 12 },
  hospice: { x: hospice![0], z: -52.6 },
  home: { x: home![0], z: -46 },
  hospital: { x: hospital![0], z: -118.6 },
  examiner: { x: 14, z: -61, turn: WEST },
};
export const churchAt = { x: -124, z: -46 };
/** The care centre, the garage and the crematory, by the middle of the front wall. */
export const CARE: V3 = [26, 0, 12];
export const GARAGE: V3 = [56, 0, 12];
export const CREMATORY: V3 = [77, 0, 12];

/** House lots: which model, where its front door is, and which way it faces: 0 is south, half a turn is north. */
export type House = [variant: 0 | 1 | 2 | 3 | 4 | 5, x: number, z: number, turn: number];
export const houses: House[] = [
  [0, placesOf.home.x, placesOf.home.z, 0],
  [5, -68.6, -14.5, Math.PI], [2, -53.6, -14, Math.PI], [0, -38.2, -15, Math.PI], [4, -22.5, -14, Math.PI],
  [3, -101.2, -46, 0], [4, -146, -47, 0],
  [2, -103, -14, Math.PI], [0, -118.5, -15, Math.PI], [5, -134, -14, Math.PI], [1, -149.5, -13, Math.PI],
  [4, -70, -80, Math.PI], [2, -55, -80, Math.PI], [3, -101, -80, Math.PI], [0, -119.2, -81, Math.PI], [2, -134.4, -80, Math.PI], [5, -149.4, -80, Math.PI],
  [5, -101.7, -113, 0], [0, -116.5, -114, 0], [3, -131.7, -113, 0], [4, -149.2, -113, 0],
  [1, -103, -145, Math.PI], [2, -118.5, -146, Math.PI], [4, -134, -146, Math.PI], [0, -149.5, -147, Math.PI],
  [3, -22, -179, 0], [0, -42, -180, 0], [5, -60, -179, 0], [1, -102, -178, 0], [4, -118, -179, 0],
  [2, -182, -46, 0], [1, -197, -46, 0], [0, -182, -114, 0], [5, -198, -113, 0], [3, -182, -14, Math.PI], [4, -202, -14, Math.PI], [0, -184, 14, 0], [2, -200, 14, 0], [5, -218, 14, 0],
];
/** How far each model reaches from its front door: left and right of it, back, and forward to the last step. */
export const reach: Record<House[0], [left: number, right: number, back: number, front: number]> = {
  0: [5.8, 5.8, 8.9, 2.5],
  1: [5.3, 5.3, 13.2, 3.5],
  2: [5.4, 5.4, 9.4, 1.6],
  3: [8.2, 8.6, 9.2, 5.6],
  4: [5.8, 5.8, 11.1, 3.7],
  5: [5.4, 5.4, 11, 3.3],
};
/** 1 for a house that faces south, -1 for one that faces north. */
export const facing = ([, , , turn]: House) => (turn ? -1 : 1);
/** The street in front of a house. */
export const streetOf = (house: House) => {
  const to = house[2] + facing(house) * 13;
  return land.across.reduce((a, b) => (Math.abs(b - to) < Math.abs(a - to) ? b : a));
};
/** The middle of a house's drive, by x, and its width. It leads to the ranch's garage, and runs beside the others. */
export const driveOf = (house: House) => (house[0] === 3 ? { at: house[1] + facing(house) * 5.2, width: 5.1 } : { at: house[1] + 7.6, width: 3.4 });
/** The shops on the main street, by the middle of the front. */
export const shops: [0 | 1 | 2 | 3, number][] = [[1, -97], [0, -105.4], [3, -115.2], [2, -126.5], [0, -135.6], [1, -144], [0, -152.1]];
export const SHOPS = main - land.HALF - 4.2;

/* ---------- What is taken ---------- */
type Area = [x0: number, x1: number, z0: number, z1: number];
const facade = (v: House): Area => {
  const [[left, right, back, front], d] = [reach[v[0]], facing(v)];
  const [x, z] = [v[1], v[2]];
  return d > 0 ? [x - left, x + right, z - back, z + front] : [x - right, x + left, z - front, z + back];
};
const from = ([x, , z]: V3, half: number, back: number): Area => [x - half, x + half, z - back, z];
/** Everything with walls. */
export const buildings: Area[] = [
  ...houses.map(facade),
  ...shops.map(([, x]): Area => [x - 6, x + 6, SHOPS - 15.3, SHOPS + 0.5]),
  from(CARE, 20, 15), from(GARAGE, 6, 8), from(CREMATORY, 7.5, 13.6),
  [placesOf.nursing.x - 20.1, placesOf.nursing.x + 20.1, 0.6, 17.6],
  [placesOf.hospice.x - 17.4, placesOf.hospice.x + 17.4, -68.4, -45.2],
  [placesOf.hospital.x - 29.1, placesOf.hospital.x + 29.5, -146.7, -111.1],
  [placesOf.examiner.x - 7, placesOf.examiner.x + 18.1, placesOf.examiner.z - 9.1, placesOf.examiner.z + 17.1],
  [churchAt.x - 5.4, churchAt.x + 5.4, churchAt.z - 16.3, churchAt.z + 2.4],
];
/** Drives, aprons and lots. */
export const paved: Area[] = [
  ...houses.map((v): Area => {
    const [{ at, width }, d] = [driveOf(v), facing(v)];
    const [kerb, end] = [streetOf(v) - d * land.HALF, v[2] - d * 2];
    return [at - width / 2, at + width / 2, Math.min(kerb, end), Math.max(kerb, end)];
  }),
  ...([[nursing!, main], [hospice!, second], [hospital!, third]] as const).flatMap(([[x, z], street]): Area[] => [
    [x - SWEEP - 2.7, x - SWEEP + 2.7, z - 2.6, street - land.HALF],
    [x + SWEEP - 2.7, x + SWEEP + 2.7, z - 2.6, street - land.HALF],
    [x - SWEEP, x + SWEEP, z - 2.6, z + 2.6],
  ]),
  [loop.in - 2.8, 98.4, 20.2, 28.8], [loop.in - 2.8, loop.in + 2.8, 20.2, main - land.HALF], [loop.out - 2.8, loop.out + 2.8, 20.2, main - land.HALF],
  [87, 98.4, -1, 20.7],
];
/** The rounded inner corners of the drop-off drives: where the two edges would meet, and which way along x the grass lies. */
export const bends = [nursing!, hospice!, hospital!].flatMap(([x, z]) => [1, -1].map((s) => ({ x: x - s * (SWEEP - 2.7), z: z + 2.6, s })));
const BEND = 3;
/** Such a corner's edge, from the drive in front of the house round to the one from the street. */
export const rounded = ({ x, z, s }: (typeof bends)[number]) =>
  Array.from({ length: 9 }, (_, i): land.P2 => {
    const a = (i / 8) * (Math.PI / 2);
    return [x + s * BEND * (1 - Math.sin(a)), z + BEND * (1 - Math.cos(a))];
  });
/** Whether a point is on the paving that such a corner adds. */
export const onBend = (x: number, z: number) =>
  bends.some((b) => {
    const [i, k] = [(x - b.x) * b.s, z - b.z];
    return i >= 0 && k >= 0 && i < BEND && k < BEND && Math.hypot(BEND - i, BEND - k) > BEND;
  });
/** Kerb to kerb. */
const EDGE = 300;
export const streets: Area[] = [
  [-EDGE, EDGE, main - land.HALF, main + land.HALF],
  ...[second, third, fourth].map((z): Area => [-EDGE, elm + land.HALF, z - land.HALF, z + land.HALF]),
  ...land.up.map((x): Area => [x - land.HALF, x + land.HALF, -EDGE, main]),
  [land.toGate.x - 3.4, land.toGate.x + 3.4, land.toGate.end, main],
];
/** Whether a point lies within `room` of any of them. */
export const within = (areas: Area[], x: number, z: number, room: number) => areas.some(([x0, x1, z0, z1]) => x > x0 - room && x < x1 + room && z > z0 - room && z < z1 + room);

/* ---------- Street lamps ---------- */
export interface Spot {
  x: number;
  z: number;
  /** The way its head hangs. */
  turn: number;
}
/** Lamps along the streets, on alternate sides, each moved along the kerb until it stands clear of drives and crossings. */
export function lampsOf() {
  const list: Spot[] = [];
  const setback = land.HALF + 0.55;
  const free = (x: number, z: number) => !within(paved, x, z, 0.9) && !within(streets, x, z, 0.4);
  const put = (at: (along: number) => Spot) => {
    for (let k = 0; k < 24; k++) {
      const spot = at((k % 2 ? 1 : -1) * Math.ceil(k / 2));
      if (!free(spot.x, spot.z)) continue;
      list.push(spot);
      return;
    }
    throw Error("no room for a street lamp");
  };
  for (const [z, first, last] of [[main, -240, 240], [second, -236, -14], [third, -222, -14], [fourth, -236, -14]] as const)
    for (let x = first, north = true; x <= last; x += 27, north = !north) put((d) => ({ x: x + d, z: z + (north ? -setback : setback), turn: north ? 0 : Math.PI }));
  for (const [x, first] of [[elm, 20], [oak, 8], [far, 14]] as const)
    for (let z = first, i = 0; z > -190; z -= 33, i++) if (land.across.every((s) => Math.abs(s - z) > 9)) put((d) => ({ x: x + (i % 2 ? setback : -setback), z: z + d, turn: i % 2 ? WEST : -WEST }));
  // The road to the cemetery, the loop past the receiving doors, and the visitors' lot.
  const { x } = land.toGate;
  list.push({ x: x + 3.95, z: 14, turn: WEST }, { x: x - 3.95, z: -16, turn: -WEST }, { x: 30, z: 19.8, turn: 0 }, { x: 68.8, z: 19.4, turn: 0 }, { x: 98.9, z: 9, turn: WEST });
  return list;
}

/* ---------- Trees ---------- */
export interface Tree {
  kind: number;
  x: number;
  z: number;
  size: number;
}
export function treesOf() {
  const random = mulberry(77);
  const list: Tree[] = [];
  const lamps = lampsOf();
  /** Room to grow: clear of walls, drives, streets and lamps, and of the trees that are there already. */
  const free = (x: number, z: number) =>
    !within(buildings, x, z, 2.2) && !within(paved, x, z, 0.6) && !within(streets, x, z, 0.4) && lamps.every((l) => Math.hypot(l.x - x, l.z - z) > 2.2) && list.every((t) => Math.hypot(t.x - x, t.z - z) > 2.6);
  const put = (kind: number, x: number, z: number, size = 1, loose = 0.8) => {
    const tree = { kind, x: x + (random() - 0.5) * loose, z: z + (random() - 0.5) * loose, size: size * (0.88 + random() * 0.24) };
    if (free(tree.x, tree.z)) list.push(tree);
  };
  const [oakTree, maple, elmTree, spruce, pine, cedar, willow] = [0, 1, 2, 3, 4, 5, 6];
  const kerb = land.HALF + 1.05;
  // Along the streets, on the verge, clear of corners and drives.
  const row = (kind: number, from: number, to: number, step: number, at: (v: number) => land.P2, size: number, skip: number[] = []) => {
    for (let v = from; v <= to; v += step) if (skip.every((s) => Math.abs(s - v) > 5.2)) put(kind, ...at(v), size, 0.5);
  };
  row(maple, 22, 62, 13.2, (x) => [x, main - kerb], 0.36);
  row(maple, -76, -13, 12.6, (x) => [x, main - kerb], 0.6, [nursing![0] - SWEEP, nursing![0] + SWEEP]);
  row(elmTree, -156, -92, 16, (x) => [x, main - kerb], 0.42);
  row(oakTree, -74, -12, 15.5, (x) => [x, second - kerb], 0.72, [hospice![0] - SWEEP, hospice![0] + SWEEP, placesOf.home.x]);
  row(elmTree, -75, -12, 15.5, (x) => [x, second + kerb], 0.62);
  row(maple, -156, -92, 15.5, (x) => [x, second - kerb], 0.7);
  row(oakTree, -156, -92, 15.5, (x) => [x, second + kerb], 0.66);
  row(elmTree, -74, -12, 15.5, (x) => [x, third - kerb], 0.6, [hospital![0] - SWEEP, hospital![0] + SWEEP]);
  row(maple, -74, -12, 15.5, (x) => [x, third + kerb], 0.66);
  row(oakTree, -156, -92, 15.5, (x) => [x, third - kerb], 0.66);
  row(elmTree, -156, -92, 15.5, (x) => [x, third + kerb], 0.66);
  for (const x of [elm, oak]) for (const side of [-1, 1]) row(side > 0 ? maple : oakTree, -152, 22, 15, (z) => [x + side * kerb, z], 0.55, [second, third, second - 9, third - 9, second + 9, third + 9, -61, -46, -76]);
  // Behind the care centre and between the houses.
  for (const [k, x, z, s] of [
    [oakTree, 9, -16, 0.85], [elmTree, 24, -22, 0.85], [maple, 42, -18, 0.8], [oakTree, 58, -17, 0.8], [spruce, 68, -14, 0.62], [spruce, 73, -17, 0.75], [spruce, 86, -13, 0.66],
    [oakTree, -76, 6, 0.8], [elmTree, -22, 6, 0.8], [maple, -26, -3, 0.7], [spruce, -72, -4, 0.7], [oakTree, -48, -4, 0.75], [pine, -64, -62, 0.8], [oakTree, -14, -46, 0.8], [maple, -12, -70, 0.8], [spruce, -52, -72, 0.7],
    [pine, -70, -66, 0.9], [elmTree, 37, -47, 0.8], [oakTree, 28, -78, 0.9], [maple, 8, -88, 0.8], [oakTree, 20, -110, 1], [elmTree, 10, -132, 1], [pine, 26, -126, 0.9],
    [maple, -14, 14, 0.62], [oakTree, 112, 14, 0.8], [elmTree, 126, 2, 0.9], [maple, 118, -18, 0.8], [oakTree, 140, 20, 0.9], [pine, 146, -12, 0.9], [maple, 160, 10, 0.9], [spruce, 134, -24, 0.8],
    // South of the main street, out of the way of the opening view.
    [oakTree, 92, 52, 0.75], [maple, 112, 58, 0.8], [elmTree, 134, 54, 0.8], [maple, -92, 56, 0.6], [oakTree, -112, 60, 0.7], [elmTree, -134, 56, 0.7], [pine, 150, 66, 0.9],
  ] as [number, number, number, number][]) put(k, x, z, s);
  for (const [, x, z, turn] of houses) {
    const d = turn ? -1 : 1;
    if (random() < 0.75) put([maple, oakTree, elmTree, pine][Math.floor(random() * 4)]!, x + (random() < 0.5 ? -7.6 : 7.6), z - d * (13 + random() * 5), 0.45 + random() * 0.35);
  }
  // The cemetery: oaks and cedars among the graves, willows at the foot of the hill, spruces behind.
  for (const [k, x, z, s] of [
    [oakTree, 72, -48, 0.95], [oakTree, 118, -58, 0.95], [oakTree, 93, -72, 0.8], [oakTree, 69, -103, 1], [elmTree, 126, -98, 1], [maple, 92, -112, 0.9], [willow, 49, -52, 1], [willow, 54, -112, 0.95], [willow, 138, -62, 0.9],
    [cedar, 98, -43.5, 0.8], [cedar, 110, -43.5, 0.82], [cedar, 87.4, -85, 0.7], [cedar, 97.2, -85, 0.72], [cedar, 78, -86, 0.9], [cedar, 107, -88, 0.95], [cedar, 63.5, -66, 0.9], [cedar, 121, -76, 1], [cedar, 84, -98, 0.8], [cedar, 58, -88, 0.9],
  ] as [number, number, number, number][]) put(k, x, z, s, 0.3);
  for (let x = 40; x < 150; x += 7.5) put(x % 3 < 1.4 ? spruce : pine, x, -127 - random() * 7, 0.7 + random() * 0.4, 4);
  for (let z = -120; z < -44; z += 8.5) put(z % 2 ? spruce : pine, 147, z, 0.7 + random() * 0.35, 4);
  // Woods on the ridges and at the edge of town.
  for (let i = 0; i < 620; i++) {
    const a = random() * Math.PI * 2;
    const r = 250 + 330 * random() ** 1.25;
    const [x, z] = [r * Math.cos(a), -40 + r * Math.sin(a)];
    if (land.across.some((s) => Math.abs(z - s) < 12) || land.up.some((s) => Math.abs(x - s) < 12)) continue;
    put([oakTree, maple, elmTree, pine, spruce, oakTree][Math.floor(random() * 6)]!, x, z, 0.7 + random() * 0.45);
  }
  return list;
}
