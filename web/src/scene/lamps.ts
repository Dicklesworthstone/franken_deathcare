/**
 * Light from more lamps than a renderer can carry one by one. For each spot on the ground a map holds
 * how much light arrives there, its colour, and the place it mostly comes from; every material then
 * lights itself from that place by the inverse square law, whatever its height and slant. A hundred
 * lamps cost two texture reads.
 */
import * as THREE from "three";
import type { V3 } from "./kit";

export interface Lamp {
  at: V3;
  /** Candela of each colour. */
  light: V3;
  /** A lamp on a wall lights only the side this points to: a direction along the ground. */
  face?: [x: number, z: number];
}
/** A lit room: the ceiling lights only what is inside these walls. */
export interface Room {
  low: V3;
  high: V3;
  light: V3;
}
/** Things that stand in the light: a building's walls, or the crown of a tree, which lets some through. */
export interface Block {
  low: [x: number, z: number];
  high: [x: number, z: number];
  top: number;
}
export interface Crown {
  at: V3;
  radius: number;
  /** Share of the light lost over a metre of leaves. */
  thick: number;
}
/** Share of a lamp's light that gets from `a` to `b`. */
function reaches(a: V3, b: V3, blocks: Block[], crowns: Crown[]) {
  const [dx, dy, dz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  for (const w of blocks) {
    let [from, to] = [0, 1];
    for (const [p, d, lo, hi] of [[a[0], dx, w.low[0], w.high[0]], [a[2], dz, w.low[1], w.high[1]], [a[1], dy, -1, w.top]] as const) {
      if (Math.abs(d) < 1e-9) {
        if (p < lo || p > hi) from = 2;
        continue;
      }
      const [s, t] = [(lo - p) / d, (hi - p) / d];
      from = Math.max(from, Math.min(s, t));
      to = Math.min(to, Math.max(s, t));
    }
    if (from < to) return 0;
  }
  let share = 1;
  const long = Math.hypot(dx, dy, dz);
  for (const c of crowns) {
    const [ex, ey, ez] = [c.at[0] - a[0], c.at[1] - a[1], c.at[2] - a[2]];
    const along = (ex * dx + ey * dy + ez * dz) / long;
    const off = ex * ex + ey * ey + ez * ez - along * along;
    const inside = c.radius * c.radius - off;
    if (inside <= 0) continue;
    const half = Math.sqrt(inside);
    const through = Math.min(long, along + half) - Math.max(0, along - half);
    if (through > 0) share *= Math.exp(-c.thick * through);
  }
  return share;
}
/** Where on the ground the map is measured, and the least distance to a lamp that counts, squared. */
const LEVEL = 1;
const SOFT = 0.35;
/** How each material was before any lamps lit it: a page may build several towns from the same materials. */
const untouched = new WeakMap<THREE.Material, { before: THREE.Material["onBeforeCompile"]; key: () => string }>();
let fields = 0;

export function lampField(box: [x0: number, z0: number, x1: number, z1: number], lamps: Lamp[], rooms: Room[], blocks: Block[], crowns: Crown[], texel = 0.8) {
  const [x0, z0, x1, z1] = box;
  const [w, h] = [Math.ceil((x1 - x0) / texel), Math.ceil((z1 - z0) / texel)];
  // Light and weighted place, then the weight.
  const [light, place, weight] = [new Float32Array(w * h * 3), new Float32Array(w * h * 3), new Float32Array(w * h)];
  for (const lamp of lamps) {
    const [lx, ly, lz] = lamp.at;
    const strong = Math.max(...lamp.light);
    // Beyond this it adds less than a hundredth.
    const reach = Math.sqrt(strong / 0.01);
    const range = (from: number, at: number, n: number) => [Math.max(0, Math.floor((at - reach - from) / texel)), Math.min(n - 1, Math.ceil((at + reach - from) / texel))] as const;
    // Only what is near enough to stand between.
    const near = Math.min(reach, 40);
    const walls = blocks.filter((b) => Math.hypot(Math.max(b.low[0] - lx, 0, lx - b.high[0]), Math.max(b.low[1] - lz, 0, lz - b.high[1])) < near && !(lx > b.low[0] && lx < b.high[0] && lz > b.low[1] && lz < b.high[1]));
    const leaves = crowns.filter((c) => Math.hypot(c.at[0] - lx, c.at[2] - lz) < near);
    const [[i0, i1], [k0, k1]] = [range(x0, lx, w), range(z0, lz, h)];
    for (let k = k0; k <= k1; k++)
      for (let i = i0; i <= i1; i++) {
        const [x, z] = [x0 + (i + 0.5) * texel, z0 + (k + 0.5) * texel];
        const [dx, dy, dz] = [lx - x, ly - LEVEL, lz - z];
        const d = dx * dx + dy * dy + dz * dz + SOFT;
        let open = 1;
        if (lamp.face) open = THREE.MathUtils.smoothstep(-(dx * lamp.face[0] + dz * lamp.face[1]), -0.5, 0.6);
        // Fades out at its reach instead of stopping there.
        open *= Math.max(0, 1 - d / (reach * reach)) ** 2;
        if (open <= 0) continue;
        if ((strong * open) / d > 0.02) {
          // Over a building the map serves its roof.
          const under = blocks.find((b) => x > b.low[0] && x < b.high[0] && z > b.low[1] && z < b.high[1]);
          open *= reaches(lamp.at, [x, under ? under.top + 0.4 : 0.2, z], walls, leaves);
          if (open <= 0) continue;
        }
        const at = k * w + i;
        for (let c = 0; c < 3; c++) light[at * 3 + c]! += (lamp.light[c]! * open) / d;
        // The nearest lamp decides where the light seems to come from.
        const much = ((strong * open) / d) ** 1.5;
        weight[at]! += much;
        for (let c = 0; c < 3; c++) place[at * 3 + c]! += lamp.at[c]! * much;
      }
  }
  const [a, b] = [new Uint16Array(w * h * 4), new Uint16Array(w * h * 4)];
  const half = THREE.DataUtils.toHalfFloat;
  for (let i = 0; i < w * h; i++) {
    for (let c = 0; c < 3; c++) {
      a[i * 4 + c] = half(Math.min(6e4, light[i * 3 + c]!));
      b[i * 4 + c] = half(weight[i]! > 0 ? place[i * 3 + c]! / weight[i]! : c === 1 ? 6 : c ? z0 + (Math.floor(i / w) + 0.5) * texel : x0 + ((i % w) + 0.5) * texel);
    }
    a[i * 4 + 3] = b[i * 4 + 3] = half(1);
  }
  const map = (data: Uint16Array) => {
    const t = new THREE.DataTexture(data as Uint16Array<ArrayBuffer>, w, h, THREE.RGBAFormat, THREE.HalfFloatType);
    t.minFilter = t.magFilter = THREE.LinearFilter;
    t.needsUpdate = true;
    return t;
  };
  const uniforms = {
    lampLight: { value: map(a) },
    lampPlace: { value: map(b) },
    lampBox: { value: new THREE.Vector4(x0, z0, 1 / (w * texel), 1 / (h * texel)) },
    lampPower: { value: 1 },
    lampRoomLow: { value: rooms.map((r) => new THREE.Vector3(...r.low)) },
    lampRoomHigh: { value: rooms.map((r) => new THREE.Vector3(...r.high)) },
    lampRoomLight: { value: rooms.map((r) => new THREE.Vector3(...r.light)) },
  };

  const done = new Set<THREE.Material>();
  const own = ++fields;
  const swap = (from: string, find: string, put: string) => {
    if (!from.includes(find)) throw Error(`three.js no longer has "${find}"`);
    return from.replace(find, put);
  };
  function wire(m: THREE.Material) {
    if (done.has(m) || !(m instanceof THREE.MeshStandardMaterial)) return;
    done.add(m);
    let was = untouched.get(m);
    if (!was) untouched.set(m, (was = { before: m.onBeforeCompile, key: m.customProgramCacheKey.bind(m) }));
    const { before, key } = was;
    m.onBeforeCompile = (s, renderer) => {
      before.call(m, s, renderer);
      Object.assign(s.uniforms, uniforms);
      s.vertexShader = swap(swap(s.vertexShader, "#include <common>", "#include <common>\nvarying vec3 lampSpot;"), "#include <project_vertex>", `#include <project_vertex>
  vec4 lampWorld = vec4(transformed, 1.0);
#ifdef USE_INSTANCING
  lampWorld = instanceMatrix * lampWorld;
#endif
  lampSpot = (modelMatrix * lampWorld).xyz;`);
      s.fragmentShader = swap(swap(s.fragmentShader, "#include <common>", `#include <common>\nvarying vec3 lampSpot;\nuniform sampler2D lampLight, lampPlace;\nuniform vec4 lampBox;\nuniform float lampPower;\nuniform vec3 lampRoomLow[${rooms.length}], lampRoomHigh[${rooms.length}], lampRoomLight[${rooms.length}];`), "#include <lights_fragment_begin>", `#include <lights_fragment_begin>
  bool lampIndoors = false;
  for (int i = 0; i < ${rooms.length}; i++) {
    if (any(lessThan(lampSpot, lampRoomLow[i])) || any(greaterThan(lampSpot, lampRoomHigh[i]))) continue;
    lampIndoors = true;
    // The nearest of the ceiling lights is never far off; walls take theirs from the middle of the room.
    vec3 lampMiddle = 0.5 * (lampRoomLow[i] + lampRoomHigh[i]);
    vec3 lampWay = vec3(clamp(lampMiddle.x - lampSpot.x, -1.4, 1.4), lampRoomHigh[i].y - lampSpot.y, clamp(lampMiddle.z - lampSpot.z, -1.4, 1.4));
    IncidentLight lampRay;
    lampRay.color = lampRoomLight[i] * 7.0 / (dot(lampWay, lampWay) + 2.0);
    lampRay.direction = normalize((viewMatrix * vec4(lampWay, 0.0)).xyz);
    lampRay.visible = true;
    RE_Direct(lampRay, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight);
    reflectedLight.indirectDiffuse += lampRoomLight[i] * 0.9 * BRDF_Lambert(material.diffuseColor);
  }
  if (!lampIndoors) {
    vec2 lampAt = (lampSpot.xz - lampBox.xy) * lampBox.zw;
    vec2 lampEdge = smoothstep(vec2(0.0), vec2(0.03), lampAt) * smoothstep(vec2(0.0), vec2(0.03), 1.0 - lampAt);
    if (lampPower > 0.0 && lampEdge.x * lampEdge.y > 0.0) {
      vec3 lampFrom = texture2D(lampPlace, lampAt).xyz;
      vec3 lampWay = lampFrom - lampSpot;
      vec3 lampThere = lampFrom - vec3(lampSpot.x, ${LEVEL.toFixed(1)}, lampSpot.z);
      float lampFall = (dot(lampThere, lampThere) + ${SOFT}) / (dot(lampWay, lampWay) + ${SOFT});
      IncidentLight lampRay;
      // Lamp heads throw their light down: little of it goes level, and hardly any up.
      float lampUnder = mix(0.1, 1.0, smoothstep(-0.05, 0.4, normalize(lampWay).y));
      lampRay.color = texture2D(lampLight, lampAt).rgb * min(lampFall, 3.0) * lampUnder * lampPower * lampEdge.x * lampEdge.y;
      lampRay.direction = normalize((viewMatrix * vec4(lampWay, 0.0)).xyz);
      lampRay.visible = true;
      RE_Direct(lampRay, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight);
      // What the ground and walls nearby send back.
      reflectedLight.indirectDiffuse += lampRay.color * 0.1 * BRDF_Lambert(material.diffuseColor);
    }
  }`);
    };
    m.customProgramCacheKey = () => `${key()}+lamps${own}`;
    m.needsUpdate = true;
  }
  return {
    size: [w, h] as [number, number],
    /** Lets everything under `root` be lit by the lamps. */
    light(root: THREE.Object3D) {
      root.traverse((o) => {
        const m = (o as THREE.Mesh).material as THREE.Material | THREE.Material[] | undefined;
        if (m) for (const x of Array.isArray(m) ? m : [m]) wire(x);
      });
    },
    power: (v: number) => (uniforms.lampPower.value = v),
    dispose() {
      uniforms.lampLight.value.dispose();
      uniforms.lampPlace.value.dispose();
    },
  };
}
