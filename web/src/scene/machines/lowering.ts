/**
 * The device that lowers a casket. web/works/src/lowering.rs works it: the weight turns two long
 * rollers, mitre gears at the corners tie them together, and three pairs of gears step the turn up
 * to a governor whose shoes press on a drum. This draws every one of those parts.
 *
 * The grave's long axis is x, the ground is y = 0, and the frame stands on the boards of
 * scene/cemetery.ts `graveside`.
 */
import * as THREE from "three";
import { blade, bloom, bothSides, type Bloom } from "../cemetery";
import { Assembly, bevelGear, bolt, box, gear, joined, mapped, pipe, placed, ring, rod, rounded, shaded, slab, TAU, turned, type V3 } from "../kit";
import { stuff } from "../stuff";
import type { Machine, Works } from "../works";
import { flangeBearing, lie, solid } from "./parts";

/** Height of the rollers above the ground. */
export const RAIL = 0.2;
/** Mitre gears: teeth, and the distance from their apex to the outer end of a tooth. */
const MITRE = { teeth: 20, outer: 0.0495, face: 0.014 };
/** Where the straps cross the grave. */
const STRAPS = [-0.72, 0, 0.72];
/** The gear pairs' planes along z, from the first to the governor's. */
const PLANES = [0, 0.0175, 0.032] as const;

export function lowering(works: Works, fine = true) {
  const machine = works.machine("lowering");
  const { spec } = machine;
  const root = new THREE.Group();
  root.name = "lowering device";
  const [bright, steel, castGrey, brass, dark] = [stuff.chrome(), stuff.machined("#c8ccd0"), stuff.cast("#6d757a"), stuff.flat("#b08a45", 0.32, 0.95), stuff.rubber()];
  const band = 0.052;
  /** Rollers' and cross shafts' centres. The straps leave the rollers on the inside. */
  const across = spec.insideWidth! / 2 + 0.042;
  const end = spec.insideLength! / 2 + 0.05;

  /* ---------- Frame: stainless rails on posts, a cast box at each corner ---------- */
  const a = new Assembly();
  for (const s of [-1, 1]) {
    // The outer rail each roller hides behind, in two telescoping lengths.
    a.add(bright, rod(0.0165, 2 * end - 0.1, 24).rotateZ(Math.PI / 2), [0, RAIL + 0.055, s * (across + 0.03)]);
    a.add(bright, rod(0.0205, end * 1.02, 24).rotateZ(Math.PI / 2), [-end * 0.42, RAIL + 0.055, s * (across + 0.03)]);
    a.add(steel, slab(ring(0.0245, 0.0168), 0.03, 0.002, 28), [end * 0.1, RAIL + 0.055, s * (across + 0.03)], [0, Math.PI / 2, 0]);
    a.add(bright, rod(0.0165, 2 * across - 0.1, 24).rotateX(Math.PI / 2), [s * (end + 0.03), RAIL + 0.055, 0]);
    // A lower rail, for stiffness.
    a.add(bright, rod(0.011, 2 * end - 0.1, 18).rotateZ(Math.PI / 2), [0, 0.075, s * (across + 0.036)]);
    // Middle legs.
    for (const x of [-0.42, 0.42]) {
      a.add(bright, rod(0.011, RAIL + 0.02, 18), [x, (RAIL + 0.055 + 0.038) / 2, s * (across + 0.036)]);
      a.add(dark, turned([[0, 0], [0.03, 0], [0.03, 0.008], [0.016, 0.018], [0.0112, 0.03]], 24), [x, 0.038, s * (across + 0.036)]);
    }
  }
  for (const sx of [-1, 1])
    for (const sz of [-1, 1]) {
      const at: V3 = [sx * end, RAIL, sz * across];
      // The corner casting is open on top and inside, so that the mitre gears can be greased.
      const base = rounded(0.15, 0.15, 0.028);
      a.add(castGrey, slab(base, 0.01, 0.002).rotateX(Math.PI / 2), [at[0], RAIL - 0.058, at[2]]);
      a.add(castGrey, box(0.15, 0.12, 0.011, 0.003), [at[0], RAIL, at[2] + sz * 0.07]);
      a.add(castGrey, box(0.011, 0.12, 0.15, 0.003), [at[0] + sx * 0.07, RAIL, at[2]]);
      a.add(castGrey, slab(ring(0.026, 0.0125), 0.03, 0.002, 28), [at[0] - sx * 0.064, RAIL, at[2]], [0, Math.PI / 2, 0]);
      a.add(castGrey, slab(ring(0.026, 0.0125), 0.03, 0.002, 28), [at[0], RAIL, at[2] - sz * 0.064]);
      for (const [dx, dz] of [[0.05, 0.05], [-0.05, 0.05], [0.05, -0.05]] as const) a.add(stuff.galvanized(), bolt(0.007), [at[0] + sx * dx, RAIL - 0.053, at[2] + sz * dz]);
      a.add(castGrey, rod(0.017, RAIL - 0.1, 20), [at[0] + sx * 0.03, (RAIL - 0.02) / 2 + 0.0, at[2] + sz * 0.03]);
      a.add(dark, turned([[0, 0], [0.045, 0], [0.045, 0.01], [0.025, 0.022], [0.0172, 0.035]], 28), [at[0] + sx * 0.03, 0.038, at[2] + sz * 0.03]);
      // The rail's sockets.
      a.add(castGrey, slab(ring(0.026, 0.0166), 0.055, 0.002, 28), [at[0] - sx * 0.07, RAIL + 0.055, sz * (across + 0.03)], [0, Math.PI / 2, 0]);
      a.add(castGrey, slab(ring(0.026, 0.0166), 0.055, 0.002, 28), [sx * (end + 0.03), RAIL + 0.055, at[2] - sz * 0.07]);
    }

  /* ---------- Rollers with their webbing, and the cross shafts ---------- */
  const web = stuff.webbing("#2f4a3a");
  const mitre = works.bevel(MITRE.teeth, MITRE.teeth, 0.006, fine ? 7 : 3);
  const cone = (bore: number) => bevelGear(MITRE.teeth, mitre, MITRE.outer, MITRE.face, bore, 0.017);
  /** Stands a gear built about +z, meshing toward +x, on a shaft along `axis`, meshing toward `mesh`. */
  const stood = (axis: V3, mesh: V3) => {
    const g = new THREE.Group();
    const [z, x] = [new THREE.Vector3(...axis), new THREE.Vector3(...mesh)];
    g.setRotationFromMatrix(new THREE.Matrix4().makeBasis(x, z.clone().cross(x), z));
    const spin = new THREE.Group();
    g.add(spin);
    spin.add(solid(steel, cone(0.0115)));
    return { g, spin };
  };
  const corners: { along: THREE.Group; across: THREE.Group; way: number }[] = [];
  const rollers = [-1, 1].map((sz) => {
    const g = new THREE.Group();
    g.position.set(0, RAIL, sz * across);
    root.add(g);
    g.add(solid(bright, rod(spec.core!, 2 * end - 0.23, 32).rotateZ(Math.PI / 2)));
    g.add(solid(steel, rod(0.0115, 2 * end - 0.07, 20).rotateZ(Math.PI / 2)));
    // Collars that keep each strap in its place, and the webbing wound between them.
    for (const x of STRAPS) for (const o of [-1, 1]) g.add(solid(steel, slab(ring(0.046, spec.core!), 0.003, 0.0006, 36).rotateY(Math.PI / 2).translate(x + o * (band / 2 + 0.004), 0, 0)));
    const wound = STRAPS.map((x) => {
      const m = solid(web, turned([[0.6, -band / 2], [0.985, -band / 2], [1, -band / 2 + 0.002], [1, band / 2 - 0.002], [0.985, band / 2], [0.6, band / 2]], 40).rotateZ(Math.PI / 2));
      m.position.x = x;
      g.add(m);
      return m;
    });
    return { g, wound, side: sz };
  });
  const cross = [-1, 1].map((sx) => {
    const g = new THREE.Group();
    g.position.set(sx * end, RAIL, 0);
    root.add(g);
    g.add(solid(steel, rod(0.0115, 2 * across - 0.07, 20).rotateX(Math.PI / 2)));
    return { g, side: sx };
  });
  for (const sx of [-1, 1])
    for (const sz of [-1, 1]) {
      const [long, wide] = [stood([-sx, 0, 0], [0, 0, -sz]), stood([0, 0, -sz], [-sx, 0, 0])];
      for (const x of [long, wide]) {
        x.g.position.set(sx * end, RAIL, sz * across);
        root.add(x.g);
      }
      corners.push({ along: long.spin, across: wide.spin, way: sx * sz });
    }

  /* ---------- The gear box in the middle of one end ---------- */
  const train = new THREE.Group();
  train.position.set(end, RAIL, 0);
  root.add(train);
  const back = (from: [number, number], c: number, t: number): [number, number] => [from[0] - c * Math.cos(t), from[1] - c * Math.sin(t)];
  const shafts: [number, number][] = [[0, 0]];
  shafts.push(back(shafts[0]!, spec.centre1!, spec.toward1!));
  shafts.push(back(shafts[1]!, spec.centre2!, spec.toward2!));
  shafts.push(back(shafts[2]!, spec.centre3!, spec.toward3!));
  const wheels = shafts.map(([x, y]) => {
    const g = new THREE.Group();
    g.position.set(x, y, 0);
    train.add(g);
    return g;
  });
  const steps = fine ? 8 : 3;
  const thin = spec.thinning!;
  const put = (g: THREE.Group, z: number, m: THREE.Material, body: Parameters<typeof gear>[0]) => g.add(solid(m, gear(body).translate(0, 0, z)));
  put(wheels[0]!, PLANES[0], brass, { teeth: 60, tooth: works.spur(60, 0.002, thin, 0, steps), face: 0.014, bore: 0.0115, hub: [0.02, 0.001], web: [0.05, 0.006, 5] });
  put(wheels[1]!, PLANES[0], steel, { teeth: 18, tooth: works.spur(18, 0.002, thin, 0, steps), face: 0.016, bore: 0.005 });
  put(wheels[1]!, PLANES[1], brass, { teeth: 64, tooth: works.spur(64, 0.0015, thin, 0, steps), face: 0.011, bore: 0.005, hub: [0.011, 0.001], web: [0.04, 0.005, 5] });
  put(wheels[2]!, PLANES[1], steel, { teeth: 18, tooth: works.spur(18, 0.0015, thin, 0, steps), face: 0.013, bore: 0.004 });
  put(wheels[2]!, PLANES[2], brass, { teeth: 68, tooth: works.spur(68, 0.00125, thin, 0, steps), face: 0.009, bore: 0.004, hub: [0.009, 0.001], web: [0.036, 0.0045, 5] });
  put(wheels[3]!, PLANES[2], steel, { teeth: 18, tooth: works.spur(18, 0.00125, thin, 0, steps), face: 0.011, bore: 0.004 });
  wheels.slice(1).forEach((g, i) => g.add(solid(steel, rod(i === 0 ? 0.005 : 0.004, 0.092, 14).rotateX(Math.PI / 2).translate(0, 0, 0.025))));

  /* The governor: four shoes on pins, held in by springs, inside a drum that does not turn. */
  const [gx, gy] = shafts[3]!;
  const govern = 0.058;
  const spider = new Assembly();
  spider.add(steel, slab(ring(0.026, 0.004), 0.004, 0.0006, 32), [0, 0, govern - 0.009]);
  spider.add(steel, rod(0.007, 0.018, 20), [0, 0, govern], lie.z);
  const shoes = [0, 1, 2, 3].map((i) => {
    const arc = new THREE.Shape();
    arc.absarc(0, 0, 0.0384, -0.62, 0.62, false);
    arc.absarc(0, 0, 0.022, 0.62, -0.62, true);
    const g = new THREE.Group();
    g.rotation.z = (i * TAU) / 4;
    const lined = new THREE.Shape();
    lined.absarc(0, 0, 0.0384, -0.55, 0.55, false);
    lined.absarc(0, 0, 0.0362, 0.55, -0.55, true);
    const slide = new THREE.Group();
    slide.add(solid(castGrey, slab(arc, 0.012, 0.0008, 14).translate(-0.0014, 0, govern)));
    slide.add(solid(stuff.flat("#4c3b2e", 0.95), slab(lined, 0.0126, 0.0003, 14).translate(0, 0, govern)));
    g.add(slide);
    spider.add(bright, placed(rod(0.0026, 0.03, 12), [0.024, 0, 0], [0, 0, 0]), [0, 0, govern - 0.004], [0, 0, 0]);
    wheels[3]!.add(g);
    return slide;
  });
  wheels[3]!.add(spider.build("spider"));

  const c = new Assembly();
  const drum = new THREE.Shape().absarc(gx, gy, 0.0465, 0, TAU) as THREE.Shape;
  drum.holes.push(new THREE.Path().absarc(gx, gy, 0.04, 0, TAU, true) as THREE.Path);
  c.add(castGrey, slab(drum, 0.018, 0.001, 48), [0, 0, govern]);
  for (let i = 0; i < 12; i++) c.add(castGrey, box(0.003, 0.012, 0.017, 0.0006), [gx + 0.05 * Math.cos((i * TAU) / 12), gy + 0.05 * Math.sin((i * TAU) / 12), govern], [0, 0, (i * TAU) / 12 - Math.PI / 2]);
  // Two bearing plates, the outer one cut away over the gears.
  const hull = new THREE.Shape();
  hull.moveTo(-0.108, -0.128).lineTo(0.13, -0.128).lineTo(0.13, -0.03).lineTo(0.07, 0.035).absarc(0, 0, 0.074, 0.4, 2.6, false).lineTo(-0.108, -0.03).closePath();
  c.add(castGrey, slab(hull, 0.006, 0.001, 24), [0, 0, -0.018]);
  shafts.forEach(([x, y], i) => {
    const bore = [0.0115, 0.005, 0.004, 0.004][i]!;
    if (i) flangeBearing(c, [x, y, -0.021], bore, [0, Math.PI, 0]);
    if (i && i < 3) {
      c.add(castGrey, slab(ring(bore * 2.6, bore * 1.3), 0.005, 0.0008, 24), [x, y, 0.046]);
      flangeBearing(c, [x, y, 0.0485], bore);
    }
  });
  // The arm that carries those two bearings, standing on the floor of the box.
  const [s1, s2] = [shafts[1]!, shafts[2]!];
  c.add(castGrey, box(Math.hypot(s2[0] - s1[0], s2[1] - s1[1]), 0.014, 0.004, 0.0008), [(s1[0] + s2[0]) / 2, (s1[1] + s2[1]) / 2, 0.046], [0, 0, Math.atan2(s2[1] - s1[1], s2[0] - s1[0])]);
  c.add(castGrey, box(0.016, 0.055, 0.004, 0.0008), [s1[0] - 0.004, s1[1] - 0.028, 0.046]);
  c.add(castGrey, box(0.24, 0.007, 0.1, 0.0015), [0.011, -0.1315, 0.028]);
  for (const x of [-0.095, 0.115]) for (const z of [-0.008, 0.062]) c.add(stuff.galvanized(), bolt(0.006), [x, -0.128, z]);
  if (fine) {
    const cover = new THREE.Mesh(joined([box(0.24, 0.002, 0.1, 0).translate(0.011, 0.082, 0.03), box(0.002, 0.21, 0.1, 0).translate(0.13, -0.022, 0.03), box(0.24, 0.21, 0.002, 0).translate(0.011, -0.022, 0.08)]), stuff.clear());
    train.add(cover);
  }

  /* The hand brake: a lined disc on the governor's shaft, pinched by a lever; and the crank. */
  wheels[3]!.add(solid(steel, slab(ring(0.046, 0.004), 0.005, 0.0006, 40).translate(0, 0, -0.034)));
  const jaws = [-1, 1].map((s) => {
    const m = solid(castGrey, box(0.018, 0.03, 0.008, 0.0015));
    m.position.set(gx + 0.044, gy + 0.004, -0.034 + s * 0.0075);
    train.add(m);
    return { m, s };
  });
  const lever = new THREE.Group();
  lever.position.set(gx + 0.056, gy + 0.004, -0.034);
  train.add(lever);
  lever.add(solid(bright, joined([pipe([[0, 0, 0], [0.02, 0.07, 0], [0.028, 0.17, 0]], 0.0055, 10), rod(0.011, 0.03, 16).rotateX(Math.PI / 2)])));
  lever.add(solid(stuff.paint("#8c1f1a"), turned([[0, 0], [0.009, 0.004], [0.011, 0.03], [0.009, 0.062], [0, 0.068]], 20).translate(0.028, 0.165, 0)));
  const crank = new Assembly();
  crank.add(bright, box(0.016, 0.15, 0.008, 0.002), [0, 0.062, 0.016]);
  crank.add(bright, rod(0.017, 0.02, 24), [0, 0, 0.012], lie.z);
  crank.add(stuff.paint("#22282b"), rod(0.012, 0.085, 20, 0.004), [0, 0.128, 0.06], lie.z);
  const handle = crank.build("crank");
  // On the end of the cross shaft that sticks out of the corner box.
  handle.position.set(0, 0, across + 0.074);
  cross[1]!.g.add(handle, solid(steel, rod(0.0115, 0.13, 20).rotateX(Math.PI / 2).translate(0, 0, across + 0.026)));
  train.add(c.build("gear box"));
  root.add(a.build("frame"));

  /* ---------- The casket, and the straps under it ---------- */
  const load = new THREE.Group();
  root.add(load);
  load.add(casket());
  const straps = STRAPS.map((x) => {
    const g = new THREE.BufferGeometry();
    const n = 5;
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array((n + 1) * 4 * 3), 3));
    g.setAttribute("normal", new THREE.BufferAttribute(new Float32Array((n + 1) * 4 * 3), 3));
    g.setAttribute("uv", new THREE.BufferAttribute(new Float32Array((n + 1) * 4 * 2), 2));
    const index: number[] = [];
    for (let i = 0; i < n; i++) for (const o of [0, 2]) {
      const [p, q, r, s] = [i * 4 + o, i * 4 + o + 1, i * 4 + o + 4, i * 4 + o + 5];
      index.push(...(o ? [p, q, r, q, s, r] : [p, r, q, q, r, s]));
    }
    g.setIndex(index);
    const mesh = solid(web, g);
    mesh.position.x = x;
    mesh.frustumCulled = false;
    root.add(mesh);
    return g;
  });
  const half = spec.insideWidth! / 2 - spec.aside!;
  /** The strap's path across the grave, as [z, y], from one roller to the other. */
  function lay(drop: number, radius: number) {
    const low = RAIL - drop;
    const leave = across - radius;
    const path: [number, number][] = [[-leave, RAIL], [-half - 0.0015, low + 0.012], [-half + 0.012, low - 0.0015], [half - 0.012, low - 0.0015], [half + 0.0015, low + 0.012], [leave, RAIL]];
    // Measured from the casket's middle, because that is where the webbing stays put.
    const along = [0];
    for (let i = 1; i < path.length; i++) along.push(along[i - 1]! + Math.hypot(path[i]![0] - path[i - 1]![0], path[i]![1] - path[i - 1]![1]));
    const middle = along.at(-1)! / 2;
    for (const g of straps) {
      const [p, n, uv] = ["position", "normal", "uv"].map((k) => g.getAttribute(k) as THREE.BufferAttribute) as [THREE.BufferAttribute, THREE.BufferAttribute, THREE.BufferAttribute];
      path.forEach(([z, y], i) => {
        const [b, f] = [path[Math.max(0, i - 1)]!, path[Math.min(path.length - 1, i + 1)]!];
        const l = Math.hypot(f[0] - b[0], f[1] - b[1]) || 1;
        const up: [number, number] = [-(f[1] - b[1]) / l, (f[0] - b[0]) / l];
        for (let k = 0; k < 4; k++) {
          const face = k < 2 ? 1 : -1;
          p.setXYZ(i * 4 + k, (k % 2 ? band : -band) / 2, y + up[1] * 0.0008 * face, z + up[0] * 0.0008 * face);
          n.setXYZ(i * 4 + k, 0, up[1] * face, up[0] * face);
          uv.setXY(i * 4 + k, k % 2 ? band : 0, along[i]! - middle);
        }
      });
      for (const x of [p, n, uv]) x.needsUpdate = true;
    }
  }

  function update(s: Machine["state"]) {
    const turn = s.roller!;
    for (const r of rollers) {
      // Both rollers let go on the inside, so they turn opposite ways.
      r.g.rotation.x = -r.side * turn;
      for (const w of r.wound) w.scale.set(1, s.radius!, s.radius!);
    }
    for (const x of cross) x.g.rotation.z = x.side * turn;
    for (const k of corners) {
      k.along.rotation.z = k.way * turn;
      k.across.rotation.z = -(k.way * turn + Math.PI / MITRE.teeth);
    }
    wheels[0]!.rotation.z = s.first!;
    wheels[1]!.rotation.z = s.second!;
    wheels[2]!.rotation.z = s.third!;
    wheels[3]!.rotation.z = s.governor!;
    // The shoes cross their gap to the drum: 1.5 mm.
    for (const slide of shoes) slide.position.x = 0.0015 * s.shoe!;
    for (const { m, s: way } of jaws) m.position.z = -0.034 + way * (0.0068 + 0.003 * (1 - s.hold!));
    lever.rotation.z = -0.15 - 0.55 * (1 - s.hold!);
    load.position.y = RAIL - s.drop!;
    lay(s.drop!, s.radius!);
  }
  update(machine.state);
  return {
    group: root,
    machine,
    step(seconds: number) {
      update(machine.step(seconds));
    },
  };
}

/** A closed hardwood casket: moulded base and lid, bar handles, a spray of flowers. Its underside is y = 0. */
export function casket() {
  const a = new Assembly();
  const wood = stuff.veneer("#b98468");
  const [L, W] = [2.03, 0.65];
  /** A moulding run round a rectangle with eased corners. Each profile point is [distance out from the edge, height]. */
  const run = (profile: [number, number][], l: number, w: number, r: number) => {
    const steps = 6;
    const around = 4 * (steps + 1);
    const at = (i: number, k: number): V3 => {
      const [out, y] = profile[k]!;
      const q = Math.floor((i % around) / (steps + 1));
      const t = ((q + ((i % around) % (steps + 1)) / steps) * Math.PI) / 2;
      // The corner's own radius shrinks with the inset, down to a sharp mitre, so opposite corners never cross.
      const round = Math.max(0.0005, r + out);
      const [cx, cz] = [Math.max(0, l / 2 + out - round), Math.max(0, w / 2 + out - round)];
      return [(q === 0 || q === 3 ? 1 : -1) * cx + round * Math.cos(t), y, (q < 2 ? 1 : -1) * cz + round * Math.sin(t)];
    };
    const p: number[] = [];
    for (let i = 0; i < around; i++) for (let k = 0; k < profile.length - 1; k++) p.push(...at(i, k), ...at(i, k + 1), ...at(i + 1, k), ...at(i + 1, k), ...at(i, k + 1), ...at(i + 1, k + 1));
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
    return mapped(shaded(g, 0.5));
  };
  a.add(wood, run([[-0.05, 0], [0.012, 0], [0.018, 0.006], [0.018, 0.05], [0.012, 0.062], [0.002, 0.075], [-0.012, 0.085], [-0.016, 0.1], [-0.016, 0.3], [-0.008, 0.318], [0.004, 0.33], [0.01, 0.345], [0.01, 0.362], [0, 0.366]], L, W, 0.035));
  a.add(wood, slab(rounded(L - 0.08, W - 0.08, 0.02), 0.012, 0.002).rotateX(Math.PI / 2), [0, 0.006, 0]);
  // The lid, in two halves with a shadow line between: a cove, then a crown that rises to the middle.
  const crown = Array.from({ length: 9 }, (_, i): [number, number] => {
    const t = i / 8;
    return [-0.05 - (W / 2 - 0.0508) * t, 0.432 + 0.07 * Math.sin((t * Math.PI) / 2)];
  });
  for (const [x0, l] of [[-0.509, 1.012], [0.509, 1.012]] as const) a.add(wood, run([[0.006, 0.369], [0.012, 0.374], [0.012, 0.392], [0.002, 0.4], [-0.018, 0.406], [-0.034, 0.416], ...crown], l, W, 0.03), [x0, 0, 0]);
  const metal = stuff.flat("#b9a27a", 0.28, 0.95);
  for (const s of [-1, 1]) {
    a.add(metal, rod(0.0115, L * 0.84, 20).rotateZ(Math.PI / 2), [0, 0.24, s * (W / 2 + 0.046)]);
    for (const x of [-0.72, -0.24, 0.24, 0.72]) {
      a.add(metal, turned([[0.03, 0], [0.03, 0.004], [0.014, 0.01], [0.009, 0.03], [0.009, 0.05]], 20), [x, 0.24, s * (W / 2 - 0.018)], [(s * Math.PI) / 2, 0, 0]);
      a.add(metal, slab(ring(0.018, 0.0115), 0.024, 0.002, 20), [x, 0.24, s * (W / 2 + 0.046)], [0, Math.PI / 2, 0]);
    }
    for (const x of [-1, 1]) a.add(metal, turned([[0.026, 0], [0.026, 0.004], [0.018, 0.008], [0, 0.01]], 20), [x * 0.93, 0.35, s * (W / 2 + 0.01)], [(s * Math.PI) / 2, 0, 0]);
  }
  // A spray over the closed lid: fern and leaf first, then lilies, roses and carnations, fullest in the middle.
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < 150; i++) {
    const [t, out] = [random() * TAU, Math.sqrt(random())];
    const at: V3 = [out * 0.36 * Math.cos(t), 0.535 + 0.035 * (1 - out), out * 0.13 * Math.sin(t)];
    const reach = 0.09 + random() * 0.09;
    const q = t + (random() - 0.5) * 1.1;
    a.add(bothSides(["#2f5128", "#3f6431", "#274423"][i % 3]!), blade(at, [at[0] + reach * Math.cos(q), at[1] + (random() - 0.62) * 0.09, at[2] + reach * 0.75 * Math.sin(q)], 0.02 + random() * 0.02, 0.006, 3));
  }
  const kinds: [Bloom, string][] = [["rose", "#f3eee2"], ["lily", "#f6f2ea"], ["carnation", "#dba3ab"], ["rose", "#c9828d"], ["carnation", "#f1e9dc"], ["lily", "#f3ebe4"], ["rose", "#efe6d6"]];
  for (let i = 0; i < 62; i++) {
    const [t, out] = [i * 2.39996, Math.sqrt((i + 0.4) / 62)];
    const [kind, color] = kinds[i % kinds.length]!;
    bloom(a, kind, [out * 0.4 * Math.cos(t), 0.556 + 0.075 * (1 - out ** 2) + random() * 0.012, out * 0.14 * Math.sin(t)], color, random);
  }
  return a.build("casket");
}
export type Lowering = ReturnType<typeof lowering>;
