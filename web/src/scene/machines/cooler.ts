/**
 * The care centre's refrigerator, with one or two columns of three bays, and the hydraulic scissor
 * lift that serves it. web/works/src/cooler.rs works them: oil pressure raises the deck, the lift waits clear of the
 * door until it is open, the tray rolls over on real rollers, and a condensing unit keeps the box
 * at three degrees. This draws every part of both.
 *
 * The cabinet's face is z = 0 with the room toward +z, and the floor is y = 0. Trays carry a closed
 * case.
 */
import * as THREE from "three";
import { Assembly, bolt, box, joined, mapped, pipe, placed, ring, rod, rounded, shaded, slab, TAU, turned, type V3 } from "../kit";
import { stuff } from "../stuff";
import type { Machine, Works } from "../works";
import { cavity, Display, lie, mono, motorBody, nameplate, pilot, sans, solid } from "./parts";

const [HALF, LOW, TOP, DEEP] = [1.06, 0.3, 2.14, 2.34];
/** The near edge of the deck, and of a tray standing on it. Door handles stop just short of it. */
const NEAR = 0.105;
/** The scissor's fixed pins, at the end away from the cabinet. */
const PIN = 1.98;
const DOOR = { w: 0.79, h: 0.53, d: 0.068 };

/** A fan's blades, turning about z: twisted, wider at the tip. */
function fan(r: number, blades: number, material: THREE.Material) {
  const g = new THREE.Group();
  const list: THREE.BufferGeometry[] = [];
  const [nr, nc] = [6, 5];
  for (let b = 0; b < blades; b++) {
    const at = (i: number, k: number): V3 => {
      const t = i / nr;
      const radius = r * (0.24 + 0.74 * t);
      const chord = r * (0.3 + 0.34 * t);
      const pitch = 0.75 - 0.4 * t;
      const c = (k / nc - 0.5) * chord;
      const a = (b / blades) * TAU + (c * Math.cos(pitch)) / radius + 0.22 * t;
      return [radius * Math.cos(a), radius * Math.sin(a), c * Math.sin(pitch) - 0.03 * r * Math.cos((k / nc - 0.5) * Math.PI)];
    };
    const p: number[] = [];
    for (let i = 0; i < nr; i++) for (let k = 0; k < nc; k++) {
      const [q0, q1, q2, q3] = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
      p.push(...q0, ...q1, ...q2, ...q0, ...q2, ...q3, ...q0, ...q2, ...q1, ...q0, ...q3, ...q2);
    }
    const s = new THREE.BufferGeometry();
    s.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
    list.push(mapped(shaded(s, 0.5)));
  }
  list.push(rod(r * 0.24, r * 0.3, 20).rotateX(Math.PI / 2));
  g.add(solid(material, joined(list)));
  return g;
}

/** A stainless tray with a closed case strapped to it. Its underside is y = 0 and its near end z = 0. */
function loadedTray(length: number) {
  const a = new Assembly();
  const steel = stuff.stainless();
  const [w, c] = [0.64, length / 2];
  a.add(steel, box(w, 0.003, length, 0.001), [0, 0.0015, c]);
  for (const s of [-1, 1]) {
    a.add(steel, box(0.003, 0.045, length, 0.001), [s * (w / 2 - 0.0015), 0.0225, c]);
    a.add(steel, rod(0.007, length, 12).rotateX(Math.PI / 2), [s * (w / 2 - 0.004), 0.047, c]);
    a.add(steel, box(w, 0.045, 0.003, 0.001), [0, 0.0225, c + s * (length / 2 - 0.0015)]);
    a.add(stuff.chrome(), pipe([[-0.1, 0.03, c + s * (length / 2 + 0.001)], [-0.09, 0.05, c + s * (length / 2 + 0.018)], [0.09, 0.05, c + s * (length / 2 + 0.018)], [0.1, 0.03, c + s * (length / 2 + 0.001)]], 0.005, 8));
  }
  // The case: a moulded shell in two halves with a rubber joint, catches and three straps.
  const shell = stuff.paint("#64757f");
  const [cw, cl] = [0.54, length - 0.14];
  a.add(shell, slab(rounded(cw, cl, 0.07), 0.15, 0.012, 10).rotateX(Math.PI / 2), [0, 0.08, c]);
  a.add(stuff.rubber(), slab(rounded(cw + 0.006, cl + 0.006, 0.072), 0.012, 0.003, 10).rotateX(Math.PI / 2), [0, 0.16, c]);
  a.add(shell, slab(rounded(cw, cl, 0.07), 0.13, 0.034, 10).rotateX(Math.PI / 2), [0, 0.231, c]);
  a.add(shell, slab(rounded(cw - 0.16, cl - 0.2, 0.05), 0.014, 0.006, 8).rotateX(Math.PI / 2), [0, 0.301, c]);
  for (const z of [0.4, c, length - 0.4]) {
    const web = stuff.webbing("#2d3338");
    a.add(web, box(0.05, 0.003, cw - 0.05, 0.001).rotateY(Math.PI / 2), [0, 0.3095, z]);
    for (const s of [-1, 1]) {
      a.add(web, box(0.003, 0.25, 0.05, 0.001), [s * (cw / 2 + 0.003), 0.15, z]);
      a.add(web, placed(box(0.003, 0.055, 0.05, 0.001), [0, 0, 0], [0, 0, s * 0.95]), [s * (cw / 2 - 0.018), 0.291, z]);
      a.add(stuff.chrome(), box(0.012, 0.045, 0.06, 0.003), [s * (cw / 2 + 0.008), 0.165, z]);
    }
  }
  return a.build("tray");
}

export function cooler(works: Works, bays: 3 | 6 = 6) {
  const two = bays === 6;
  const machine = works.machine(two ? "cooler" : "small cooler");
  const { spec } = machine;
  const root = new THREE.Group();
  root.name = "refrigerator";
  const tiers = [spec.tier0!, spec.tier1!, spec.tier2!];
  const columns = two ? [-spec.column!, spec.column!] : [spec.column!];
  /** The cabinet's left side, middle and width. A single column stands where the right one of two would. */
  const LEFT = two ? -HALF : -0.04;
  const [mid, wide] = [(LEFT + HALF) / 2, HALF - LEFT];
  const [ow, oh] = [spec.doorWidth!, spec.doorHeight!];
  const [steel, chrome, dark, galvanized] = [stuff.stainless(), stuff.chrome(), stuff.rubber(), stuff.galvanized()];
  const white = stuff.paint("#e8ebea");
  /** The middle of a doorway above its tier. */
  const middle = oh / 2 - 0.035;

  /* ---------- Cabinet ---------- */
  const a = new Assembly();
  const face = new THREE.Shape([new THREE.Vector2(LEFT, LOW), new THREE.Vector2(HALF, LOW), new THREE.Vector2(HALF, TOP), new THREE.Vector2(LEFT, TOP)]);
  for (const x of columns) for (const y of tiers) face.holes.push(new THREE.Path(rounded(ow, oh, 0.012).getPoints(4).map((p) => new THREE.Vector2(p.x + x, p.y + y + middle)).reverse()));
  a.add(steel, slab(face, 0.1, 0.0015), [0, 0, -0.05]);
  const wall = 0.1;
  a.add(white, box(wall, TOP - LOW, DEEP - 0.1, 0.004), [LEFT + wall / 2, (LOW + TOP) / 2, -DEEP / 2 - 0.05]);
  a.add(white, box(wall, TOP - LOW, DEEP - 0.1, 0.004), [HALF - wall / 2, (LOW + TOP) / 2, -DEEP / 2 - 0.05]);
  a.add(white, box(wide, 0.09, DEEP - 0.1, 0.004), [mid, TOP - 0.045, -DEEP / 2 - 0.05]);
  // Panel joints and cam covers down the sides.
  for (const s of [-1, 1]) for (const z of [-0.85, -1.6]) {
    a.add(stuff.flat("#9aa1a3", 0.6), box(0.002, TOP - LOW - 0.01, 0.006, 0), [mid + s * (wide / 2 + 0.0005), (LOW + TOP) / 2, z]);
    for (const y of [0.6, 1.2, 1.8]) a.add(stuff.flat("#c9cfd0", 0.5), rod(0.011, 0.004, 14).rotateZ(Math.PI / 2), [mid + s * (wide / 2 + 0.001), y, z + 0.05]);
  }
  // Plinth, with a toe space and a louvred grille.
  a.add(stuff.flat("#2a2f32", 0.8), box(wide - 0.1, LOW, DEEP - 0.1, 0.004), [mid, LOW / 2, -DEEP / 2 - 0.06]);
  for (let i = 0; i < 9; i++) a.add(steel, placed(box(wide * 0.62, 0.003, 0.022, 0.001), [0, 0, 0], [0.7, 0, 0]), [mid, 0.06 + i * 0.022, -0.106]);
  // Inside: one lined room, open to every doorway.
  const [iw, ih, id] = [wide - 2 * wall, TOP - LOW - 0.13, DEEP - 0.2];
  a.add(steel, cavity(iw, ih, id), [mid, LOW + 0.04 + ih / 2, -0.1]);
  const roller = rod(0.0155, 0.58, 14).rotateZ(Math.PI / 2);
  const slots = Array.from({ length: 13 }, (_, i) => -0.14 - i * 0.162);
  for (const x of columns)
    for (const y of tiers) {
      for (const s of [-1, 1]) {
        a.add(steel, box(0.004, 0.05, 2.06, 0.001), [x + s * 0.335, y - 0.006, -1.13]);
        a.add(steel, box(0.03, 0.004, 2.06, 0.001), [x + s * 0.32, y - 0.033, -1.13]);
      }
      a.each(galvanized, roller, slots.map((z): V3 => [x, y - 0.0165, z]));
      for (const z of [-0.12, -2.1]) a.add(steel, box(0.72, 0.03, 0.03, 0.002), [x, y - 0.055, z]);
    }
  for (const x of [-0.86, -0.14, 0.14, 0.86].slice(two ? 0 : 2)) for (const z of [-0.13, -1.1, -2.1]) a.add(steel, box(0.03, ih, 0.03, 0.002), [x, LOW + 0.04 + ih / 2, z]);
  // Kick rail and corner trims.
  for (const s of [-1, 1]) a.add(steel, box(0.03, TOP - LOW, 0.004, 0.001), [mid + s * (wide / 2 - 0.015), (LOW + TOP) / 2, 0.002]);
  // The evaporator hangs under the lid at the back; its fans blow toward the doors.
  const cold: V3 = [mid, 1.96, -1.98];
  const coil = two ? 1.1 : 0.8;
  a.add(stuff.paint("#dfe3e4"), box(coil, 0.03, 0.34, 0.004), [cold[0], cold[1] + 0.05, cold[2]]);
  for (let i = 0; i * 0.0176 < coil - 0.05; i++) a.add(stuff.flat("#a9b0b3", 0.4, 0.8), box(0.0012, 0.12, 0.26, 0), [cold[0] - coil / 2 + 0.03 + i * 0.0176, cold[1] - 0.02, cold[2] - 0.02]);
  const evaporators = [-0.245, 0.245].map((o) => {
    const x = cold[0] + o * coil;
    const f = fan(0.075, 5, stuff.flat("#2b3033", 0.5));
    f.position.set(x, cold[1] - 0.02, cold[2] + 0.15);
    root.add(f);
    a.add(steel, slab(ring(0.095, 0.08), 0.02, 0.002, 28), [x, cold[1] - 0.02, cold[2] + 0.15]);
    return f;
  });

  /* ---------- Doors ---------- */
  /** The middle of a bay's doorway, or of its tray. */
  const bay = (i: number): [x: number, y: number] => (two ? [columns[i % 2]!, tiers[Math.floor(i / 2)]!] : [columns[0]!, tiers[i]!]);
  const doors = Array.from({ length: bays }, (_, i) => {
    const [x, tier] = bay(i);
    const y = tier + middle;
    const s = Math.sign(x);
    const hinge = new THREE.Group();
    // The pin of the hinge stands clear of the face, at the door's outer edge.
    hinge.position.set(x + s * (DOOR.w / 2 + 0.004), y, 0.042);
    const d = new Assembly();
    const c: V3 = [-s * (DOOR.w / 2 + 0.004), 0, DOOR.d / 2 - 0.042];
    d.add(steel, slab(rounded(DOOR.w, DOOR.h, 0.012), DOOR.d - 0.012, 0.004), [c[0], 0, c[2] + 0.006]);
    d.add(white, slab(rounded(DOOR.w - 0.06, DOOR.h - 0.06, 0.02), 0.008, 0.002), [c[0], 0, -0.038]);
    // The gasket: a bellows of grey rubber all round the back.
    const seal = rounded(DOOR.w - 0.012, DOOR.h - 0.012, 0.016);
    seal.holes.push(new THREE.Path(rounded(DOOR.w - 0.05, DOOR.h - 0.05, 0.012).getPoints(5).reverse()));
    d.add(stuff.flat("#4c5153", 0.85), slab(seal, 0.012, 0.004), [c[0], 0, -0.036]);
    // A latch with a low pull that never reaches the lift.
    const grip = c[0] - s * (DOOR.w / 2 - 0.045);
    d.add(chrome, slab(rounded(0.034, 0.17, 0.008), 0.006, 0.0015), [grip, 0, 0.029]);
    d.add(chrome, pipe([[grip, -0.06, 0.03], [grip, -0.055, 0.045], [grip, 0.055, 0.045], [grip, 0.06, 0.03]], 0.0055, 10));
    for (const dy of [-0.19, 0.19]) {
      d.add(chrome, rod(0.0085, 0.075, 16), [0, dy, 0]);
      d.add(chrome, box(0.075, 0.06, 0.006, 0.002), [-s * 0.045, dy, 0.029]);
      a.add(chrome, box(0.03, 0.07, 0.03, 0.003), [hinge.position.x + s * 0.018, y + dy, 0.016]);
    }
    // A card holder, and the bay's number.
    d.add(stuff.flat("#d9dcda", 0.5), slab(rounded(0.13, 0.07, 0.006), 0.002, 0.0005), [c[0], 0.13, 0.0275]);
    const number = new Display(256, 138, 0);
    number.material.color.set(0xffffff);
    number.material.emissive.set(0x000000);
    number.material.map = number.material.emissiveMap;
    number.say(String(i), (g, w, h) => {
      g.fillStyle = "#eef0ec";
      g.fillRect(0, 0, w, h);
      g.fillStyle = "#1d2529";
      g.font = sans(92);
      g.textAlign = "center";
      g.fillText(String(i + 1), w / 2, h / 2 + 34);
    });
    const plate = new THREE.Mesh(new THREE.PlaneGeometry(0.12, 0.062), number.material);
    plate.position.set(c[0], 0.13, 0.0288);
    hinge.add(d.build(`door ${i}`), plate);
    root.add(hinge);
    const lamp = pilot("#58b7ff", 0.0085);
    lamp.mesh.rotation.x = Math.PI / 2;
    // On the post between the columns.
    lamp.mesh.position.set(s * 0.052, y + 0.13, 0.0005);
    root.add(lamp.mesh);
    return { hinge, side: s, lamp, number };
  });

  /* ---------- Thermometer and light ---------- */
  const display = new Display(720, 176, 1.3);
  const glass = new THREE.Mesh(new THREE.PlaneGeometry(0.42, 0.1027), display.material);
  glass.position.set(mid, 2.063, 0.0085);
  root.add(glass);
  a.add(dark, slab(rounded(0.45, 0.13, 0.012), 0.014, 0.003), [mid, 2.063, 0]);
  nameplate(a, [two ? 0.82 : 0.9, 2.063, 0.001], 0.16, 0.05);
  const tube = new THREE.MeshStandardMaterial({ color: 0xf4f7f8, emissive: 0xe9f4ff, emissiveIntensity: 0.2, roughness: 0.4 });
  for (const x of columns) {
    const strip = new THREE.Mesh(box(0.03, 0.012, 1.7, 0.003), tube);
    strip.position.set(x, 2.032, -1.05);
    root.add(strip);
  }
  const inside = new THREE.PointLight(0xe9f4ff, 0, 2.6, 1.6);
  inside.position.set(mid, 1.75, -0.6);
  root.add(inside);

  /* ---------- The condensing unit on the lid ---------- */
  const on = TOP;
  const u = two ? 0 : 0.27;
  a.add(galvanized, box(1.05, 0.012, 0.52, 0.002), [0.25 + u, on + 0.03, -0.62]);
  for (const x of [-0.22 + u, 0.72 + u]) a.add(dark, box(0.08, 0.024, 0.5, 0.004), [x, on + 0.012, -0.62]);
  const warm: V3 = [0.5 + u, on + 0.25, -0.52];
  // Condenser: a finned block with its return bends, a shroud, a guard and the fan.
  for (let i = 0; i < 90; i++) a.add(stuff.flat("#8f989c", 0.42, 0.85), box(0.0014, 0.4, 0.075, 0), [warm[0] - 0.222 + i * 0.005, warm[1], warm[2] - 0.13]);
  for (let i = 0; i < 9; i++) for (const s of [-1, 1]) a.add(stuff.flat("#a8623c", 0.35, 0.9), new THREE.TorusGeometry(0.02, 0.0048, 8, 12, Math.PI).rotateZ((-s * Math.PI) / 2).toNonIndexed(), [warm[0] + s * 0.226, warm[1] - 0.17 + i * 0.0425, warm[2] - 0.13]);
  const shroud = rounded(0.46, 0.42, 0.01);
  shroud.holes.push(new THREE.Path().absarc(0, 0, 0.183, 0, TAU, true) as THREE.Path);
  a.add(stuff.paint("#3a4247"), slab(shroud, 0.05, 0.003, 40), [warm[0], warm[1], warm[2] - 0.06]);
  const blow = fan(0.17, 4, stuff.flat("#c3c9cb", 0.35, 0.9));
  blow.position.set(warm[0], warm[1], warm[2] - 0.055);
  root.add(blow);
  a.add(dark, rod(0.045, 0.09, 24).rotateX(Math.PI / 2), [warm[0], warm[1], warm[2] + 0.045]);
  for (const r of [0.06, 0.09, 0.12, 0.15, 0.18]) a.add(chrome, new THREE.TorusGeometry(r, 0.0018, 6, 48).toNonIndexed(), [warm[0], warm[1], warm[2] - 0.02]);
  for (let i = 0; i < 6; i++) a.add(chrome, rod(0.0022, 0.38, 6), [warm[0], warm[1], warm[2] - 0.017], [0, 0, (i * Math.PI) / 6]);
  // Hermetic compressor on its rubber feet, receiver, drier and the copper between them.
  const pump: V3 = [-0.02 + u, on + 0.036, -0.62];
  a.add(stuff.lacquer("#15181a"), turned([[0, 0.015], [0.085, 0.02], [0.098, 0.05], [0.1, 0.12], [0.104, 0.125], [0.104, 0.133], [0.1, 0.138], [0.098, 0.2], [0.078, 0.238], [0.04, 0.252], [0, 0.254]], 40), pump);
  for (let i = 0; i < 3; i++) {
    const t = (i / 3) * TAU + 0.5;
    a.add(dark, rod(0.014, 0.022, 12), [pump[0] + 0.115 * Math.cos(t), pump[1] + 0.011, pump[2] + 0.115 * Math.sin(t)]);
    a.add(galvanized, bolt(0.006), [pump[0] + 0.115 * Math.cos(t), pump[1] + 0.022, pump[2] + 0.115 * Math.sin(t)]);
  }
  a.add(stuff.lacquer("#1b1f22"), box(0.07, 0.09, 0.045, 0.006), [pump[0] - 0.02, pump[1] + 0.12, pump[2] + 0.112]);
  a.add(stuff.lacquer("#23282b"), turned([[0, 0], [0.03, 0.006], [0.042, 0.03], [0.042, 0.25], [0.03, 0.274], [0, 0.28]], 28), [0.2 + u, on + 0.036, -0.74]);
  const copper = stuff.flat("#a8623c", 0.3, 0.92);
  a.add(copper, pipe([[pump[0] + 0.08, pump[1] + 0.2, pump[2] - 0.03], [pump[0] + 0.13, pump[1] + 0.3, pump[2] - 0.03], [warm[0] - 0.24, warm[1] + 0.19, warm[2] - 0.13]], 0.0065, 10));
  a.add(copper, pipe([[warm[0] - 0.235, warm[1] - 0.18, warm[2] - 0.13], [0.24 + u, on + 0.07, -0.66], [0.2 + u, on + 0.31, -0.7], [0.2 + u, on + 0.3, -0.74]], 0.0048, 10));
  a.add(copper, pipe([[0.2 + u, on + 0.05, -0.77], [0.1 + u, on + 0.08, -0.95], [-0.1 + u, on + 0.08, -1.2], [-0.12 + u, on - 0.02, -1.24]], 0.0048, 10));
  a.add(copper, rod(0.016, 0.09, 16).rotateX(Math.PI / 2).rotateY(0.66), [u, on + 0.08, -1.075]);
  a.add(dark, pipe([[pump[0] - 0.09, pump[1] + 0.09, pump[2]], [-0.2 + u, on + 0.12, -0.75], [-0.2 + u, on + 0.09, -1.1], [-0.19 + u, on - 0.02, -1.24]], 0.013, 10));
  root.add(a.build("cabinet"));

  /* ---------- The lift ---------- */
  const l = new Assembly();
  const lift = new THREE.Group();
  root.add(lift);
  const paint = stuff.paint("#c79a2a");
  const frame = stuff.paint("#33434d");
  // Rails let into the floor, which the lift's grooved wheels run on.
  const floor = new Assembly();
  for (const z of [0.42, 1.72]) {
    floor.add(steel, box(2.1, 0.008, 0.07, 0.001), [0, 0.002, z]);
    floor.add(steel, rod(0.007, 2.1, 10).rotateZ(Math.PI / 2), [0, 0.008, z]);
    for (const x of [-1.03, 1.03]) floor.add(dark, box(0.03, 0.06, 0.06, 0.006), [x, 0.03, z]);
  }
  root.add(floor.build("rails"));
  const base = spec.base!;
  const track = (y: number, z0: number, z1: number, x: number, into: Assembly, m: THREE.Material) => {
    // A channel section, open toward the middle of the lift.
    const s = Math.sign(x);
    const len = z1 - z0;
    into.add(m, box(0.005, 0.082, len, 0.001), [x + s * 0.024, y, (z0 + z1) / 2]);
    for (const q of [-1, 1]) into.add(m, box(0.045, 0.005, len, 0.001), [x + s * 0.002, y + q * 0.0385, (z0 + z1) / 2]);
  };
  for (const s of [-1, 1]) {
    track(base, 0.2, PIN + 0.08, s * 0.29, l, frame);
    for (const z of [0.42, 1.72]) {
      l.add(frame, box(0.05, 0.05, 0.09, 0.004), [s * 0.34, 0.085, z]);
      l.add(steel, turned([[0, -0.016], [0.046, -0.016], [0.046, -0.009], [0.037, -0.001], [0.037, 0.001], [0.046, 0.009], [0.046, 0.016], [0, 0.016]], 32).rotateX(Math.PI / 2), [s * 0.34, 0.05, z]);
      l.add(galvanized, bolt(0.009), [s * 0.34, 0.05, z + 0.045], lie.z);
    }
    l.add(steel, rod(0.013, 0.09, 18).rotateZ(Math.PI / 2), [s * 0.285, base, PIN]);
  }
  for (const z of [0.24, 1.2, PIN + 0.05]) l.add(frame, box(0.6, 0.05, 0.05, 0.004), [0, 0.075, z]);
  const foot = PIN - spec.pinBase!;
  l.add(frame, box(0.6, 0.05, 0.05, 0.004), [0, base - 0.055, foot]);
  for (const s of [-1, 1]) l.add(frame, box(0.012, 0.09, 0.07, 0.003), [s * 0.036, base - 0.005, foot]);
  l.add(steel, rod(0.013, 0.1, 18).rotateZ(Math.PI / 2), [0, base, foot]);
  // Power pack at the far end: motor, pump, tank and hose, under a push bar.
  l.add(frame, box(0.62, 0.02, 0.3, 0.004), [0, 0.105, PIN + 0.24]);
  motorBody(l, [-0.02, 0.2, PIN + 0.24], 0.065, 0.22, [0, Math.PI / 2, 0], "#39566a");
  l.add(steel, box(0.07, 0.08, 0.08, 0.004), [0.02, 0.2, PIN + 0.24]);
  l.add(frame, box(0.2, 0.17, 0.2, 0.012), [0.165, 0.2, PIN + 0.24]);
  l.add(dark, rod(0.017, 0.02, 16), [0.2, 0.295, PIN + 0.28]);
  l.add(dark, pipe([[0.02, 0.245, PIN + 0.24], [0.02, 0.3, PIN + 0.2], [0.05, 0.2, PIN + 0.06], [0.05, 0.11, PIN - 0.15], [0.03, 0.16, foot - 0.04]], 0.0085, 10));
  l.add(chrome, pipe([[-0.29, 0.11, PIN + 0.36], [-0.29, 0.9, PIN + 0.42], [-0.26, 0.97, PIN + 0.44], [0.26, 0.97, PIN + 0.44], [0.29, 0.9, PIN + 0.42], [0.29, 0.11, PIN + 0.36]], 0.015, 14));
  l.add(dark, rod(0.019, 0.4, 18).rotateZ(Math.PI / 2), [0, 0.97, PIN + 0.44]);
  l.add(dark, box(0.09, 0.15, 0.035, 0.008), [0.2, 0.82, PIN + 0.43]);
  for (const [y, c] of [[0.86, "#2f8f57"], [0.82, "#2f8f57"], [0.775, "#b3261e"]] as const) l.add(stuff.flat(c, 0.4), rod(0.011, 0.012, 16).rotateX(Math.PI / 2), [0.2, y, PIN + 0.45]);
  lift.add(l.build("lift frame"));

  /** One arm along -z from its pin, with a wheel at the free end. */
  const arm = (x: number, wheel: number) => {
    const p = new Assembly();
    const bar = new THREE.Shape().absarc(0, 0, 0.032, -Math.PI / 2, Math.PI / 2, false).absarc(-spec.arm!, 0, 0.032, Math.PI / 2, (3 * Math.PI) / 2, false) as THREE.Shape;
    for (const s of [-1, 1]) {
      p.add(paint, slab(bar, 0.012, 0.002, 12).rotateY(-Math.PI / 2), [s * x, 0, 0]);
      p.add(steel, rod(0.026, 0.016, 24).rotateZ(Math.PI / 2), [s * x, 0, 0]);
      p.add(steel, rod(0.02, 0.03, 20).rotateZ(Math.PI / 2), [s * x, 0, -spec.arm! / 2]);
      p.add(steel, rod(0.034, 0.024, 28).rotateZ(Math.PI / 2), [s * wheel, 0, -spec.arm!]);
      p.add(steel, rod(0.011, Math.abs(wheel - x) + 0.04, 14).rotateZ(Math.PI / 2), [(s * (wheel + x)) / 2, 0, -spec.arm!]);
    }
    return p;
  };
  const rising = arm(0.255, 0.285);
  rising.add(paint, rod(0.024, 0.52, 20).rotateZ(Math.PI / 2), [0, 0, -spec.pinArm!]);
  for (const s of [-1, 1]) rising.add(paint, box(0.012, 0.08, 0.06, 0.003), [s * 0.03, -0.012, -spec.pinArm!]);
  const falling = arm(0.232, 0.285);
  falling.add(paint, rod(0.016, 0.46, 16).rotateZ(Math.PI / 2), [0, 0, -spec.arm! * 0.86]);
  const [up, down] = [rising.build("rising arms"), falling.build("falling arms")];
  up.position.set(0, base, PIN);
  lift.add(up, down);
  const ram = new THREE.Group();
  ram.position.set(0, base, foot);
  const barrel = 0.43;
  ram.add(solid(stuff.lacquer("#22282c"), joined([rod(0.044, barrel, 32).rotateX(Math.PI / 2).translate(0, 0, -barrel / 2 - 0.01), rod(0.05, 0.035, 32).rotateX(Math.PI / 2).translate(0, 0, -barrel), rod(0.024, 0.044, 20).rotateZ(Math.PI / 2)])));
  const piston = solid(chrome, joined([rod(0.02, 0.4, 28).rotateX(Math.PI / 2).translate(0, 0, 0.2), rod(0.024, 0.044, 20).rotateZ(Math.PI / 2)]));
  ram.add(piston);
  lift.add(ram);

  const deck = new THREE.Group();
  lift.add(deck);
  const top = new Assembly();
  for (const s of [-1, 1]) {
    track(-spec.deck!, NEAR, PIN + 0.12, s * 0.29, top, frame);
    top.add(steel, box(0.004, 0.055, 2.0, 0.001), [s * 0.337, -0.012, NEAR + 1.01]);
    top.add(steel, rod(0.013, 0.09, 18).rotateZ(Math.PI / 2), [s * 0.285, -spec.deck!, PIN]);
    // Side guides that keep a tray straight.
    for (const z of [0.3, 1.1, 1.9]) top.add(dark, rod(0.014, 0.035, 14), [s * 0.345, 0.022, z]);
  }
  top.add(frame, box(0.6, 0.04, 0.04, 0.003), [0, -0.09, NEAR + 0.03]);
  top.add(frame, box(0.6, 0.04, 0.04, 0.003), [0, -0.09, PIN + 0.1]);
  top.add(dark, box(0.4, 0.06, 0.025, 0.006), [0, 0.02, NEAR + spec.trayLength! + 0.04]);
  top.add(steel, box(0.42, 0.1, 0.006, 0.001), [0, -0.01, NEAR + spec.trayLength! + 0.057]);
  deck.add(top.build("deck"));
  const wheels = Array.from({ length: 14 }, (_, i) => {
    const m = solid(galvanized, joined([rod(0.0155, 0.62, 16).rotateZ(Math.PI / 2), rod(0.005, 0.675, 10).rotateZ(Math.PI / 2)]));
    m.position.set(0, -0.0165, NEAR + 0.03 + i * 0.149);
    deck.add(m);
    return m;
  });

  /* ---------- Trays ---------- */
  const moving = loadedTray(spec.trayLength!);
  root.add(moving);
  const stored = Array.from({ length: bays }, (_, i) => {
    const t = moving.clone();
    t.position.set(...bay(i), NEAR - spec.roll!);
    root.add(t);
    return t;
  });

  let last = 0;
  function update(s: Machine["state"]) {
    let light = 0;
    doors.forEach((d, i) => {
      const open = s[`door${i}`]!;
      d.hinge.rotation.y = d.side * open;
      light = Math.max(light, Math.min(1, open * 4));
      d.lamp.on(s[`full${i}`] ? 2.4 : 0);
      stored[i]!.visible = s[`full${i}`]! > 0;
    });
    tube.emissiveIntensity = 0.15 + 2.4 * light;
    inside.intensity = 3 * light;
    for (const f of evaporators) f.rotation.z = s.evaporatorFan!;
    blow.rotation.z = -s.condenserFan!;

    lift.position.x = s.across!;
    deck.position.y = s.height!;
    up.rotation.x = s.angle!;
    down.position.set(0, s.height! - spec.deck!, PIN);
    down.rotation.x = -s.angle!;
    const [run, rise] = [spec.pinArm! * Math.cos(s.angle!) - spec.pinBase!, spec.pinArm! * Math.sin(s.angle!)];
    ram.rotation.x = Math.atan2(rise, run);
    piston.position.z = -s.rod!;

    moving.visible = s.carrying! > 0;
    const travel = s.tray! * spec.roll!;
    moving.position.set(s.across!, s.height!, NEAR - travel);
    // Only the rollers the tray stands on are turned by it.
    for (const w of wheels) if (moving.visible && w.position.z < NEAR + spec.trayLength! - travel) w.rotation.x -= (travel - last) / 0.0155;
    last = travel;

    const held = stored.filter((t) => t.visible).length;
    const cold = s.air!.toFixed(1);
    const running = s.compressorRpm! > 200;
    display.say(`${cold}${held}${running}${light > 0}`, (g, w, h) => {
      g.fillStyle = light > 0 ? "#ffd27a" : "#9fe3ff";
      g.font = mono(112);
      g.fillText(`${cold}°C`, 26, h / 2 + 40);
      g.font = sans(34, 500);
      g.fillStyle = "#c9d6dc";
      g.textAlign = "right";
      g.fillText(`${held} of ${bays} bays in use`, w - 26, 72);
      g.fillStyle = light > 0 ? "#ffd27a" : running ? "#5cf09b" : "#8fa3ad";
      g.fillText(light > 0 ? "Door open" : running ? "Cooling" : "Holding", w - 26, 124);
      g.textAlign = "left";
    });
  }
  update(machine.state);
  return {
    group: root,
    machine,
    /** The lift alone, for scenes that leave it out. */
    lift,
    step(seconds: number) {
      update(machine.step(seconds));
    },
    dispose() {
      display.dispose();
      tube.dispose();
      for (const d of doors) d.number.dispose();
    },
  };
}
export type Cooler = ReturnType<typeof cooler>;
