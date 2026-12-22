/**
 * The sky, from the height of the sun: its colours overhead, along the horizon and round the sun, the
 * light that falls from it, and the stars and moon once it is dark. The colours are set at the
 * heights that name the stages of dusk (0, 6, 12 and 18 degrees below the horizon).
 */
import * as THREE from "three";

type C = [number, number, number];
interface Air {
  /** Sun height in degrees. */
  at: number;
  zenith: C;
  horizon: C;
  /** Added along the horizon on the sun's side. */
  glow: C;
  sun: C;
  /** Strength of the direct light, and of the stars. */
  direct: number;
  stars: number;
}
const airs: Air[] = [
  { at: -18, zenith: [0.0035, 0.006, 0.014], horizon: [0.012, 0.016, 0.028], glow: [0, 0, 0], sun: [0.55, 0.7, 1], direct: 0.34, stars: 1 },
  { at: -12, zenith: [0.007, 0.014, 0.036], horizon: [0.03, 0.04, 0.068], glow: [0.03, 0.018, 0.012], sun: [0.55, 0.7, 1], direct: 0.34, stars: 0.75 },
  { at: -7, zenith: [0.02, 0.048, 0.125], horizon: [0.1, 0.135, 0.22], glow: [0.32, 0.13, 0.05], sun: [0.6, 0.72, 1], direct: 0.3, stars: 0.2 },
  { at: -3, zenith: [0.055, 0.115, 0.27], horizon: [0.3, 0.32, 0.42], glow: [0.95, 0.4, 0.12], sun: [0.95, 0.75, 0.75], direct: 0.32, stars: 0.02 },
  { at: 2, zenith: [0.13, 0.24, 0.48], horizon: [0.62, 0.58, 0.56], glow: [1.7, 0.85, 0.3], sun: [1, 0.6, 0.32], direct: 1.7, stars: 0 },
  { at: 10, zenith: [0.17, 0.33, 0.68], horizon: [0.78, 0.84, 0.92], glow: [0.9, 0.62, 0.36], sun: [1, 0.84, 0.64], direct: 3.1, stars: 0 },
  { at: 40, zenith: [0.14, 0.31, 0.72], horizon: [0.72, 0.85, 1], glow: [0.22, 0.2, 0.16], sun: [1, 0.96, 0.9], direct: 3.8, stars: 0 },
];
const blend = (height: number) => {
  let i = airs.findIndex((a) => a.at >= height);
  if (i === 0) return airs[0]!;
  if (i < 0) i = airs.length - 1;
  const [a, b] = [airs[i - 1]!, airs[i]!];
  const t = Math.min(1, (height - a.at) / (b.at - a.at));
  const c = (k: "zenith" | "horizon" | "glow" | "sun") => a[k].map((v, j) => v + (b[k][j]! - v) * t) as C;
  return { at: height, zenith: c("zenith"), horizon: c("horizon"), glow: c("glow"), sun: c("sun"), direct: a.direct + (b.direct - a.direct) * t, stars: a.stars + (b.stars - a.stars) * t };
};

const vertex = /* glsl */ `
varying vec3 way;
void main() {
  way = normalize(position);
  vec4 p = projectionMatrix * mat4(mat3(modelViewMatrix)) * vec4(position, 1.0);
  gl_Position = p.xyww;
}`;
const fragment = /* glsl */ `
varying vec3 way;
uniform vec3 zenith, horizon, glow, ground, sunward, moonward;
uniform float stars, disc, moon;
float hash(vec3 p) { p = fract(p * vec3(0.1031, 0.103, 0.0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
void main() {
  vec3 d = normalize(way);
  float up = max(d.y, 0.0);
  vec3 c = mix(horizon, zenith, pow(up, 0.42));
  vec2 flatSun = normalize(sunward.xz + 1e-5);
  float side = max(dot(normalize(d.xz + 1e-5), flatSun) * 0.5 + 0.5, 0.0);
  c += glow * pow(side, 5.0) * exp(-up * 7.5);
  float near = max(dot(d, sunward), 0.0);
  c += glow * (0.3 * pow(near, 60.0) + 0.12 * pow(near, 9.0));
  if (disc > 0.0) c += vec3(9.0, 7.2, 5.0) * disc * smoothstep(0.99985, 0.99992, near);
  if (stars > 0.0 && d.y > 0.0) {
    vec3 cell = floor(d * 190.0);
    float h = hash(cell);
    if (h > 0.9975) {
      vec3 at = (cell + 0.5) / 190.0;
      float bright = pow(hash(cell + 7.0), 6.0) * 1.4 + 0.12;
      c += stars * bright * smoothstep(0.0022, 0.0004, length(d - normalize(at) )) * mix(vec3(1.0, 0.86, 0.7), vec3(0.78, 0.87, 1.0), hash(cell + 3.0)) * smoothstep(0.02, 0.3, d.y);
    }
  }
  if (moon > 0.0) {
    float m = dot(d, moonward);
    float face = smoothstep(0.999955, 0.99997, m);
    c += moon * (face * vec3(1.5, 1.45, 1.32) + 0.05 * pow(max(m, 0.0), 700.0));
  }
  c = mix(c, ground, smoothstep(0.0, -0.06, d.y));
  gl_FragColor = vec4(c, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;
const toward = (height: number, round: number) => {
  const [h, a] = [height * (Math.PI / 180), round * (Math.PI / 180)];
  return new THREE.Vector3(Math.cos(h) * Math.sin(a), Math.sin(h), Math.cos(h) * Math.cos(a));
};

export interface SkyOptions {
  /** Where the sun sets, in degrees round from +z toward +x. */
  sunRound: number;
  moonHeight?: number;
  moonRound?: number;
  ground?: C;
}
export function createSky(o: SkyOptions) {
  const uniforms = {
    zenith: { value: new THREE.Vector3() },
    horizon: { value: new THREE.Vector3() },
    glow: { value: new THREE.Vector3() },
    ground: { value: new THREE.Vector3() },
    sunward: { value: new THREE.Vector3() },
    moonward: { value: toward(o.moonHeight ?? 32, o.moonRound ?? o.sunRound + 150) },
    stars: { value: 0 },
    disc: { value: 0 },
    moon: { value: 0 },
  };
  const dome = new THREE.Mesh(new THREE.SphereGeometry(1, 48, 32), new THREE.ShaderMaterial({ uniforms, vertexShader: vertex, fragmentShader: fragment, side: THREE.BackSide, depthWrite: false }));
  dome.frustumCulled = false;
  dome.renderOrder = -1;
  dome.scale.setScalar(50);
  const bare = new THREE.Scene();
  const copy = new THREE.Mesh(dome.geometry, new THREE.ShaderMaterial({ uniforms, vertexShader: vertex, fragmentShader: fragment, side: THREE.BackSide, depthWrite: false }));
  copy.scale.setScalar(50);
  bare.add(copy);
  let held: THREE.WebGLRenderTarget | undefined;
  return {
    dome,
    /**
     * Sets the sun's height in degrees. Gives the direct light then: the sun's, or the moon's after
     * dusk. `now` puts the sun and the moon where they really stand (scene/heavens.ts); while neither
     * is up, a faint light falls from overhead.
     */
    set(height: number, now?: { sunRound: number; moon: { height: number; round: number; lit: number } }) {
      const sunRound = now?.sunRound ?? o.sunRound;
      if (now) uniforms.moonward.value.copy(toward(now.moon.height, now.moon.round));
      const a = blend(height);
      uniforms.zenith.value.set(...a.zenith);
      uniforms.horizon.value.set(...a.horizon);
      uniforms.glow.value.set(...a.glow);
      const g = o.ground ?? [0.05, 0.052, 0.045];
      const lit = 0.25 + a.direct * 0.5;
      uniforms.ground.value.set(...(g.map((v, i) => v * (a.horizon[i]! * 2 + lit * Number(height > 0))) as C));
      uniforms.sunward.value.copy(toward(height, sunRound));
      uniforms.stars.value = a.stars;
      uniforms.disc.value = height > -1 ? 1 : 0;
      uniforms.moon.value = height < -2 && (now?.moon.height ?? 1) > 0 ? (now ? Math.max(0.25, now.moon.lit) : 1) : 0;
      const day = height > -2.5;
      const horizon = new THREE.Color(...a.horizon);
      if (now && !day) {
        // A half moon gives about a tenth of a full one's light; the eye, and this, make it less of a difference.
        const moonlight = a.direct * Math.sqrt(now.moon.lit) * THREE.MathUtils.smoothstep(now.moon.height, 0, 12);
        const starlight = 0.14;
        const up = moonlight > starlight;
        return { from: up ? uniforms.moonward.value.clone() : new THREE.Vector3(0.18, 1, 0.12).normalize(), color: new THREE.Color(...a.sun), strength: Math.max(moonlight, starlight), horizon };
      }
      return { from: day ? toward(Math.max(height, 3), sunRound) : uniforms.moonward.value.clone(), color: new THREE.Color(...a.sun), strength: a.direct, horizon };
    },
    /** The sky as light from every side. Replaces the last one it gave. */
    surround(renderer: THREE.WebGLRenderer) {
      const maker = new THREE.PMREMGenerator(renderer);
      const [disc, moon, stars] = [uniforms.disc.value, uniforms.moon.value, uniforms.stars.value];
      // Point lights in the sky are lit for directly, so leave them out here.
      uniforms.disc.value = uniforms.moon.value = uniforms.stars.value = 0;
      const next = maker.fromScene(bare, 0, 0.1, 100);
      [uniforms.disc.value, uniforms.moon.value, uniforms.stars.value] = [disc, moon, stars];
      maker.dispose();
      held?.dispose();
      held = next;
      return next.texture;
    },
    dispose() {
      held?.dispose();
      dome.geometry.dispose();
      dome.material.dispose();
      copy.material.dispose();
    },
  };
}
export type Sky = ReturnType<typeof createSky>;
