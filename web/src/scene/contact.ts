/**
 * Contact shading: the darkness where things meet. Worked out from the depth of the finished
 * picture, so cut-out leaves shade as leaves and not as the squares they are drawn on.
 */
import * as THREE from "three";
import { FullScreenQuad, Pass } from "three/addons/postprocessing/Pass.js";

const vertex = /* glsl */ `varying vec2 at; void main() { at = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;
const common = /* glsl */ `
varying vec2 at;
uniform sampler2D depth;
uniform vec2 pixel;
uniform mat4 unproject;
vec3 seen(vec2 p) {
  vec4 v = unproject * vec4(vec3(p, texture2D(depth, p).x) * 2.0 - 1.0, 1.0);
  return v.xyz / v.w;
}`;
/** Ground-truth ambient occlusion (Jimenez and others, 2016) along three slices of the view. */
const shade = /* glsl */ `
${common}
uniform float reach;
uniform float focal;
void main() {
  if (texture2D(depth, at).x >= 1.0) { gl_FragColor = vec4(1.0); return; }
  vec3 p = seen(at);
  // The nearer neighbour on each side, so normals stay right at edges.
  vec3 l = seen(at - vec2(pixel.x, 0.0)), r = seen(at + vec2(pixel.x, 0.0));
  vec3 d = seen(at - vec2(0.0, pixel.y)), u = seen(at + vec2(0.0, pixel.y));
  vec3 dx = abs(l.z - p.z) < abs(r.z - p.z) ? p - l : r - p;
  vec3 dy = abs(d.z - p.z) < abs(u.z - p.z) ? p - d : u - p;
  vec3 n = normalize(cross(dx, dy));
  vec3 v = normalize(-p);
  float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  float step2 = fract(noise * 7.13 + 0.31);
  float span = clamp(reach * focal / -p.z, 3.0 * pixel.y, 0.22);
  float light = 0.0;
  for (int s = 0; s < 3; s++) {
    float a = (float(s) + noise) * 1.0471976;
    vec2 way = vec2(cos(a), sin(a));
    vec3 slice = vec3(way, 0.0);
    vec3 ortho = slice - dot(slice, v) * v;
    vec3 axis = normalize(cross(ortho, v));
    vec3 flatN = n - axis * dot(n, axis);
    float size = length(flatN);
    float gamma = sign(dot(ortho, flatN)) * acos(clamp(dot(flatN, v) / max(size, 1e-4), -1.0, 1.0));
    vec2 h = vec2(-1.0);
    for (int side = 0; side < 2; side++) {
      float toward = side == 0 ? -1.0 : 1.0;
      for (int i = 0; i < 5; i++) {
        float t = (float(i) + step2) / 5.0;
        vec2 q = at + toward * way * vec2(pixel.x / pixel.y, 1.0) * span * t * t + toward * way * pixel;
        vec3 w = seen(clamp(q, 0.0, 1.0)) - p;
        float far = length(w);
        float c = dot(w / max(far, 1e-5), v);
        float fade = clamp(1.6 - 1.6 * far / reach, 0.0, 1.0);
        c = mix(-1.0, c, fade);
        if (side == 0) h.x = max(h.x, c); else h.y = max(h.y, c);
      }
    }
    vec2 b = vec2(-acos(h.x), acos(h.y));
    b = vec2(gamma + max(b.x - gamma, -1.5707963), gamma + min(b.y - gamma, 1.5707963));
    vec2 arc = -cos(2.0 * b - gamma) + cos(gamma) + 2.0 * b * sin(gamma);
    light += size * 0.25 * (arc.x + arc.y);
  }
  gl_FragColor = vec4(clamp(light / 3.0, 0.0, 1.0));
}`;
/** Smooths across the picture without crossing edges, then darkens it. */
const blur = /* glsl */ `
${common}
uniform sampler2D light;
uniform sampler2D tDiffuse;
uniform float strength;
void main() {
  vec4 c = texture2D(tDiffuse, at);
  float z = texture2D(depth, at).x;
  if (z >= 1.0) { gl_FragColor = c; return; }
  float here = seen(at).z;
  float sum = 0.0, weight = 0.0;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    vec2 q = at + vec2(float(x), float(y)) * pixel;
    float w = exp(-abs(seen(q).z - here) * 24.0 / max(1.0, -here * 0.25));
    sum += texture2D(light, q).x * w;
    weight += w;
  }
  float ao = pow(sum / max(weight, 1e-4), strength);
  // Bright things are lit directly, and shade shows on them less.
  float bright = clamp(dot(c.rgb, vec3(0.3333)) * 0.55, 0.0, 0.85);
  gl_FragColor = vec4(c.rgb * mix(ao, 1.0, bright), c.a);
}`;

export class ContactPass extends Pass {
  private readonly target = new THREE.WebGLRenderTarget(8, 8, { format: THREE.RedFormat, type: THREE.HalfFloatType });
  private readonly first: FullScreenQuad;
  private readonly second: FullScreenQuad;
  private readonly shared = { depth: { value: null as THREE.Texture | null }, pixel: { value: new THREE.Vector2() }, unproject: { value: new THREE.Matrix4() } };
  private readonly own = { reach: { value: 0.3 }, focal: { value: 1 } };
  /** Metres over which things shade one another, and how dark it gets. */
  reach = 0.3;
  strength = 1.25;
  constructor(
    private readonly camera: THREE.PerspectiveCamera,
    private readonly half = false,
  ) {
    super();
    const flat = { vertexShader: vertex, depthTest: false, depthWrite: false };
    this.first = new FullScreenQuad(new THREE.ShaderMaterial({ ...flat, uniforms: { ...this.shared, ...this.own }, fragmentShader: shade }));
    this.second = new FullScreenQuad(new THREE.ShaderMaterial({ ...flat, uniforms: { ...this.shared, light: { value: this.target.texture }, tDiffuse: { value: null }, strength: { value: 1 } }, fragmentShader: blur }));
  }
  override setSize(w: number, h: number) {
    const k = this.half ? 0.5 : 1;
    this.target.setSize(Math.ceil(w * k), Math.ceil(h * k));
    this.shared.pixel.value.set(1 / this.target.width, 1 / this.target.height);
  }
  override render(renderer: THREE.WebGLRenderer, write: THREE.WebGLRenderTarget, read: THREE.WebGLRenderTarget) {
    this.shared.depth.value = read.depthTexture;
    this.shared.unproject.value.copy(this.camera.projectionMatrixInverse);
    this.own.reach.value = this.reach;
    this.own.focal.value = this.camera.projectionMatrix.elements[5]! / 2;
    renderer.setRenderTarget(this.target);
    this.first.render(renderer);
    const u = (this.second.material as THREE.ShaderMaterial).uniforms;
    u.tDiffuse!.value = read.texture;
    u.strength!.value = this.strength;
    renderer.setRenderTarget(this.renderToScreen ? null : write);
    this.second.render(renderer);
  }
  override dispose() {
    this.target.dispose();
    (this.first.material as THREE.Material).dispose();
    (this.second.material as THREE.Material).dispose();
    this.first.dispose();
    this.second.dispose();
  }
}
/** A target the pass can read depth from. */
export function deepTarget(samples: number) {
  const t = new THREE.WebGLRenderTarget(8, 8, { type: THREE.HalfFloatType, samples });
  t.depthTexture = new THREE.DepthTexture(8, 8, THREE.UnsignedIntType);
  return t;
}
