/**
 * Window glass with a room behind it. Each pane casts the eye's ray into a room four metres wide and
 * shades whatever wall, floor, ceiling or furniture it meets (Van Dongen, "Interior Mapping", 2008),
 * so the rooms shift behind the frames as the camera moves, and no two windows are alike.
 */
import * as THREE from "three";

let panes = 0;
/** Panes are numbered so that each has its own room. Building the same scene again gives the same rooms. */
export const recount = () => (panes = 0);
/**
 * A pane `w` by `h`, centred, facing +z. `sill` is the height of its lower edge above the floor inside.
 * `room` puts several panes on one room, `offset` being this pane's distance from the room's middle.
 */
export function pane(w: number, h: number, sill = 0.9, room?: number, offset = 0) {
  const g = new THREE.PlaneGeometry(w, h).toNonIndexed();
  const uv = g.getAttribute("uv") as THREE.BufferAttribute;
  const id = room ?? panes++ % 160;
  for (let i = 0; i < uv.count; i++) uv.setXY(i, id * 16 + 8 + offset + (uv.getX(i) - 0.5) * w, sill + uv.getY(i) * h);
  return g;
}
/** Gives a set of panes one room to share. */
export const roomNumber = () => panes++ % 160;

export type RoomKind = "home" | "office" | "ward" | "shop" | "dark";
const kinds: Record<RoomKind, { lit: number; light: [number, number, number]; walls: number; curtain: number; size: [number, number, number]; power: number }> = {
  // Share of rooms lit, colour of the light, how much the wall colour varies, share with drawn curtains, room size, brightness.
  home: { lit: 0.62, light: [1, 0.66, 0.36], walls: 1, curtain: 0.45, size: [4.2, 2.6, 4.4], power: 1.5 },
  office: { lit: 0.42, light: [0.95, 0.93, 0.86], walls: 0.25, curtain: 0.2, size: [5, 2.9, 5.5], power: 1 },
  ward: { lit: 0.7, light: [1, 0.87, 0.68], walls: 0.35, curtain: 0.35, size: [4.4, 2.9, 5], power: 1.3 },
  shop: { lit: 0.8, light: [1, 0.8, 0.55], walls: 0.5, curtain: 0, size: [7, 3.4, 7], power: 1.6 },
  dark: { lit: 0, light: [1, 1, 1], walls: 0.5, curtain: 0.3, size: [4.2, 2.6, 4.4], power: 0 },
};

const roomGlsl = /* glsl */ `
varying vec2 paneAt;
varying vec3 paneWorld;
varying vec3 paneNormal;
uniform vec3 roomSize, roomLight;
uniform float roomLit, roomWalls, roomCurtain, roomPower, evening;
float roomHash(float n) { return fract(sin(n * 91.3458 + 4.7) * 47453.5453); }
vec3 behindGlass() {
  float id = floor(paneAt.x / 16.0);
  vec3 half3 = vec3(roomSize.x * 0.5, roomSize.y, roomSize.z);
  vec3 n = normalize(paneNormal);
  vec3 t = normalize(cross(vec3(0.0, 1.0, 0.0), n));
  vec3 eye = normalize(paneWorld - cameraPosition);
  // x runs along the wall, y up from the floor, z into the room.
  vec3 d = vec3(dot(eye, t), eye.y, -dot(eye, n));
  d.z = max(d.z, 0.02);
  vec3 p = vec3(paneAt.x - id * 16.0 - 8.0, paneAt.y, 0.0);
  float a = roomHash(id), b = roomHash(id + 31.0), c = roomHash(id + 77.0), e = roomHash(id + 113.0);
  float on = step(a, roomLit) * evening;
  vec3 paint = mix(vec3(0.72, 0.7, 0.66), mix(vec3(0.78, 0.66, 0.5), mix(vec3(0.5, 0.6, 0.62), vec3(0.7, 0.56, 0.5), c), b), roomWalls);
  // Curtains and blinds hang just inside the glass.
  float drawn = step(1.0 - roomCurtain, b);
  float cover = drawn * (c > 0.5 ? step(paneAt.y, 5.0) : step(roomSize.y * (0.42 + 0.4 * e), paneAt.y));
  if (cover > 0.5) {
    float fold = c > 0.5 ? 0.78 + 0.22 * sin(paneAt.x * 46.0 + sin(paneAt.y * 1.3 + id) * 1.4) : 0.86 + 0.14 * step(0.18, fract(paneAt.y * 22.0));
    vec3 cloth = mix(vec3(0.82, 0.76, 0.66), vec3(0.62, 0.55, 0.5), e);
    return cloth * fold * (roomLight * roomPower * on * 0.42 + 0.012);
  }
  vec3 side = vec3(d.x > 0.0 ? half3.x : -half3.x, d.y > 0.0 ? half3.y : 0.0, half3.z);
  vec3 to = (side - p) / (abs(d) + 1e-5) * sign(d);
  to = abs(to);
  float far = min(to.x, min(to.y, to.z));
  vec3 hit = p + d * far;
  vec3 colour;
  float lamp = 0.0;
  vec3 bulb = vec3((e - 0.5) * half3.x, roomSize.y - 0.25, roomSize.z * 0.5);
  if (far == to.y) {
    if (d.y > 0.0) {
      colour = vec3(0.8);
      lamp = smoothstep(0.34, 0.2, length(hit.xz - bulb.xz));
    } else colour = mix(vec3(0.3, 0.19, 0.11), vec3(0.4, 0.37, 0.33), step(0.5, c)) * (0.86 + 0.14 * step(0.06, fract(hit.x * 5.0)));
  } else if (far == to.z) {
    colour = paint;
    // A doorway or a picture on the far wall.
    vec2 q = vec2(hit.x - (b - 0.5) * half3.x, hit.y);
    if (c > 0.55) colour = mix(colour, vec3(0.16, 0.11, 0.08), step(abs(q.x), 0.42) * step(q.y, 2.05));
    else colour = mix(colour, mix(vec3(0.2, 0.26, 0.3), vec3(0.45, 0.32, 0.2), a), step(abs(q.x), 0.5) * step(abs(q.y - 1.6), 0.34));
    colour *= 1.0 - 0.5 * step(hit.y, 0.11);
  } else {
    colour = paint * 0.9;
    // Shelves or a cupboard along the side wall.
    float shelf = step(0.5, e) * step(abs(hit.z - roomSize.z * 0.62), 0.8) * step(hit.y, 1.95);
    colour = mix(colour, vec3(0.24, 0.16, 0.1) * (0.5 + 0.5 * step(0.12, fract(hit.y * 2.7))) + 0.12 * roomHash(floor(hit.z * 19.0) + floor(hit.y * 2.7) * 7.0), shelf);
  }
  // A piece of furniture stands in the room: a box whose near faces the ray may meet first.
  vec3 low = vec3((c - 0.5) * half3.x - 0.75, 0.0, roomSize.z * 0.34);
  vec3 high = low + vec3(1.5, 0.74 + 0.3 * step(0.5, a), 0.8);
  vec3 t1 = (low - p) / d, t2 = (high - p) / d;
  vec3 enter = min(t1, t2), leave = max(t1, t2);
  float in1 = max(enter.x, max(enter.y, enter.z)), out1 = min(leave.x, min(leave.y, leave.z));
  if (in1 < out1 && in1 > 0.0 && in1 < far) {
    hit = p + d * in1;
    colour = mix(vec3(0.3, 0.2, 0.13), vec3(0.34, 0.36, 0.4), b) * (in1 == enter.y ? 1.25 : 0.72);
    lamp = 0.0;
  }
  vec3 away = bulb - hit;
  float fall = 1.0 / (1.0 + 0.32 * dot(away, away));
  float corner = 0.55 + 0.45 * smoothstep(0.0, 0.5, min(half3.x - abs(hit.x), min(hit.y + 0.15, half3.z - hit.z + 0.2)));
  return colour * roomLight * roomPower * on * (fall * 1.25 + 0.16) * corner + roomLight * lamp * on * 3.2 + colour * 0.006;
}`;

const evening = { value: 1 };
/** 1 when the lights are on, 0 in full day. */
export const lightsOn = (share: number) => (evening.value = share);
const made = new Map<RoomKind, THREE.MeshPhysicalMaterial>();
/** The glass itself reflects the sky; the room shows through it. Use only on geometry from {@link pane}. */
export function glazing(kind: RoomKind = "home") {
  const old = made.get(kind);
  if (old) return old;
  const k = kinds[kind];
  const m = new THREE.MeshPhysicalMaterial({ color: 0x05070a, roughness: 0.045, metalness: 0, specularIntensity: 1 });
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, { roomSize: { value: new THREE.Vector3(...k.size) }, roomLight: { value: new THREE.Vector3(...k.light) }, roomLit: { value: k.lit }, roomWalls: { value: k.walls }, roomCurtain: { value: k.curtain }, roomPower: { value: k.power }, evening });
    s.vertexShader = s.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec2 paneAt;\nvarying vec3 paneWorld;\nvarying vec3 paneNormal;")
      .replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
  paneAt = uv;
  mat4 paneMatrix = modelMatrix;
#ifdef USE_INSTANCING
  paneMatrix = modelMatrix * instanceMatrix;
#endif
  paneWorld = (paneMatrix * vec4(position, 1.0)).xyz;
  paneNormal = mat3(paneMatrix) * normal;`,
      );
    s.fragmentShader = s.fragmentShader.replace("#include <common>", `#include <common>\n${roomGlsl}`).replace("#include <emissivemap_fragment>", "#include <emissivemap_fragment>\n  totalEmissiveRadiance += behindGlass();");
  };
  m.customProgramCacheKey = () => "glazing";
  made.set(kind, m);
  return m;
}
