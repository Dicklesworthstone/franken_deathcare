/**
 * The materials every model shares, each made the first time it is asked for. Computing a surface
 * takes about a tenth of a second, so colours are tints of one neutral surface, never new surfaces.
 */
import * as THREE from "three";
import { finish, plain, type Finish } from "./kit";
import { surfaces, type Surface } from "./surfaces";

const made = new Map<string, THREE.Material>();
function once<M extends THREE.Material>(key: string, make: () => M): M {
  let m = made.get(key) as M | undefined;
  if (!m) made.set(key, (m = make()));
  return m;
}
const tinted = (name: string, surface: () => Surface, base: Finish = {}) => (color = "#ffffff") => once(name + color, () => finish(surface(), { ...base, color }));

/** Marks a material whose pattern should follow each piece's length. */
const grained = <M extends THREE.Material>(m: M) => {
  m.userData.grain = true;
  return m;
};

export const stuff = {
  /** Red common brick. Tint it: "#ffffff" red, "#ffe9c8" buff, "#b9a7a0" dark. */
  brick: tinted("brick", () => surfaces.brick("#9a6350", "#a79f94")),
  block: tinted("block", () => surfaces.block()),
  /** Clapboard; the tint is the paint colour. */
  siding: tinted("siding", () => surfaces.siding("#e9e7e1")),
  shingle: tinted("shingle", () => surfaces.shingle("#7b7a7d")),
  asphalt: tinted("asphalt", () => surfaces.asphalt()),
  concrete: tinted("concrete", () => surfaces.concrete()),
  /** Polished granite. Tint: "#ffffff" grey, "#5b5d62" black, "#d9a79b" rose, "#9fb0c4" blue-grey. */
  granite: tinted("granite", () => surfaces.granite("#bdbbb8", 0.2, 0.22)),
  /** Granite left rough by the chisel. */
  rockface: tinted("rockface", () => surfaces.granite("#bdbbb8", 0.2, 0.9), { relief: 2.4 }),
  /** Marble and limestone after a century outdoors. */
  oldstone: tinted("oldstone", () => surfaces.oldstone()),
  tile: tinted("tile", () => surfaces.tile()),
  /** Varnished floorboards, 15 cm wide, along the first texture direction. */
  wood: tinted("wood", () => surfaces.wood("#8d6a4a"), { coat: 0.35 }),
  /** Polished hardwood, for caskets. */
  veneer: tinted("veneer", () => surfaces.veneer("#8a5a3a"), { coat: 0.8 }),
  /** Oiled hardwood in single pieces, for furniture, doors and benches. */
  timber: (color?: string) => grained(tinted("timber", () => surfaces.veneer("#8a5a3a"), { coat: 0.2 })(color)),
  /** Weathered boards. */
  board: tinted("board", () => surfaces.wood("#9b8c78")),
  stainless: tinted("stainless", () => surfaces.brushed()),
  galvanized: tinted("galvanized", () => surfaces.galvanized()),
  machined: tinted("machined", () => surfaces.machined()),
  /** Painted sheet metal or joinery, any colour. */
  paint: tinted("paint", () => surfaces.paint("#ffffff", 0.45)),
  /** Automotive paint under clear lacquer. */
  lacquer: tinted("lacquer", () => surfaces.paint("#ffffff", 0.3), { coat: 1 }),
  /** Rough cast iron under enamel, any colour. */
  cast: tinted("cast", () => surfaces.cast("#ffffff")),
  refractory: tinted("refractory", () => surfaces.refractory()),
  turf: tinted("turf", () => surfaces.turf()),
  soil: tinted("soil", () => surfaces.soil()),
  gravel: tinted("gravel", () => surfaces.gravel()),
  paintings: tinted("paintings", () => surfaces.paintings()),
  webbing: tinted("webbing", () => surfaces.webbing("#d8d8d2")),
  /** Black rubber. */
  rubber: () => once("rubber", () => plain(0x15161a, 0.86)),
  /** Bright plated or stainless hardware. */
  chrome: () => once("chrome", () => plain(0xd4d8dc, 0.12, 1)),
  /** Aged bronze, for plaques and markers. */
  bronze: () => once("bronze", () => plain(0x6a4a2c, 0.42, 0.9)),
  /** Clear glass with nothing modelled behind it. Windows with rooms are in scene/glass.ts. */
  clear: () => once("clear", () => plain(0x9fb4bd, 0.04, 0, { transparent: true, opacity: 0.16, depthWrite: false, side: THREE.DoubleSide })),
  /** A lamp or lit panel. `power` is its brightness; above 1 it blooms. */
  lamp: (color = "#ffd9a0", power = 4) => once(`lamp${color}${power}`, () => new THREE.MeshStandardMaterial({ color: 0x111111, emissive: color, emissiveIntensity: power, roughness: 0.4 })),
  /** Any other plain colour. */
  flat: (color: string, roughness = 0.6, metalness = 0) => once(`flat${color}${roughness}${metalness}`, () => plain(color, roughness, metalness)),
};
