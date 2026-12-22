/** Exhibits of scene/cemetery.ts for src/preview.ts. */
import * as THREE from "three";
import * as models from "../cemetery";
import type { Exhibit, Make } from "../gallery";
import { mapped, type V3 } from "../kit";
import { stuff } from "../stuff";
import type { View } from "../studio";

function triangles(root: THREE.Object3D) {
  let n = 0;
  root.traverse((o) => {
    const m = o as THREE.InstancedMesh;
    if (m.isMesh) n += ((m.geometry.index?.count ?? m.geometry.getAttribute("position").count) / 3) * (m.isInstancedMesh ? m.count : 1);
  });
  return Math.round(n);
}
const size = (o: THREE.Object3D) => {
  const s = new THREE.Box3().setFromObject(o).getSize(new THREE.Vector3());
  return `${s.x.toFixed(2)} x ${s.y.toFixed(2)} x ${s.z.toFixed(2)} m`;
};
/** Models side by side or where they are put, with a count for each. */
function stand(list: [string, THREE.Group, V3?, number?][], views: Record<string, View>, sun = 32): Exhibit {
  const root = new THREE.Group();
  for (const [, g, at = [0, 0, 0] as V3, turn = 0] of list) {
    g.position.set(...at);
    g.rotation.y = turn;
    root.add(g);
  }
  return { root, sun, views, report: () => list.map(([name, g]) => `${name}: ${triangles(g).toLocaleString("en-US")} triangles, ${size(g)}, ${g.children.length} meshes`).join("\n") };
}
/** The variants of one monument in a line, the first of them nearest for the close view. */
function family(kind: models.MonumentKind, gap: number, main: View, near: View): Make {
  return () => {
    const n = models.variants[kind];
    return stand(
      Array.from({ length: n }, (_, v) => [`${kind} ${v}`, models.monument(kind, v), [(v - (n - 1) / 2) * gap, 0, 0]]),
      { main, near, far: { from: [20, 3, 77], to: [0, 0.8, 0], fov: 9 } },
    );
  };
}
/** A view `d` metres from the point `to`, turned `round` degrees from +z, with the eye at height `eye`. */
const from = (to: V3, d: number, round: number, eye: number, fov = 40): View => {
  const q = (round * Math.PI) / 180;
  return { from: [to[0] + d * Math.sin(q), eye, to[2] + d * Math.cos(q)], to, fov };
};

function row(): Exhibit {
  const kinds: models.MonumentKind[] = [
    "serpentine", "marble", "companion", "slant", "urn", "serpentine", "cross", "bevel",
    "military", "obelisk", "serpentine", "flat", "celtic", "marble", "companion", "slant",
    "marble", "serpentine", "ledger", "celtic", "bevel", "military", "urn", "serpentine",
  ];
  const seen: Record<string, number> = {};
  const list: [string, THREE.Group, V3, number][] = kinds.map((kind, i) => {
    const v = (seen[kind] = (seen[kind] ?? -1) + 1);
    const [col, line] = [i % 8, Math.floor(i / 8)];
    return [`${i} ${kind}`, models.monument(kind, v), [(col - 3.5) * 1.95 + (line % 2) * 0.3, 0, -line * 3.1], Math.sin(i * 7.3) * 0.025];
  });
  list.push(["flowers", models.vaseFlowers(0), [(0 - 3.5) * 1.95 + 0.66, 0, 0.3], 0]);
  list.push(["flowers", models.vaseFlowers(1), [(5 - 3.5) * 1.95 + 0.6, 0, 0.3], 0]);
  const e = stand(list, { main: from([0, 0.6, -2.4], 13.5, 30, 2.5, 46), near: from([-5.2, 0.55, 0], 3.6, 28, 1.55, 46), far: from([0, 0.6, -3], 80, 25, 4, 11) });
  e.report = () => `24 monuments: ${triangles(e.root).toLocaleString("en-US")} triangles`;
  return e;
}

/** The grave needs ground with a hole in it, so this exhibit raises it above the gallery's lawn. */
function graveside(): Exhibit {
  const lift = 1.6;
  const { length: L, width: W } = models.grave;
  const e = stand([["graveside", models.graveside(), [0, lift, 0]]], {
    main: { from: [3.4, lift + 2.5, 3.6], to: [0, lift - 0.35, -0.45], fov: 40 },
    near: { from: [1.95, lift + 1.45, 1.35], to: [-0.1, lift - 0.45, -0.1], fov: 46 },
    behind: { from: [-3.2, lift + 1.9, -4.4], to: [0, lift, -0.9], fov: 40 },
  }, 36);
  const shape = new THREE.Shape().absarc(0, 0, 250, 0, Math.PI * 2) as THREE.Shape;
  shape.holes.push(new THREE.Path([new THREE.Vector2(-L / 2, -W / 2), new THREE.Vector2(-L / 2, W / 2), new THREE.Vector2(L / 2, W / 2), new THREE.Vector2(L / 2, -W / 2)]));
  const g = mapped(new THREE.ShapeGeometry(shape, 64).rotateX(-Math.PI / 2));
  // Keeps the gallery's framing and shadows on the grave, not on the far edge of the lawn.
  g.boundingBox = new THREE.Box3(new THREE.Vector3(-3.5, -0.02, -3), new THREE.Vector3(3.5, 0, 3));
  g.computeBoundingSphere();
  const lawn = new THREE.Mesh(g, stuff.turf());
  lawn.position.y = lift;
  lawn.receiveShadow = true;
  e.root.add(lawn);
  return e;
}

function fenceRun(): Exhibit {
  const run = models.fence([[-6, 1.5], [0, 0], [6, 0.6], [6.4, -5]]);
  const quatrefoil = models.fence([[-4, 0], [2, 0]], "quatrefoil");
  const long = models.fence([[0, 0], [120, 0]]);
  const e = stand([["fence", run], ["quatrefoil fence", quatrefoil, [0, 0, -3]]], { main: from([0.5, 0.8, 0], 8, 24, 1.7), near: from([0.1, 1.15, 0], 2.1, 30, 1.6, 42), quatrefoil: from([-1, 1.2, -3], 2.1, -20, 1.6, 42) });
  const report = e.report!;
  e.report = () => `${report()}\n120 m run: ${triangles(long).toLocaleString("en-US")} triangles`;
  return e;
}

const single = (name: string, make: () => THREE.Group, views: Record<string, View>, sun = 32): Make => () => stand([[name, make()]], views, sun);

export const shown: Record<string, Make> = {
  serpentine: family("serpentine", 1.45, from([0, 0.45, 0], 6.2, 24, 1.65, 38), from([-2.9, 0.5, 0], 1.9, 27, 1.35, 42)),
  companion: family("companion", 2, from([0, 0.45, 0], 6, 24, 1.65, 40), from([-2, 0.5, 0], 2.3, 24, 1.4, 42)),
  slant: family("slant", 1.15, from([0, 0.25, 0], 3.4, 28, 1.5, 40), from([-1.15, 0.24, 0], 1.6, 34, 1.15, 40)),
  flat: family("flat", 0.95, from([0, 0, 0], 2.5, 20, 1.6, 42), from([-0.95, 0, 0], 1.25, 20, 1.1, 40)),
  bevel: family("bevel", 0.95, from([0, 0.1, 0], 2.6, 22, 1.3, 40), from([-0.95, 0.1, 0], 1.3, 26, 0.9, 40)),
  marble: family("marble", 0.95, from([0, 0.4, 0], 4.4, 24, 1.55, 38), from([-1.42, 0.42, 0], 1.8, 22, 1.2, 40)),
  obelisk: family("obelisk", 2.6, from([0, 1.8, 0], 11.5, 22, 1.7, 36), from([-2.6, 0.9, 0], 3, 26, 1.6, 46)),
  celtic: family("celtic", 1.4, from([0, 1.05, 0], 6, 24, 1.65, 36), from([-1.4, 1.45, 0], 1.9, 24, 1.6, 40)),
  cross: family("cross", 1.45, from([0, 0.95, 0], 5.8, 24, 1.65, 38), from([-1.45, 0.8, 0], 2.6, 26, 1.5, 42)),
  ledger: family("ledger", 1.5, from([0, 0.1, 0], 4.6, 28, 2.1, 40), from([-1.5, 0.15, -0.3], 1.9, 16, 1.55, 42)),
  urn: family("urn", 1.5, from([0, 1, 0], 6, 24, 1.7, 36), from([-1.5, 1.3, 0], 2.2, 28, 1.75, 42)),
  military: family("military", 0.75, from([0, 0.3, 0], 3, 24, 1.4, 38), from([-0.75, 0.32, 0], 1.5, 18, 1, 36)),
  "cemetery-row": row,
  fence: fenceRun,
  gateway: single("gateway", () => models.gateway(3.2), { main: from([0, 2, 0], 9.5, 24, 1.7, 42), near: from([0.7, 1.5, 0], 2.9, 22, 1.65, 48), arch: from([0, 3.2, 0], 4.2, 12, 1.9, 42), pier: from([2.05, 2.6, 0], 3, 38, 2.1, 42) }),
  lantern: single("lantern", () => models.lantern(), { main: from([0, 1.9, 0], 7, 24, 1.7, 36), near: from([0, 3.2, 0], 1.9, 24, 2.7, 40), foot: from([0, 0.5, 0], 1.7, 30, 1.2, 40) }),
  mausoleum: single("mausoleum", () => models.mausoleum(), { main: from([0, 2, 0], 11.5, 30, 1.9, 40), near: from([0, 1.7, 1], 3.4, 16, 1.65, 52), back: from([0, 1.8, -2], 4.2, 160, 1.7, 46), top: from([0, 3.4, 0.6], 6, 34, 4.2, 40) }),
  columbarium: single("columbarium", () => models.columbarium(), { main: from([0, 0.9, 0], 7.4, 28, 1.7, 40), near: from([-0.9, 0.9, 0.3], 2.5, 24, 1.5, 46) }),
  graveside,
  tent: single("tent", () => models.tent(), { main: from([0, 1.4, 0], 9.5, 28, 1.7, 40), near: from([1.4, 2, 1.8], 3.2, 30, 1.6, 55), under: { from: [0.3, 1.55, 3.6], to: [-0.4, 2.3, -0.5], fov: 62 } }),
  chairs: single("chairs", () => models.chairs(), { main: from([0, 0.5, 0], 4.4, 28, 1.65, 40), near: from([-0.6, 0.55, 0.4], 1.9, 34, 1.35, 42), back: from([0, 0.5, -0.4], 3.6, 160, 1.6, 42) }),
  bench: () => stand([["teak bench", models.bench(0), [-1.1, 0, 0]], ["granite bench", models.bench(1), [1.1, 0, 0]]], { main: from([0, 0.45, 0], 4.4, 26, 1.6, 40), near: from([-1.3, 0.5, 0], 2, 36, 1.35, 42) }),
  flowers: () => stand([0, 1, 2, 3].map((v) => [`vaseFlowers ${v}`, models.vaseFlowers(v), [(v - 1.5) * 0.5, 0, 0]]), { main: from([0, 0.28, 0], 2.3, 14, 1.15, 40), near: from([-0.5, 0.38, 0], 1, 16, 0.95, 38) }),
  flagpole: single("flagpole", () => models.flagpole(), { main: from([0, 4.6, 0], 19, 14, 1.7, 30), near: from([0.7, 8.3, 0], 3.6, 12, 7.6, 40), foot: from([0, 0.9, 0], 2.4, 40, 1.5, 44) }),
};
