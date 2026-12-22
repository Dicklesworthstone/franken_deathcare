/**
 * Blades of a mown lawn in December, for the ground a camera stands on: tall fescue cut at six
 * centimetres, a third of it gone to straw, bent by the wind that reaches it.
 */
import * as THREE from "three";
import { mulberry } from "../model/random";

const BLADES = 26;
const TUFT = 0.14;

/** One hand's breadth of lawn. `height` is where the mower cut. */
function tuft(seed: number, height: number) {
  const random = mulberry(seed);
  const [position, normal, colour, index]: [number[], number[], number[], number[]] = [[], [], [], []];
  const [green, straw] = [new THREE.Color().setRGB(0.15, 0.225, 0.06), new THREE.Color().setRGB(0.43, 0.35, 0.18)];
  const c = new THREE.Color();
  for (let b = 0; b < BLADES; b++) {
    const [x, z] = [(random() - 0.5) * TUFT, (random() - 0.5) * TUFT];
    const turn = random() * Math.PI * 2;
    const [dx, dz] = [Math.cos(turn), Math.sin(turn)];
    // Blades stand, lean, or have been trodden down; the straw ones mostly lie.
    const dead = random() < 0.33;
    const lean = dead ? 0.5 + random() * 0.9 : 0.12 + random() ** 2 * 0.9;
    const long = height * (dead ? 0.7 + random() * 0.5 : 0.75 + random() * 0.45);
    const wide = 0.0014 + random() * 0.0014;
    const tint = dead ? 0.75 + random() * 0.45 : 0.75 + random() * 0.6;
    const first = position.length / 3;
    let [out, up] = [0, 0];
    for (let k = 0; k <= 3; k++) {
      const t = k / 3;
      const w = k === 3 ? 0.0002 : wide * (1 - 0.35 * t * t);
      for (const s of [-1, 1]) {
        position.push(x + dx * out - dz * w * s, up, z + dz * out + dx * w * s);
        // Lit mostly as the lawn is, with a little of each blade's own slope.
        const n = new THREE.Vector3(-dx * 0.35 - dz * 0.3 * s, 1, -dz * 0.35 + dx * 0.3 * s).normalize();
        normal.push(n.x, n.y, n.z);
        // Little light gets down between them.
        c.copy(dead ? straw : green).lerp(straw, dead ? 0 : 0.35 * t * random()).multiplyScalar(tint * (0.5 + 0.5 * t));
        colour.push(c.r, c.g, c.b);
      }
      const angle = lean * (0.25 + 0.75 * ((k + 1) / 3));
      out += (Math.sin(angle) * long) / 3;
      up += (Math.cos(angle) * long) / 3;
      if (k < 3) index.push(first + k * 2, first + k * 2 + 1, first + k * 2 + 2, first + k * 2 + 1, first + k * 2 + 3, first + k * 2 + 2);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(normal, 3));
  g.setAttribute("color", new THREE.Float32BufferAttribute(colour, 3));
  g.setIndex(index);
  return g;
}

export interface Lawn {
  /** Middle of the ground the camera stands on, how far whole lawn reaches from it, and where the last blades are. */
  middle: [x: number, z: number];
  full: number;
  last: number;
  /** Tufts to a square metre where the lawn is whole. */
  thick: number;
  /** Places with something on them, as x from, x to, z from, z to. */
  covered: [number, number, number, number][];
}
export function grass(o: Lawn) {
  const group = new THREE.Group();
  const random = mulberry(733);
  const wind = { value: new THREE.Vector4(0, 0, 0, 0) };
  const material = new THREE.MeshStandardMaterial({ vertexColors: true, side: THREE.DoubleSide, roughness: 0.75, metalness: 0 });
  material.onBeforeCompile = (s) => {
    s.uniforms.lawnWind = wind;
    for (const [from, to] of [
      ["#include <common>", "#include <common>\nuniform vec4 lawnWind;"],
      // A blade is a strip held at the root, so it gives with the square of its height. xy is how far tips
      // go in metres, z the clock and w how much of that comes in puffs.
      [
        "#include <project_vertex>",
        `vec4 lawnAt = modelMatrix * instanceMatrix * vec4(transformed, 1.0);
float lawnUp = clamp(position.y / 0.06, 0.0, 1.3);
float lawnPuff = 1.0 + lawnWind.w * (sin(lawnAt.x * 1.9 - lawnWind.z * 2.6 + lawnAt.z * 0.7) + 0.5 * sin(lawnAt.x * 23.0 + lawnAt.z * 31.0 + lawnWind.z * 9.0));
lawnAt.xz += lawnWind.xy * lawnUp * lawnUp * lawnPuff;
vec4 mvPosition = viewMatrix * lawnAt;
gl_Position = projectionMatrix * mvPosition;`,
      ],
    ] as const) {
      if (!s.vertexShader.includes(from)) throw Error(`three.js no longer has ${from}`);
      s.vertexShader = s.vertexShader.replace(from, to);
    }
    // Both sides of a blade are lit as the lawn is, and low sun comes through it.
    const start = "float faceDirection = gl_FrontFacing ? 1.0 : - 1.0;";
    if (!THREE.ShaderChunk.normal_fragment_begin.includes(start)) throw Error("three.js has changed how it finds a face's side");
    s.fragmentShader = s.fragmentShader.replace("#include <normal_fragment_begin>", THREE.ShaderChunk.normal_fragment_begin.replace(start, "float faceDirection = 1.0;"));
  };
  material.customProgramCacheKey = () => "lawn";

  const kinds = [tuft(5, 0.055), tuft(29, 0.05), tuft(71, 0.062)];
  const places: THREE.Matrix4[][] = kinds.map(() => []);
  const tints: THREE.Color[][] = kinds.map(() => []);
  const step = 1 / Math.sqrt(o.thick);
  const [cx, cz] = o.middle;
  const turn = new THREE.Quaternion();
  const n = Math.ceil(o.last / step);
  for (let i = -n; i <= n; i++)
    for (let j = -n; j <= n; j++) {
      const [x, z] = [cx + (i + random() - 0.5) * step, cz + (j + random() - 0.5) * step];
      const [thin, spin, size, pick, shade] = [random(), random(), random(), random(), random()];
      const far = Math.hypot(x - cx, z - cz);
      const left = 1 - (far - o.full) / (o.last - o.full);
      if (thin > left ** 1.5 && far > o.full) continue;
      if (far > o.last || o.covered.some(([x0, x1, z0, z1]) => x > x0 && x < x1 && z > z0 && z < z1)) continue;
      const k = Math.floor(pick * kinds.length);
      turn.setFromAxisAngle(THREE.Object3D.DEFAULT_UP, spin * Math.PI * 2);
      // The outermost tufts are shorter, so the lawn doesn't end in a line.
      const tall = (0.8 + size * 0.4) * (far > o.full ? 0.45 + 0.55 * left : 1);
      places[k]!.push(new THREE.Matrix4().compose(new THREE.Vector3(x, -0.004, z), turn, new THREE.Vector3(1, tall, 1)));
      // Patches of a lawn hold their green longer than others.
      const patch = 0.5 + 0.5 * Math.sin(x * 1.3 + Math.sin(z * 0.9) * 2) * Math.sin(z * 1.1 + 1.7);
      tints[k]!.push(new THREE.Color().setRGB(1.02 + 0.3 * patch, 1.02 + 0.1 * patch, 0.95).multiplyScalar(0.85 + 0.3 * shade));
    }
  kinds.forEach((g, k) => {
    const mesh = new THREE.InstancedMesh(g, material, places[k]!.length);
    places[k]!.forEach((m, i) => mesh.setMatrixAt(i, m));
    tints[k]!.forEach((c, i) => mesh.setColorAt(i, c));
    mesh.receiveShadow = true;
    mesh.computeBoundingSphere();
    group.add(mesh);
  });
  let clock = 0;
  return {
    group,
    tufts: places.reduce((a, p) => a + p.length, 0),
    /** Moves the blades for a while in a gust of so many metres a second, ten metres up. */
    blow(seconds: number, gust: number) {
      clock += seconds;
      // Six centimetres off the ground the log law leaves a quarter of the wind; the pull goes with its square.
      const near = gust * 0.23;
      const tip = Math.min(0.02, 0.0042 * near * near);
      wind.value.set(tip, tip * 0.12, clock, 0.45);
    },
  };
}
