/** Mechanical parts more than one machine uses: chain, bearings, a motor, displays, heat glow. */
import * as THREE from "three";
import { Assembly, bolt, box, coil, joined, mapped, placed, ring, rod, rounded, shaded, slab, TAU, turned, type V3 } from "../kit";
import { stuff } from "../stuff";

/** Turns that lay a part built along y along another axis. */
export const lie: Record<"x" | "z", V3> = { x: [0, 0, -Math.PI / 2], z: [Math.PI / 2, 0, 0] };

/** What a black body at `t` kelvin gives off in the display's three colours, 1 in red at 1144 K. */
export function blackbody(t: number, into = new THREE.Color()) {
  const planck = (nm: number, k: number) => (nm / 610) ** -5 / (Math.exp(1.438_777e7 / (nm * k)) - 1);
  const one = planck(610, 1144);
  return into.setRGB(planck(610, t) / one, planck(550, t) / one, planck(465, t) / one);
}

/** A mesh that moves on its own, from one material and one shape. */
export function solid(material: THREE.Material, g: THREE.BufferGeometry) {
  const m = new THREE.Mesh(g, material);
  m.castShadow = m.receiveShadow = true;
  return m;
}

/* ---------- Roller chain ---------- */
/** One side plate of a link: two eyes joined by a waist, `pitch` long from x = 0. */
function plate(pitch: number, high: number, thick: number) {
  const r = high / 2;
  const list: THREE.Vector2[] = [];
  const eye = (x: number, from: number, to: number) => {
    for (let i = 0; i <= 5; i++) {
      const a = from + ((to - from) * i) / 5;
      list.push(new THREE.Vector2(x + r * Math.cos(a), r * Math.sin(a)));
    }
  };
  eye(0, 1.05, TAU - 1.05);
  list.push(new THREE.Vector2(pitch / 2, -r * 0.7));
  eye(pitch, Math.PI + 1.05, 3 * Math.PI - 1.05);
  list.push(new THREE.Vector2(pitch / 2, r * 0.7));
  return slab(new THREE.Shape(list), thick, thick * 0.12);
}
/**
 * A roller chain in the x, y plane with its pins along z. The proportions are those of ANSI roller
 * chain. `lay` puts pin after pin where the machine has them.
 */
export function rollerChain(pins: number, pitch: number, roller: number) {
  const inner = pitch * 0.66;
  const thick = pitch * 0.125;
  const high = pitch * 0.92;
  const both = (z: number, h: number) => joined([-z, z].map((at) => plate(pitch, h, thick).translate(0, 0, at)));
  const steel = stuff.machined("#b9bcc0");
  const dark = stuff.machined("#8d9196");
  const make = (g: THREE.BufferGeometry, m: THREE.Material, n: number) => {
    const mesh = new THREE.InstancedMesh(g, m, n);
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.frustumCulled = false;
    return mesh;
  };
  const rollers = make(joined([rod(roller / 2, inner, 14, 0.0004), rod(pitch * 0.156, inner + 4.6 * thick, 8, 0.0004)]).rotateX(Math.PI / 2), steel, pins);
  const inside = make(both(inner / 2 + thick / 2, high), dark, Math.ceil((pins - 1) / 2));
  const outside = make(both(inner / 2 + thick * 1.6, high * 0.88), steel, Math.floor((pins - 1) / 2));
  const group = new THREE.Group();
  group.add(rollers, inside, outside);
  const m = new THREE.Matrix4();
  return {
    group,
    /** `at` gives pin i as [x, y]. */
    lay(at: (i: number) => [number, number]) {
      let [x, y] = at(0);
      for (let i = 0; i < pins; i++) {
        rollers.setMatrixAt(i, m.makeTranslation(x, y, 0));
        if (i === pins - 1) break;
        const [nx, ny] = at(i + 1);
        m.makeRotationZ(Math.atan2(ny - y, nx - x)).setPosition(x, y, 0);
        (i % 2 ? outside : inside).setMatrixAt(i >> 1, m);
        [x, y] = [nx, ny];
      }
      for (const mesh of [rollers, inside, outside]) mesh.instanceMatrix.needsUpdate = true;
    },
  };
}

/* ---------- Bearings ---------- */
/** A pillow block for a shaft along z. The shaft's centre is the origin and the foot is at `-high`. */
export function pillowBlock(a: Assembly, at: V3, bore: number, high: number, turn: V3 = [0, 0, 0], cast = stuff.cast("#4d5a63")) {
  const wide = bore * 2.1;
  const s = new THREE.Shape();
  const r = bore * 2.05;
  s.moveTo(-bore * 4.4, -high).lineTo(bore * 4.4, -high).lineTo(bore * 4.4, -high + bore * 0.8).lineTo(r * 1.15, -high + bore * 1.1);
  s.absarc(0, 0, r, -0.5, Math.PI + 0.5, false);
  s.lineTo(-r * 1.15, -high + bore * 1.1).lineTo(-bore * 4.4, -high + bore * 0.8).closePath();
  const put = (m: THREE.Material, g: THREE.BufferGeometry, p: V3 = [0, 0, 0], t: V3 = [0, 0, 0]) => a.add(m, placed(g, p, t), at, turn);
  put(cast, slab(s, wide, bore * 0.12, 20));
  put(stuff.machined(), slab(ring(bore * 1.55, bore * 0.98), wide * 1.18, bore * 0.08, 28));
  put(stuff.machined("#cfd2d6"), slab(ring(bore * 1.3, bore * 0.98), wide * 1.5, bore * 0.06, 24));
  for (const x of [-1, 1]) put(stuff.galvanized(), bolt(bore * 0.62), [x * bore * 3.3, -high + bore * 0.8, 0]);
  // Grease nipple.
  put(stuff.chrome(), rod(bore * 0.13, bore * 0.6, 8), [0, r + bore * 0.2, 0]);
}
/** A round flanged bearing on a plate that faces +z; the shaft runs along z. */
export function flangeBearing(a: Assembly, at: V3, bore: number, turn: V3 = [0, 0, 0], cast = stuff.cast("#4d5a63")) {
  const put = (m: THREE.Material, g: THREE.BufferGeometry, p: V3 = [0, 0, 0], t: V3 = [0, 0, 0]) => a.add(m, placed(g, p, t), at, turn);
  put(cast, slab(ring(bore * 2.3, bore * 1.35), bore * 0.5, bore * 0.1, 28), [0, 0, bore * 0.25]);
  put(cast, slab(ring(bore * 1.7, bore * 1.3), bore * 1.1, bore * 0.12, 28), [0, 0, bore * 0.5]);
  put(stuff.machined(), slab(ring(bore * 1.3, bore * 0.98), bore * 1.25, bore * 0.05, 28), [0, 0, bore * 0.5]);
  for (let i = 0; i < 3; i++) {
    const t = (i / 3) * TAU + 0.5;
    put(stuff.galvanized(), bolt(bore * 0.36), [Math.cos(t) * bore * 2, Math.sin(t) * bore * 2, bore * 0.5], [Math.PI / 2, 0, 0]);
  }
}

/* ---------- Motor ---------- */
/**
 * A foot-mounted induction motor along z: ribbed frame, end bells, terminal box, fan cowl. The
 * drive end is at z = 0 and the body runs toward -z. Its shaft centre is the origin.
 */
export function motorBody(a: Assembly, at: V3, r: number, length: number, turn: V3 = [0, 0, 0], color = "#3f5f73") {
  const paint = stuff.cast(color);
  const put = (m: THREE.Material, g: THREE.BufferGeometry, p: V3 = [0, 0, 0], t: V3 = [0, 0, 0]) => a.add(m, placed(g, p, t), at, turn);
  const fins: THREE.Vector2[] = [];
  const n = 40;
  for (let i = 0; i < n; i++)
    for (const [d, rr] of [[0, 0.84], [0.3, 0.84], [0.34, 1], [0.62, 1], [0.66, 0.84]] as const) {
      const t = ((i + d) * TAU) / n;
      fins.push(new THREE.Vector2(rr * r * Math.cos(t), rr * r * Math.sin(t)));
    }
  put(paint, slab(new THREE.Shape(fins), length * 0.62, r * 0.012), [0, 0, -length * 0.46]);
  put(paint, turned([[r * 0.24, 0], [r * 0.42, 0], [r * 0.46, r * 0.08], [r * 0.9, r * 0.2], [r * 0.98, r * 0.3], [r * 0.98, length * 0.17]], 40), [0, 0, 0], [-Math.PI / 2, 0, 0]);
  put(paint, turned([[r * 0.98, 0], [r * 0.98, length * 0.2], [r * 0.9, length * 0.235], [r * 0.3, length * 0.24]], 40), [0, 0, -length * 0.76], [-Math.PI / 2, 0, 0]);
  for (let i = 0; i < 4; i++) {
    const t = (i / 4) * TAU + TAU / 8;
    put(stuff.galvanized(), bolt(r * 0.09), [Math.cos(t) * r * 0.84, Math.sin(t) * r * 0.84, -r * 0.17], [Math.PI / 2, 0, 0]);
  }
  put(paint, box(r * 0.95, r * 0.55, length * 0.3, r * 0.05), [r * 0.15, r * 1.12, -length * 0.42]);
  put(stuff.galvanized(), rod(r * 0.14, r * 0.3, 12), [r * 0.72, r * 1.12, -length * 0.42], lie.x);
  for (const x of [-1, 1]) put(paint, box(r * 0.45, r * 0.16, length * 0.5, r * 0.03), [x * r * 0.82, -r * 1.02, -length * 0.44]);
  for (const x of [-1, 1]) for (const z of [0.25, 0.63]) put(stuff.galvanized(), bolt(r * 0.1), [x * r * 0.9, -r * 0.94, -length * z]);
}

/* ---------- Small things ---------- */
/** A spring that is drawn at whatever length the machine has it. */
export function spring(r: number, wire: number, turns: number, free: number, material = stuff.machined("#9aa0a6")) {
  const mesh = solid(material, joined([coil(r, wire, turns, free, 7)]));
  return { mesh, press: (length: number) => mesh.scale.set(1, length / free, 1) };
}
/** A blank etched nameplate, riveted on. */
export function nameplate(a: Assembly, at: V3, w: number, h: number, turn: V3 = [0, 0, 0]) {
  a.add(stuff.stainless(), slab(rounded(w, h, h * 0.08), 0.0016, 0.0003), at, turn);
  for (const [x, y] of [[-1, -1], [1, -1], [-1, 1], [1, 1]] as const) a.add(stuff.chrome(), placed(rod(h * 0.035, 0.004, 8), [x * w * 0.45, y * h * 0.4, 0.001], lie.z), at, turn);
}
/** An open box seen from inside: five faces, the front (+z, at z = 0) left out. */
export function cavity(w: number, h: number, d: number) {
  const g = new THREE.BoxGeometry(w, h, d).toNonIndexed();
  const p = g.getAttribute("position") as THREE.BufferAttribute;
  const keep: number[] = [];
  for (let i = 0; i < p.count; i += 3) {
    if ([0, 1, 2].every((k) => p.getZ(i + k) > d / 2 - 1e-6)) continue;
    // The other way round, so that the faces look inward.
    for (const k of [0, 2, 1]) keep.push(p.getX(i + k), p.getY(i + k), p.getZ(i + k) - d / 2);
  }
  const out = new THREE.BufferGeometry();
  out.setAttribute("position", new THREE.Float32BufferAttribute(keep, 3));
  return mapped(shaded(out, 0.3));
}

/** A canvas in a page or in a worker. */
export function sheetOf(w: number, h: number): { canvas: OffscreenCanvas | HTMLCanvasElement; pen: CanvasRenderingContext2D } {
  const canvas = typeof OffscreenCanvas === "undefined" ? Object.assign(document.createElement("canvas"), { width: w, height: h }) : new OffscreenCanvas(w, h);
  return { canvas, pen: canvas.getContext("2d") as CanvasRenderingContext2D };
}
/** A lit panel that shows words and numbers. `say` draws only when what it shows has changed. */
export class Display {
  readonly material: THREE.MeshStandardMaterial;
  private readonly sheet: ReturnType<typeof sheetOf>;
  private readonly map: THREE.CanvasTexture;
  private shown = "";
  constructor(private readonly w: number, private readonly h: number, glow = 1.1) {
    this.sheet = sheetOf(w, h);
    this.map = new THREE.CanvasTexture(this.sheet.canvas as HTMLCanvasElement);
    this.map.colorSpace = THREE.SRGBColorSpace;
    this.map.anisotropy = 8;
    this.material = new THREE.MeshStandardMaterial({ color: 0x050607, emissive: 0xffffff, emissiveMap: this.map, emissiveIntensity: glow, roughness: 0.25 });
  }
  say(key: string, draw: (g: CanvasRenderingContext2D, w: number, h: number) => void) {
    if (key === this.shown) return;
    this.shown = key;
    const g = this.sheet.pen;
    g.fillStyle = "#070b0e";
    g.fillRect(0, 0, this.w, this.h);
    draw(g, this.w, this.h);
    this.map.needsUpdate = true;
  }
  dispose() {
    this.map.dispose();
    this.material.dispose();
  }
}
export const mono = (px: number, weight = 500) => `${weight} ${px}px ui-monospace, "SF Mono", Menlo, Consolas, monospace`;
export const sans = (px: number, weight = 600) => `${weight} ${px}px system-ui, -apple-system, "Segoe UI", sans-serif`;
/** A pilot lamp with its own material, so that it can be switched. */
export function pilot(color: THREE.ColorRepresentation, r = 0.011) {
  const material = new THREE.MeshStandardMaterial({ color: new THREE.Color(color).multiplyScalar(0.18), emissive: color, emissiveIntensity: 0, roughness: 0.25 });
  const mesh = new THREE.Mesh(turned([[r, 0], [r, r * 0.5], [r * 0.8, r * 0.95], [r * 0.4, r * 1.2], [0, r * 1.25]], 20), material);
  return { mesh, on: (power: number) => (material.emissiveIntensity = power) };
}
