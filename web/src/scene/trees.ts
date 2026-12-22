/**
 * Trees that look like their species: the skeletons of scene/growth.ts clothed in bark and in the
 * leaves of scene/leaves.ts, at three levels of detail cut from the same tree. How they move is
 * worked out in web/works/src/wind.rs.
 */
import * as THREE from "three";
import { mulberry } from "../model/random";
import { skeleton, species } from "./growth";
import { finish, TAU } from "./kit";
import { bark, sheet } from "./leaves";
import { clamp01 } from "./surfaces";

export interface Detail {
  /** Sides on a stem by its radius at the thick end, thickest first. Thinner stems are left out. */
  sides: [radius: number, sides: number][];
  /** Share of the twig sheets kept. The rest of the crown is made up by drawing them larger. */
  sprays: number;
  /** Folded sheets have four triangles, flat ones two. */
  folded: boolean;
}
export const details = {
  near: { sides: [[0.16, 16], [0.06, 9], [0.02, 6], [0.004, 3]], sprays: 1, folded: true },
  middle: { sides: [[0.16, 9], [0.06, 5], [0.018, 3]], sprays: 0.4, folded: false },
  far: { sides: [[0.16, 6], [0.05, 3]], sprays: 0.1, folded: false },
  distant: { sides: [[0.16, 4]], sprays: 0.05, folded: false },
} satisfies Record<string, Detail>;
export interface TreeShape {
  wood: THREE.BufferGeometry;
  leaves: THREE.BufferGeometry;
  height: number;
  /** Half the crown's width. */
  spread: number;
  sheets: number;
}

/** The meshes of one tree at each detail asked for. */
export function tree(kind: number, seed: number, wanted: Detail[]): TreeShape[] {
  const s = species[kind]!;
  const { stems, sprays } = skeleton(kind, seed);
  const box = new THREE.Box3().setFromPoints(sprays.map((x) => x.at));
  const middle = box.getCenter(new THREE.Vector3());
  const half = box.getSize(new THREE.Vector3()).multiplyScalar(0.5);
  const height = s.height;
  const [warm, cool] = [new THREE.Color(s.tint[0]), new THREE.Color(s.tint[1])];

  return wanted.map((detail) => {
    const random = mulberry(seed + 99);
    /* Wood */
    const [position, normal, uv, bend, index]: [number[], number[], number[], number[], number[]] = [[], [], [], [], []];
    const [u, v, d, n] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    for (const stem of stems) {
      const sides = detail.sides.find(([r]) => stem.radii[0]! >= r)?.[1];
      if (!sides) continue;
      const wrap = Math.max(1, Math.round((stem.radii[0]! * TAU) / 0.8));
      u.set(1, 0, 0);
      let along = 0;
      stem.points.forEach((p, i) => {
        const a = stem.points[Math.max(0, i - 1)]!;
        const b = stem.points[Math.min(stem.points.length - 1, i + 1)]!;
        d.subVectors(b, a).normalize();
        // Carry the frame along the stem without twisting it.
        u.addScaledVector(d, -u.dot(d));
        if (u.lengthSq() < 1e-6) u.set(0, 0, 1).addScaledVector(d, -d.z);
        u.normalize();
        v.crossVectors(d, u);
        if (i) along += p.distanceTo(stem.points[i - 1]!);
        const first = position.length / 3;
        for (let k = 0; k <= sides; k++) {
          const t = (k / sides) * TAU;
          n.copy(u).multiplyScalar(Math.cos(t)).addScaledVector(v, Math.sin(t));
          // Roots buttress the foot of the trunk.
          const root = stem.radii[0]! > 0.1 && p.y < height * 0.06 ? 1 + 0.15 * s.flare * Math.cos(t * 5 + seed) * (1 - p.y / (height * 0.06)) : 1;
          const r = stem.radii[i]! * root;
          position.push(p.x + n.x * r, p.y + n.y * r, p.z + n.z * r);
          normal.push(n.x, n.y, n.z);
          uv.push((k / sides) * wrap * 0.8, along);
          bend.push(stem.reach[i]!, stem.phase, 0);
          if (i && k < sides) {
            const o = first + k;
            index.push(o - sides - 1, o - sides, o, o - sides, o + 1, o);
          }
        }
      });
    }
    const wood = new THREE.BufferGeometry();
    wood.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
    wood.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
    wood.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
    wood.setAttribute("bend", new THREE.Float32BufferAttribute(bend, 3));
    wood.setIndex(index);

    /* Leaves */
    const kept = sprays.filter((x) => x.order < detail.sprays);
    const grown = detail.sprays < 1 ? Math.min(2.5, detail.sprays ** -0.5 * 0.86) : 1;
    const each = detail.folded ? 6 : 4;
    const array = (k: number) => new Float32Array(kept.length * each * k);
    const [lp, ln, lu, lc, lb] = [array(3), array(3), array(2), array(3), array(3)];
    const li: number[] = [];
    const colour = new THREE.Color();
    const w = new THREE.Vector3();
    kept.forEach((x, i) => {
      const size = x.size * grown;
      const fold = s.leaves.fold * size * 0.3;
      const cell = Math.floor(random() * 4);
      const [cu, cv] = [(cell % 2) / 2, Math.floor(cell / 2) / 2];
      const corners: [number, number, number, number, number][] = detail.folded
        ? [[-0.5, 0, -fold, 0, 0], [0, 0, 0, 0.5, 0], [0.5, 0, -fold, 1, 0], [-0.5, 1, -fold, 0, 1], [0, 1, 0, 0.5, 1], [0.5, 1, -fold, 1, 1]]
        : [[-0.5, 0, 0, 0, 0], [0.5, 0, 0, 1, 0], [-0.5, 1, 0, 0, 1], [0.5, 1, 0, 1, 1]];
      // Light reaches the outside of the crown first, and the upper side of each clump.
      n.copy(x.at).sub(middle);
      const deep = clamp01(Math.hypot(n.x / (half.x + 0.1), n.y / (half.y + 0.1), n.z / (half.z + 0.1)));
      u.copy(x.at).sub(x.clump);
      const above = clamp01(0.5 + u.y / 2.4);
      const open = (0.42 + 0.58 * deep ** 1.6) * (0.62 + 0.38 * above) * (0.86 + 0.28 * random());
      colour.copy(warm).lerp(cool, random() ** 1.7).multiplyScalar(open);
      n.set(n.x / half.x, (n.y / half.y) * 0.7 + 0.25, n.z / half.z).normalize();
      if (u.lengthSq() > 0.01) n.addScaledVector(u.normalize(), 1.15).normalize();
      corners.forEach(([a, b, z, tu, tv], k) => {
        const o = i * each + k;
        w.set(a * size, b * size - 0.02, z).applyQuaternion(x.turn);
        d.copy(w).normalize();
        w.add(x.at);
        if (w.y < 0.03) w.y = 0.03;
        lp.set([w.x, w.y, w.z], o * 3);
        v.copy(n).addScaledVector(d, 0.4).normalize();
        ln.set([v.x, v.y, v.z], o * 3);
        lu.set([cu + (0.004 + tu * 0.992) / 2, cv + (0.004 + tv * 0.992) / 2], o * 2);
        lc.set([colour.r, colour.g, colour.b], o * 3);
        lb.set([x.reach, x.phase, b], o * 3);
      });
      const o = i * each;
      if (detail.folded) li.push(o, o + 1, o + 4, o, o + 4, o + 3, o + 1, o + 2, o + 5, o + 1, o + 5, o + 4);
      else li.push(o, o + 1, o + 3, o, o + 3, o + 2);
    });
    const leaves = new THREE.BufferGeometry();
    leaves.setAttribute("position", new THREE.BufferAttribute(lp, 3));
    leaves.setAttribute("normal", new THREE.BufferAttribute(ln, 3));
    leaves.setAttribute("uv", new THREE.BufferAttribute(lu, 2));
    leaves.setAttribute("color", new THREE.BufferAttribute(lc, 3));
    leaves.setAttribute("bend", new THREE.BufferAttribute(lb, 3));
    leaves.setIndex(li);
    return { wood, leaves, height, spread: Math.max(half.x, half.z) + s.leaves.size * 0.4, sheets: kept.length };
  });
}

/* ---------- Materials that move with the wind ---------- */
/** How long the wind has blown, in seconds. Every tree's limbs and leaves keep time by it. */
export const blowing = { value: 0 };
const bending = (height: number, shape: number[]) => {
  // The first sway as a power of height, fitted at half height to the beam's own shape.
  const power = Math.log(Math.max(0.02, shape[2] ?? 0.34)) / Math.log(0.5);
  return { treeTall: { value: height }, treeCurve: { value: THREE.MathUtils.clamp(power, 1.05, 3) }, windTime: blowing };
};
const moveGlsl = /* glsl */ `
attribute vec3 bend;
attribute vec4 wind;
uniform float treeTall;
uniform float treeCurve;
uniform float windTime;
vec3 swayed(vec3 p) {
  float up = clamp(p.y / treeTall, 0.0, 1.0);
  // The trunk leans as the beam does; its top comes down as it goes over.
  vec2 lean = wind.xy * pow(up, treeCurve);
  p.xz += lean;
  p.y -= dot(lean, lean) / max(p.y * 2.0, 1.0);
  // Limbs give along the wind in proportion to their reach squared, each a little out of step.
  float give = bend.x * bend.x * 0.0016;
  vec2 along = normalize(vec2(1.0, 0.12));
  p.xz += along * give * (wind.z - 1.0 + 0.35 * sin(windTime * 2.1 + bend.y));
  p.y += give * 0.7 * sin(windTime * 1.7 + bend.y * 1.7) * min(wind.w * 0.12, 1.5);
  // Leaves flutter with the gust they stand in.
  float flutter = bend.z * min(wind.w, 14.0) * 0.0042;
  p += flutter * vec3(sin(windTime * 7.3 + bend.y * 5.0), cos(windTime * 6.1 + bend.y * 7.0), sin(windTime * 8.7 + bend.y * 3.0));
  return p;
}`;
const swap = (where: string, from: string, to: string) => {
  if (!where.includes(from)) throw Error(`three.js has changed: ${from.slice(0, 60)}`);
  return where.replace(from, to);
};
function moving<M extends THREE.Material>(m: M, uniforms: ReturnType<typeof bending>, name: string): M {
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, uniforms);
    s.vertexShader = swap(
      swap(s.vertexShader, "#include <common>", `#include <common>\n${moveGlsl}`),
      "#include <begin_vertex>",
      // The wind blows along the ground's own x, so undo how each tree was turned.
      `#include <begin_vertex>
  mat3 treeTurn = mat3(instanceMatrix);
  float treeSize = length(treeTurn[1]);
  transformed = transpose(treeTurn) * swayed(treeTurn * transformed / treeSize) / treeSize;`,
    );
    if (name !== "leaf") return;
    // Leaves pass some of the light that falls on their far side, and shine little.
    const lit = swap(
      THREE.ShaderChunk.lights_physical_pars_fragment,
      "reflectedLight.directDiffuse += irradiance * BRDF_Lambert( material.diffuseColor );",
      "reflectedLight.directDiffuse += (irradiance * 0.85 + (0.1 + 0.42 * saturate(-dot(geometryNormal, directLight.direction)) * vec3(1.05, 1.0, 0.45)) * directLight.color) * BRDF_Lambert(material.diffuseColor);",
    );
    s.fragmentShader = swap(s.fragmentShader, "#include <lights_physical_pars_fragment>", lit);
    s.fragmentShader = swap(s.fragmentShader, "#include <lights_physical_fragment>", "#include <lights_physical_fragment>\nmaterial.specularColor *= 0.3;");
    s.fragmentShader = swap(s.fragmentShader, "#include <normal_fragment_begin>", swap(THREE.ShaderChunk.normal_fragment_begin, "float faceDirection = gl_FrontFacing ? 1.0 : - 1.0;", "float faceDirection = 1.0;"));
  };
  m.customProgramCacheKey = () => name;
  return m;
}
const sheets = new Map<number, THREE.DataTexture>();
export function treeMaterials(kind: number, height: number, shape: number[], late = false) {
  const uniforms = bending(height, shape);
  const key = kind + (late ? 100 : 0);
  let map = sheets.get(key);
  if (!map) sheets.set(key, (map = sheet(kind, late)));
  return {
    wood: moving(finish(bark(kind)), uniforms, "wood"),
    leaves: moving(new THREE.MeshStandardMaterial({ map, alphaTest: 0.5, side: THREE.DoubleSide, vertexColors: true, roughness: 0.7, metalness: 0 }), uniforms, "leaf"),
    shadow: moving(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, map, alphaTest: 0.5, side: THREE.DoubleSide }), uniforms, "leaf shadow"),
    barkShadow: moving(new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking }), uniforms, "wood shadow"),
  };
}

export interface Planting {
  shape: TreeShape;
  materials: ReturnType<typeof treeMaterials>;
  places: { x: number; y: number; z: number; turn: number; size: number }[];
}
/** Many copies of one tree. `wind` holds four numbers for each, as `blow` in scene/works.ts gives them. */
export function plant(p: Planting, shadows: boolean) {
  const group = new THREE.Group();
  const wind = new THREE.InstancedBufferAttribute(new Float32Array(p.places.length * 4), 4);
  wind.setUsage(THREE.DynamicDrawUsage);
  for (let i = 0; i < p.places.length; i++) wind.setXYZW(i, 0, 0, 1, 3);
  const matrix = new THREE.Matrix4();
  const make = (g: THREE.BufferGeometry, m: THREE.Material, shadow: THREE.Material) => {
    const own = g.clone();
    own.setAttribute("wind", wind);
    const mesh = new THREE.InstancedMesh(own, m, p.places.length);
    p.places.forEach((at, i) => mesh.setMatrixAt(i, matrix.compose(new THREE.Vector3(at.x, at.y, at.z), new THREE.Quaternion().setFromAxisAngle(THREE.Object3D.DEFAULT_UP, at.turn), new THREE.Vector3(at.size, at.size, at.size))));
    mesh.castShadow = shadows;
    mesh.receiveShadow = shadows;
    mesh.customDepthMaterial = shadow;
    mesh.computeBoundingSphere();
    group.add(mesh);
  };
  make(p.shape.wood, p.materials.wood, p.materials.barkShadow);
  make(p.shape.leaves, p.materials.leaves, p.materials.shadow);
  return { group, wind };
}
