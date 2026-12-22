/**
 * The cremation chamber and the hoist that lifts its door. The hoist runs in web/works/src/hoist.rs;
 * this draws it: three pairs of gears, the motor and its brake, two roller chains over their
 * sprockets, the counterweight, the bolt, and the heat of the hot face.
 *
 * The chamber's front is at z = 0, it stands on y = 0 and goes back to z = -4.
 */
import * as THREE from "three";
import { Assembly, bolt, box, conduit, finish, gear, pipe, ring, rod, rounded, section, slab, TAU, turned, type V3 } from "../kit";
import { stuff } from "../stuff";
import { surfaces } from "../surfaces";
import type { Machine, Works } from "../works";
import { blackbody, cavity, Display, flangeBearing, lie, mono, motorBody, nameplate, pilot, pillowBlock, rollerChain, sans, solid, spring } from "./parts";

/** Height of the hearth, of the head shaft, and where along z the shaft and the door's middle are. */
const SILL = 0.66;
const HEAD = 3.14;
const SHAFT = 0.06;
const DOOR = 0.125;
const FACE = 0.034;
/** The two chains, and the planes of the three gear pairs, along x. */
const CHAINS = [-0.42, 0.42];
const PLANES = [0.862, 0.822, 0.77] as const;
const PLATES = [0.728, 0.9] as const;
/** The chain's end on the counterweight, in pins from the door. */
const PINS = 86;

export function chamber(works: Works, fine = true) {
  const machine = works.machine("hoist");
  const { spec } = machine;
  const [ow, oh, dw, dh, dd] = [spec.openingWidth!, spec.openingHeight!, spec.doorWidth!, spec.doorHeight!, spec.doorDepth!];
  const pitch = spec.pitch!;
  const teeth = spec.sprocketTeeth!;
  const r = spec.sprocketRadius!;
  const root = new THREE.Group();
  root.name = "chamber";
  const a = new Assembly();
  const [shell, trim, steel, zinc, bright] = [stuff.paint("#56656f"), stuff.paint("#39444c"), stuff.machined(), stuff.galvanized(), stuff.stainless()];

  /* ---------- The casing: welded plate with channel stiffeners, on skids ---------- */
  const [cw, bottom, top, front, back] = [2.02, 0.24, 2.28, -0.28, -4.0];
  const mid = (front + back) / 2;
  const long = front - back;
  const face = new THREE.Shape();
  face.moveTo(-cw / 2, bottom).lineTo(cw / 2, bottom).lineTo(cw / 2, top).lineTo(-cw / 2, top).closePath();
  const mouth = new THREE.Path();
  mouth.moveTo(-ow / 2 - 0.1, SILL - 0.1).lineTo(-ow / 2 - 0.1, SILL + oh + 0.1).lineTo(ow / 2 + 0.1, SILL + oh + 0.1).lineTo(ow / 2 + 0.1, SILL - 0.1).closePath();
  face.holes.push(mouth);
  a.add(shell, slab(face, 0.008, 0.001), [0, 0, front]);
  for (const s of [-1, 1]) a.add(shell, box(0.008, top - bottom, long, 0.001), [(s * cw) / 2, (top + bottom) / 2, mid]);
  a.add(shell, box(cw, 0.008, long, 0.001), [0, top, mid]);
  a.add(shell, box(cw, top - bottom, 0.008, 0.001), [0, (top + bottom) / 2, back]);
  // Ribs around the casing, and removable panels between them with their bolts.
  const ribs = [-0.32, -1.22, -2.12, -3.02, -3.96];
  for (const z of ribs) {
    for (const s of [-1, 1]) a.add(trim, section.channel(0.04, 0.08, 0.006, top - bottom), [s * (cw / 2 + 0.024), (top + bottom) / 2, z], [Math.PI / 2, 0, s > 0 ? 0 : Math.PI]);
    a.add(trim, section.channel(0.04, 0.08, 0.006, cw + 0.09), [0, top + 0.024, z], [0, Math.PI / 2, Math.PI / 2]);
  }
  for (let i = 0; i < ribs.length - 1; i++) {
    const [z0, z1] = [ribs[i]! - 0.09, ribs[i + 1]! + 0.09];
    const z = (z0 + z1) / 2;
    for (const s of [-1, 1]) {
      a.add(shell, box(0.006, 1.6, z0 - z1, 0.0015), [s * (cw / 2 + 0.007), 1.27, z]);
      if (fine) for (const y of [0.52, 0.9, 1.27, 1.65, 2.02]) for (const at of [z0 - 0.03, z1 + 0.03]) a.add(zinc, bolt(0.009), [s * (cw / 2 + 0.01), y, at], [0, 0, (-s * Math.PI) / 2]);
    }
  }
  for (const s of [-1, 1]) {
    a.add(trim, section.beam(0.1, 0.2, 0.01, long + 0.2), [s * 0.8, 0.12, mid]);
    for (const z of [front - 0.1, mid, back + 0.1]) a.add(zinc, bolt(0.016), [s * 0.8 + 0.04, 0.03, z]);
  }
  /* The throat that the door shuts against, and the hearth behind it. */
  const collar = (w: number, h: number, cut: [number, number]) => {
    const s = rounded(w, h, 0.012);
    s.holes.push(new THREE.Path([[-1, -1], [-1, 1], [1, 1], [1, -1]].map(([x, y]) => new THREE.Vector2((x! * cut[0]) / 2, (y! * cut[1]) / 2))));
    return s;
  };
  const eye = SILL + oh / 2;
  a.add(trim, slab(collar(ow + 0.26, oh + 0.26, [ow + 0.2, oh + 0.2]), FACE - front, 0.002), [0, eye, (FACE + front) / 2]);
  a.add(stuff.refractory("#d8c7a8"), slab(collar(ow + 0.2, oh + 0.2, [ow, oh]), 0.3, 0.004), [0, eye, FACE - 0.156]);
  // Rope gasket.
  a.add(stuff.webbing("#cfcabd"), pipe([[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]): V3 => [x! * (ow / 2 + 0.05), eye + y! * (oh / 2 + 0.05), FACE]), 0.007, 8, true, 0.02));
  const brick = finish(surfaces.brick("#c8ae88", "#b5a287"), { emissive: 0xffffff, glow: 0 });
  brick.emissiveMap = brick.map;
  const hearth = new THREE.Mesh(cavity(ow, oh, 2.3), brick);
  hearth.position.set(0, eye, FACE - 0.306);
  root.add(hearth);
  const heat = new THREE.PointLight(0xff6a1f, 0, 7, 1.7);
  // Inside the throat, so that it lights the floor and never the door's cold side.
  heat.position.set(0, eye - 0.05, -0.45);
  root.add(heat);

  /* ---------- Burners, blower, gas train, flue ---------- */
  const side = cw / 2 + 0.01;
  for (const [z, y] of [[-1.0, 1.55], [-2.6, 1.7]] as const) {
    a.add(trim, turned([[0.17, 0], [0.17, 0.02], [0.12, 0.03], [0.12, 0.18], [0.1, 0.2], [0, 0.2]], 28), [-side, y, z], [0, 0, Math.PI / 2]);
    for (let i = 0; i < 8; i++) a.add(zinc, bolt(0.01), [-side - 0.02, y + 0.148 * Math.cos((i * TAU) / 8), z + 0.148 * Math.sin((i * TAU) / 8)], [0, 0, Math.PI / 2]);
    // Blower scroll and its motor.
    a.add(stuff.cast("#a33a2c"), slab(new THREE.Shape(Array.from({ length: 30 }, (_, i) => new THREE.Vector2((0.1 + (0.05 * i) / 29) * Math.cos((i / 29) * TAU), (0.1 + (0.05 * i) / 29) * Math.sin((i / 29) * TAU)))), 0.1, 0.008), [-side - 0.27, y + 0.02, z], [0, Math.PI / 2, 0]);
    motorBody(a, [-side - 0.33, y + 0.02, z], 0.05, 0.13, [0, Math.PI / 2, 0], "#2f3437");
    a.add(stuff.cast("#c9a227"), conduit([[-side - 0.13, y - 0.11, z], [-side - 0.13, 0.55, z], [-side - 0.13, 0.55, -3.7], [-side - 0.13, 0.05, -3.7]], 0.017, 0.05));
    a.add(steel, rod(0.032, 0.09, 6), [-side - 0.13, y - 0.35, z]);
    a.add(stuff.cast("#444a4e"), box(0.09, 0.11, 0.08, 0.006), [-side - 0.13, y - 0.5, z]);
    a.add(stuff.cast("#444a4e"), rod(0.055, 0.035, 24), [-side - 0.13, y - 0.43, z]);
    a.add(stuff.paint("#c8a020"), box(0.012, 0.015, 0.12, 0.003), [-side - 0.13, y - 0.31, z + 0.03]);
  }
  a.add(bright, turned([[0.31, 0], [0.31, 0.04], [0.29, 0.05], [0.29, 0.72]], 40), [0, top, -3.35]);
  a.add(bright, conduit([[0, top + 0.7, -3.35], [0, top + 1.05, -3.35], [0, top + 1.05, -4.42]], 0.29, 0.34, 32));
  for (const y of [0.25, 0.5]) a.add(steel, slab(ring(0.302, 0.288), 0.03, 0.002, 40), [0, top + y, -3.35], [Math.PI / 2, 0, 0]);
  // Thermocouple wells and their leads into the tray along the top.
  for (const z of [-1.5, -2.5]) {
    a.add(bright, rod(0.012, 0.14, 12), [0.3, top + 0.09, z]);
    a.add(stuff.cast("#5a6064"), rod(0.03, 0.05, 20), [0.3, top + 0.18, z]);
    a.add(stuff.rubber(), pipe([[0.33, top + 0.18, z], [0.5, top + 0.2, z + 0.05], [0.72, top + 0.06, z + 0.1]], 0.005, 6));
  }
  a.add(zinc, section.channel(0.05, 0.12, 0.003, 3.1), [0.78, top + 0.05, -2.0], [0, 0, Math.PI / 2]);

  /* ---------- The front frame: door guides, crosshead, drive deck ---------- */
  const post = stuff.paint("#39444c");
  for (const s of [-1, 1]) {
    a.add(post, section.channel(0.06, 0.15, 0.008, HEAD - 0.4), [s * 0.672, (HEAD + 0.2) / 2 + 0.03, DOOR], [-Math.PI / 2, 0, s < 0 ? 0 : Math.PI]);
    a.add(post, box(0.16, 0.014, 0.24, 0.002), [s * 0.69, 0.007, DOOR]);
    a.add(post, box(0.05, 0.36, 0.1, 0.003), [s * 0.69, 0.18, DOOR]);
    for (const x of [-0.055, 0.055]) for (const z of [-0.09, 0.09]) a.add(zinc, bolt(0.014), [s * 0.69 + x, 0.014, DOOR + z]);
    // Ties back to the casing.
    for (const y of [0.5, 1.75, 2.2]) a.add(post, section.angle(0.05, 0.05, 0.005, 0.4), [s * 0.72, y, front + 0.2], [0, 0, s < 0 ? Math.PI / 2 : 0]);
  }
  const deck = HEAD - 0.118;
  for (const z of [SHAFT - 0.13, SHAFT + 0.13]) a.add(post, section.channel(0.045, 0.1, 0.006, 1.9), [0.17, deck, z], [0, Math.PI / 2, 0]);
  for (const x of PLATES) {
    a.add(post, section.channel(0.045, 0.1, 0.006, 0.86), [x, deck, -0.23]);
    a.add(post, section.tube(0.05, 0.05, 0.004, deck - top - 0.05), [x, (deck + top) / 2 - 0.025, -0.6], [Math.PI / 2, 0, 0]);
  }
  for (const x of [-0.6, 0.6]) {
    a.add(post, box(0.1, 0.012, 0.34, 0.002), [x, deck + 0.056, SHAFT]);
    pillowBlock(a, [x, HEAD, SHAFT], 0.0175, 0.056, [0, Math.PI / 2, 0]);
  }

  /* ---------- The gear train, in its own plane: x is forward, y up, z toward -x ---------- */
  const drive = new THREE.Group();
  drive.position.set(0, HEAD, SHAFT);
  drive.rotation.y = -Math.PI / 2;
  root.add(drive);
  const step = (from: [number, number], c: number, t: number): [number, number] => [from[0] - c * Math.cos(t), from[1] - c * Math.sin(t)];
  const head: [number, number] = [0, 0];
  const second = step(head, spec.centre3!, spec.toward3!);
  const first = step(second, spec.centre2!, spec.toward2!);
  const motor = step(first, spec.centre1!, spec.toward1!);
  const cut = (n: number, m: number, thin: number) => works.spur(n, m, thin, 0, fine ? 8 : 3);
  const turning = (at: [number, number]) => {
    const g = new THREE.Group();
    g.position.set(at[0], at[1], 0);
    drive.add(g);
    return g;
  };
  const wheels = [turning(motor), turning(first), turning(second), turning(head)] as const;
  const shaft = (g: THREE.Group, radius: number, x0: number, x1: number) => g.add(solid(steel, rod(radius, x1 - x0, 20).rotateX(Math.PI / 2).translate(0, 0, -(x0 + x1) / 2)));
  const gearSteel = stuff.machined("#c4c8cc");
  const put = (g: THREE.Group, plane: number, body: Parameters<typeof gear>[0]) => g.add(solid(gearSteel, gear(body).translate(0, 0, -plane)));
  put(wheels[0], PLANES[0], { teeth: 18, tooth: cut(18, 0.0015, 4e-5), face: 0.02, bore: 0.007, hub: [0.0105, 0.004] });
  put(wheels[1], PLANES[0], { teeth: 90, tooth: cut(90, 0.0015, 4e-5), face: 0.018, bore: 0.01, hub: [0.02, 0.002], web: [0.058, 0.007, 5] });
  put(wheels[1], PLANES[1], { teeth: 18, tooth: cut(18, 0.0025, 6e-5), face: 0.03, bore: 0.01 });
  put(wheels[2], PLANES[1], { teeth: 81, tooth: cut(81, 0.0025, 6e-5), face: 0.028, bore: 0.0135, hub: [0.028, 0.002], web: [0.088, 0.01, 6] });
  put(wheels[2], PLANES[2], { teeth: 18, tooth: cut(18, 0.004, 8e-5), face: 0.045, bore: 0.0135 });
  put(wheels[3], PLANES[2], { teeth: 72, tooth: cut(72, 0.004, 8e-5), face: 0.042, bore: 0.0175, hub: [0.036, 0.003], web: [0.124, 0.014, 6] });
  shaft(wheels[0], 0.007, 0.66, 0.878);
  shaft(wheels[1], 0.01, 0.712, 0.925);
  shaft(wheels[2], 0.0135, 0.712, 0.93);
  shaft(wheels[3], 0.0175, -0.68, 0.945);
  const sprockets = turning(head);
  const rim: THREE.Vector2[] = [];
  const tooth = works.sprocket(teeth, pitch, spec.roller!, fine ? 7 : 3);
  for (let i = 0; i < teeth; i++) {
    const [s, c] = [Math.sin((i * TAU) / teeth), Math.cos((i * TAU) / teeth)];
    for (let k = 0; k < tooth.length; k += 2) rim.push(new THREE.Vector2(tooth[k]! * c - tooth[k + 1]! * s, tooth[k]! * s + tooth[k + 1]! * c));
  }
  const toothed = new THREE.Shape(rim);
  toothed.holes.push(new THREE.Path().absarc(0, 0, 0.0175, 0, TAU, true) as THREE.Path);
  for (const x of CHAINS) {
    sprockets.add(solid(gearSteel, slab(toothed, 0.0115, 0.0016).translate(0, 0, -x)));
    sprockets.add(solid(gearSteel, slab(ring(0.032, 0.0175), 0.04, 0.0015, 32).translate(0, 0, -x)));
  }

  /* The plates that hold the shafts: a solid one behind, an open bridge in front, a clear guard over all. */
  const d = new Assembly();
  const cast = stuff.cast("#4d5a63");
  const shafts = [motor, first, second, head];
  const bores = [0.007, 0.01, 0.0135, 0.0175];
  const hull = new THREE.Shape();
  hull.moveTo(0.17, -0.068).lineTo(0.17, 0.05).absarc(0, 0, 0.17, 0.3, 1.9, false).lineTo(motor[0] - 0.03, motor[1] + 0.12).absarc(motor[0], motor[1], 0.095, 2.2, 3.6, false).lineTo(motor[0] - 0.095, -0.068).closePath();
  d.add(cast, slab(hull, 0.012, 0.002, 24), [0, 0, -PLATES[0]]);
  shafts.forEach((p, i) => {
    flangeBearing(d, [p[0], p[1], -PLATES[0] + 0.006], bores[i]!, [0, 0, 0]);
    d.add(cast, slab(ring(bores[i]! * 2.4 + 0.006, bores[i]! * 1.3), 0.016, 0.0015, 28), [p[0], p[1], -PLATES[1]]);
    flangeBearing(d, [p[0], p[1], -PLATES[1] - 0.008], bores[i]!, [0, Math.PI, 0]);
    const next = shafts[i + 1];
    if (next) {
      const [dx, dy] = [next[0] - p[0], next[1] - p[1]];
      d.add(cast, box(Math.hypot(dx, dy) - 0.03, 0.034, 0.012, 0.002), [(p[0] + next[0]) / 2, (p[1] + next[1]) / 2, -PLATES[1]], [0, 0, Math.atan2(dy, dx)]);
    }
  });
  for (const x of [motor[0], second[0] - 0.02, 0]) d.add(cast, box(0.036, 0.09, 0.012, 0.002), [x, -0.05, -PLATES[1]]);
  for (const x of [motor[0] - 0.07, -0.2, 0.15]) d.add(steel, rod(0.007, PLATES[1] - PLATES[0], 14), [x, -0.052, -(PLATES[0] + PLATES[1]) / 2], lie.z);
  motorBody(d, [motor[0], motor[1], -PLATES[0] + 0.012], 0.074, 0.24, [0, Math.PI, 0]);
  drive.add(d.build("drive frame"));
  if (fine) {
    const guard = new THREE.Mesh(slab(rounded(0.7, 0.36, 0.05), 0.15, 0), stuff.clear());
    guard.position.set(-0.17, 0.02, -(PLATES[0] + PLATES[1]) / 2 - 0.02);
    drive.add(guard);
  }
  /* The brake on the motor's far end: a lined disc between a fixed plate and one that springs press. */
  const far = PLATES[0] - 0.262;
  const b = new Assembly();
  b.add(cast, slab(ring(0.066, 0.01), 0.008, 0.001, 36), [motor[0], motor[1], -far]);
  for (let i = 0; i < 3; i++) b.add(steel, rod(0.004, 0.06, 12), [motor[0] + 0.057 * Math.cos((i * TAU) / 3), motor[1] + 0.057 * Math.sin((i * TAU) / 3), -far + 0.03], lie.z);
  b.add(cast, slab(ring(0.066, 0.02), 0.022, 0.0015, 36), [motor[0], motor[1], -far + 0.053]);
  drive.add(b.build("brake"));
  wheels[0].add(solid(stuff.flat("#5b4a3c", 0.9), slab(ring(0.046, 0.009), 0.007, 0.0008, 36).translate(0, 0, -far + 0.0085)));
  shaft(wheels[0], 0.008, far - 0.045, far + 0.012);
  const armature = solid(steel, slab(ring(0.062, 0.02), 0.006, 0.0008, 36));
  armature.position.set(motor[0], motor[1], -far + 0.0165);
  drive.add(armature);
  const springs = [0, 1, 2].map((i) => {
    const s = spring(0.006, 0.0009, 6, 0.03);
    s.mesh.position.set(motor[0] + 0.045 * Math.cos((i * TAU) / 3 + 0.5), motor[1] + 0.045 * Math.sin((i * TAU) / 3 + 0.5), 0);
    s.mesh.rotation.x = Math.PI / 2;
    drive.add(s.mesh);
    return s;
  });

  /* ---------- The door ---------- */
  const door = new THREE.Group();
  root.add(door);
  const p = new Assembly();
  const paint = stuff.paint("#7a5a3e");
  p.add(paint, box(dw, dh, 0.0064, 0.001), [0, 0, dd / 2 - 0.003]);
  for (const s of [-1, 1]) {
    p.add(paint, section.channel(0.045, dd, 0.006, dh), [(s * (dw - 0.045)) / 2, 0, 0], [-Math.PI / 2, 0, s > 0 ? Math.PI : 0]);
    p.add(paint, section.channel(0.045, dd, 0.006, dw - 0.02), [0, (s * (dh - 0.045)) / 2, 0], [0, Math.PI / 2, s > 0 ? -Math.PI / 2 : Math.PI / 2]);
  }
  for (const y of [-0.28, 0, 0.28]) p.add(paint, section.channel(0.028, 0.07, 0.005, dw - 0.1), [0, y, dd / 2 + 0.014], [0, Math.PI / 2, 0]);
  for (const x of [-0.36, 0.36]) p.add(paint, section.channel(0.02, 0.07, 0.005, dh - 0.08), [x, 0, dd / 2 + 0.009], [Math.PI / 2, Math.PI / 2, 0]);
  if (fine) for (const x of [-0.53, 0.53]) for (const y of [-0.42, -0.2, 0, 0.2, 0.42]) p.add(zinc, bolt(0.012), [x, y, dd / 2], [Math.PI / 2, 0, 0]);
  // A sight port with its swinging cover.
  p.add(steel, turned([[0.022, 0], [0.05, 0], [0.05, 0.02], [0.044, 0.026], [0.022, 0.026]], 32), [0, 0.14, dd / 2], [Math.PI / 2, 0, 0]);
  p.add(steel, slab(ring(0.046, 0), 0.006, 0.001, 32), [0.082, 0.17, dd / 2 + 0.032]);
  p.add(steel, rod(0.006, 0.05, 12), [0.045, 0.175, dd / 2 + 0.02], lie.z);
  nameplate(p, [0, -0.145, dd / 2 + 0.002], 0.24, 0.1);
  // Lugs and clevises for the chains, set back so that the door leans on its seal.
  const hook = SHAFT + r - DOOR;
  for (const x of CHAINS) {
    for (const o of [-0.012, 0.012]) p.add(steel, box(0.008, 0.09, 0.05, 0.0015), [x + o, dh / 2 + 0.03, hook]);
    p.add(steel, rod(0.0065, 0.044, 12), [x, dh / 2 + 0.055, hook], lie.x);
  }
  for (const s of [-1, 1]) for (const y of [-0.4, 0.4]) p.add(steel, box(0.05, 0.07, 0.014, 0.002), [s * (dw / 2 + 0.01), y, 0]);
  // The keeper the bolt goes into.
  p.add(steel, slab(ring(0.026, 0.0125), 0.03, 0.002, 28), [dw / 2 + 0.012, 0.22, dd / 2 - 0.02], [0, Math.PI / 2, 0]);
  door.add(p.build("door"));
  const hotSide = finish(surfaces.refractory(), { color: "#dccaa9", emissive: 0xffffff, glow: 0 });
  const liner = solid(hotSide, box(dw - 0.1, dh - 0.1, dd - 0.03, 0.01));
  liner.position.z = -0.012;
  door.add(liner);
  const glass = new THREE.MeshStandardMaterial({ color: 0x110804, emissive: 0xffffff, emissiveIntensity: 0, roughness: 0.15 });
  const port = new THREE.Mesh(new THREE.CircleGeometry(0.021, 24), glass);
  port.position.set(0, 0.14, dd / 2 + 0.012);
  door.add(port);
  const rollerR = 0.026;
  const rollers = [-1, 1].flatMap((s) =>
    [-0.4, 0.4].map((y) => {
      const m = solid(steel, turned([[0.008, -0.012], [rollerR, -0.012], [rollerR, 0.012], [0.02, 0.013], [0.008, 0.013]], 28).rotateZ(Math.PI / 2));
      m.position.set(s * (dw / 2 + 0.045), y, 0);
      door.add(m);
      return m;
    }),
  );

  /* ---------- The counterweight, on its own two guide rods ---------- */
  const weight = new THREE.Group();
  root.add(weight);
  const w = new Assembly();
  const [ww, wd] = [1.0, 0.05];
  const wh = spec.counterweightKg! / (7850 * ww * wd);
  for (let i = 0; i < 4; i++) w.add(stuff.cast("#33393d"), box(ww, wh / 4 - 0.002, wd, 0.002), [0, wh * ((i + 0.5) / 4 - 0.5), 0]);
  for (const x of CHAINS) {
    w.add(steel, rod(0.007, wh + 0.07, 12), [x, 0.03, 0]);
    w.add(zinc, bolt(0.013), [x, wh / 2, 0]);
  }
  const weightAt = SHAFT - r;
  for (const s of [-1, 1]) {
    a.add(bright, rod(0.007, 1.5, 12), [s * 0.53, HEAD - 0.86, weightAt]);
    w.add(steel, slab(ring(0.018, 0.008), wh * 0.6, 0.002, 20), [s * 0.53, 0, 0], [Math.PI / 2, 0, 0]);
  }
  weight.add(w.build("counterweight"));
  const chains = CHAINS.map((x) => {
    const c = rollerChain(PINS, pitch, spec.roller!);
    c.group.position.z = -x;
    drive.add(c.group);
    return c;
  });

  /* ---------- The bolt, on the right guide ---------- */
  const boltY = eye + 0.22;
  const boltZ = DOOR + dd / 2 - 0.02;
  a.add(stuff.cast("#5d2a24"), box(0.13, 0.075, 0.075, 0.006), [0.835, boltY, boltZ]);
  a.add(post, box(0.03, 0.11, 0.1, 0.003), [0.755, boltY, boltZ]);
  a.add(stuff.rubber(), pipe([[0.89, boltY, boltZ], [0.96, boltY + 0.05, boltZ], [1.0, boltY + 0.3, boltZ - 0.1], [1.12, 1.62, -0.2]], 0.006, 8));
  const bar = new THREE.Group();
  root.add(bar);
  bar.add(solid(bright, rod(0.0115, 0.21, 24, 0.003).rotateZ(Math.PI / 2).translate(0.7, boltY, boltZ)));
  bar.add(solid(steel, slab(ring(0.018, 0.0115), 0.004, 0.0006, 24).rotateY(Math.PI / 2).translate(0.722, boltY, boltZ)));

  /* ---------- The control cabinet ---------- */
  const [px, py, pz] = [1.3, 1.42, -0.12];
  a.add(stuff.paint("#c9ccce"), box(0.46, 0.72, 0.2, 0.012), [px, py, pz - 0.1]);
  a.add(stuff.paint("#d6d9da"), box(0.43, 0.69, 0.014, 0.005), [px, py, pz + 0.004]);
  a.add(post, section.tube(0.08, 0.08, 0.004, py - 0.36), [px, (py - 0.36) / 2, pz - 0.1], [Math.PI / 2, 0, 0]);
  a.add(post, box(0.3, 0.012, 0.3, 0.002), [px, 0.006, pz - 0.1]);
  a.add(stuff.rubber(), slab(ring(0.017, 0), 0.03, 0.002, 24), [px + 0.17, py - 0.02, pz + 0.02]);
  a.add(zinc, conduit([[px, py + 0.36, pz - 0.1], [px, HEAD - 0.4, pz - 0.1], [PLATES[1] + 0.1, HEAD - 0.4, pz - 0.1], [PLATES[1] + 0.1, HEAD - 0.4, -0.52], [0.62, HEAD - 0.4, -0.52], [0.62, HEAD - 0.12, -0.4]], 0.0135, 0.05));
  const display = new Display(640, 420);
  const panel = new THREE.Mesh(new THREE.PlaneGeometry(0.3, 0.197), display.material);
  panel.position.set(px, py + 0.17, pz + 0.0125);
  root.add(panel);
  a.add(stuff.rubber(), slab(collar(0.33, 0.227, [0.3, 0.197]), 0.012, 0.002), [px, py + 0.17, pz + 0.014]);
  const [red, amber, green] = [pilot("#ff2a16"), pilot("#ffa51f"), pilot("#19ff6a")];
  [red, amber, green].forEach((l, i) => {
    l.mesh.rotation.x = Math.PI / 2;
    l.mesh.position.set(px - 0.1 + i * 0.1, py - 0.02, pz + 0.012);
    root.add(l.mesh);
  });
  // Emergency stop.
  a.add(stuff.paint("#d8b21c"), slab(ring(0.045, 0), 0.006, 0.001, 32), [px, py - 0.2, pz + 0.014]);
  a.add(stuff.paint("#a8201a"), turned([[0.012, 0], [0.012, 0.02], [0.028, 0.024], [0.03, 0.034], [0.024, 0.042], [0, 0.045]], 28), [px, py - 0.2, pz + 0.016], [Math.PI / 2, 0, 0]);
  root.add(a.build("chamber body"));

  /* ---------- Drawing one moment ---------- */
  const colour = new THREE.Color();
  const turn = TAU / teeth;
  // The first pin sits in the door's clevis. Count whole links from there up to the sprocket with
  // the door shut; the turnbuckle at the clevis takes up what is left over.
  const clevis = eye + dh / 2 + 0.055 - HEAD;
  const run = Math.round(-clevis / pitch - 0.5);
  function update(s: Machine["state"]) {
    const up = s.door!;
    door.position.set(0, eye + up, DOOR);
    for (const m of rollers) m.rotation.x = -up / rollerR;
    wheels[0].rotation.z = s.motor!;
    wheels[1].rotation.z = s.first!;
    wheels[2].rotation.z = s.second!;
    wheels[3].rotation.z = s.head!;
    sprockets.rotation.z = s.chain!;
    // Pins hang straight from the door to the sprocket, ride its seats over the top, and hang
    // straight again to the counterweight.
    const links = Math.floor(up / pitch);
    const within = up - links * pitch - pitch / 2;
    const lead = Math.asin(within / r);
    const engaged = run - links;
    const over = Math.round((Math.PI - lead) / turn);
    const end = lead + over * turn;
    const pin = (i: number): [number, number] => {
      const k = i - engaged;
      if (k <= 0) return [r * Math.cos(lead), within + k * pitch];
      if (k <= over) return [r * Math.cos(lead + k * turn), r * Math.sin(lead + k * turn)];
      return [r * Math.cos(end), r * Math.sin(end) - (k - over) * pitch];
    };
    for (const c of chains) c.lay(pin);
    const last = pin(PINS - 1);
    weight.position.set(0, HEAD + last[1] - wh / 2 - 0.055, SHAFT + last[0]);
    bar.position.x = s.bolt!;
    armature.position.z = -far + 0.0165 + s.brakeGap!;
    for (const c of springs) {
      c.press(0.021 - s.brakeGap!);
      c.mesh.position.z = -far + 0.0195 + s.brakeGap!;
    }
    // Heat.
    blackbody(s.hotFace!, colour);
    brick.emissive.copy(colour);
    brick.emissiveIntensity = 2.6;
    hotSide.emissive.copy(colour);
    hotSide.emissiveIntensity = 0.8;
    glass.emissive.copy(colour);
    glass.emissiveIntensity = 3;
    heat.color.copy(colour).multiplyScalar(1 / Math.max(colour.r, 1e-6));
    heat.intensity = 15 * colour.r * Math.min(1, up / oh);
    // Lamps and panel.
    // A signature answers the last refusal at once.
    const refused = s.refused! > 0 && !s.signed;
    const blink = refused && Math.floor(s.refused! * 6) % 2 === 0;
    red.on(blink ? 5 : s.stage === 0 && !s.signed ? 2 : 0);
    amber.on(s.stage! > 0 && s.stage! !== 3 ? 2 : 0);
    green.on(s.signed ? 1.6 : 0);
    const degrees = Math.round((s.hotFace! - 273.15) / 5) * 5;
    const words = refused ? "NO SIGNED RELEASE" : ["LOCKED", "BOLT OUT", "OPENING", "OPEN", "CLOSING", "BOLT IN"][s.stage!]!;
    display.say(`${words}${degrees}${s.signed}${Math.round(up * 50)}`, (g, w0, h0) => {
      g.fillStyle = "#8fa3ad";
      g.font = sans(30, 500);
      g.fillText("Chamber 1", 34, 56);
      g.fillStyle = refused ? "#ff6a55" : s.stage ? "#ffd27a" : "#e9f1f4";
      g.font = sans(refused ? 50 : 66);
      g.fillText(words, 32, 142);
      g.fillStyle = s.signed ? "#5cf09b" : "#ff8c7a";
      g.font = sans(32, 500);
      g.fillText(s.signed ? "Release signed" : "Waiting for a signed release", 34, 200);
      g.fillStyle = "#27343b";
      g.fillRect(34, 236, w0 - 68, 10);
      g.fillStyle = "#6fd0e6";
      g.fillRect(34, 236, (w0 - 68) * Math.min(1, up / spec.travel!), 10);
      g.fillStyle = "#e9f1f4";
      g.font = mono(76);
      g.fillText(`${degrees} °C`, 32, h0 - 62);
      g.font = sans(26, 500);
      g.fillStyle = "#8fa3ad";
      g.fillText("Hot face", 34, h0 - 24);
      g.fillText(`Door ${(up * 100).toFixed(0)} cm`, w0 - 190, h0 - 24);
    });
  }
  update(machine.state);
  return {
    group: root,
    machine,
    heat,
    step(seconds: number) {
      update(machine.step(seconds));
    },
    dispose() {
      display.dispose();
    },
  };
}
export type Chamber = ReturnType<typeof chamber>;
