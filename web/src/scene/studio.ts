/** Light and lens for looking at one machine up close: soft boxes, contact shading, a little bloom. */
import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/addons/postprocessing/UnrealBloomPass.js";
import { ContactPass, deepTarget } from "./contact";
import type { V3 } from "./kit";

export interface View {
  from: V3;
  to: V3;
  fov: number;
  shift?: [number, number] | undefined;
}
export interface StudioOptions {
  /** Contact shading and bloom. */
  rich: boolean;
  shadows: boolean;
  samples?: number;
  background?: THREE.ColorRepresentation;
  exposure?: number;
}

/** A room of soft boxes, for metal to reflect. */
export function softboxes(renderer: THREE.WebGLRenderer, warmth = 0.5) {
  const room = new THREE.Scene();
  const wall = new THREE.Mesh(new THREE.BoxGeometry(10, 6, 10), new THREE.MeshBasicMaterial({ color: new THREE.Color(0.035, 0.038, 0.045), side: THREE.BackSide }));
  room.add(wall);
  const floor = new THREE.Mesh(new THREE.PlaneGeometry(10, 10), new THREE.MeshBasicMaterial({ color: new THREE.Color(0.06, 0.055, 0.05) }));
  floor.rotation.x = -Math.PI / 2;
  floor.position.y = -2.95;
  room.add(floor);
  const panel = (w: number, h: number, at: V3, r: number, g: number, b: number) => {
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ color: new THREE.Color(r, g, b), side: THREE.DoubleSide }));
    m.position.set(...at);
    m.lookAt(0, 0, 0);
    room.add(m);
  };
  const k = THREE.MathUtils.lerp(0.75, 0.52, warmth);
  panel(4.6, 1.5, [0, 2.8, 1.4], 7, 6.7, 6.3);
  panel(1.6, 3.6, [-4.7, 0.6, 1.8], 3.6, 4.1, 5.1);
  panel(1.3, 3.2, [4.7, 0.9, 2.2], 5.2, 5.2 * (k + 0.2), 5.2 * k);
  panel(5, 0.35, [0, 1.6, -4.8], 3.2, 3.5, 4.2);
  // Broad and dim in front, or brushed steel facing the camera has nothing to show.
  panel(5.6, 2.4, [0.6, 1.1, 4.8], 1.15, 1.13, 1.1);
  const maker = new THREE.PMREMGenerator(renderer);
  const map = maker.fromScene(room, 0.03, 0.1, 30).texture;
  maker.dispose();
  room.traverse((o) => {
    const m = o as THREE.Mesh;
    m.geometry?.dispose();
    (m.material as THREE.Material | undefined)?.dispose();
  });
  return map;
}

export function createStudio(canvas: HTMLCanvasElement | OffscreenCanvas, o: StudioOptions) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: !o.rich, powerPreference: "high-performance" });
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = o.exposure ?? 1;
  renderer.shadowMap.enabled = o.shadows;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(o.background ?? 0x07090d);
  scene.environment = softboxes(renderer);
  const camera = new THREE.PerspectiveCamera(30, 1.6, 0.05, 80);
  let composer: EffectComposer | undefined;
  let shade: ContactPass | undefined;
  if (o.rich) {
    composer = new EffectComposer(renderer, deepTarget(o.samples ?? 4));
    composer.addPass(new RenderPass(scene, camera));
    shade = new ContactPass(camera);
    composer.addPass(shade);
    composer.addPass(new UnrealBloomPass(new THREE.Vector2(8, 8), 0.16, 0.5, 1.05));
    composer.addPass(new OutputPass());
  }
  let size: [number, number] = [8, 8];
  return {
    renderer,
    scene,
    camera,
    size(width: number, height: number, ratio: number) {
      size = [width, height];
      renderer.setPixelRatio(ratio);
      renderer.setSize(width, height, false);
      composer?.setPixelRatio(ratio);
      composer?.setSize(width, height);
      camera.aspect = width / height;
      camera.updateProjectionMatrix();
    },
    look(v: View) {
      camera.fov = v.fov;
      camera.position.set(...v.from);
      camera.lookAt(...v.to);
      const [w, h] = size;
      if (v.shift) camera.setViewOffset(w, h, -v.shift[0] * w, v.shift[1] * h, w, h);
      else camera.clearViewOffset();
      camera.updateProjectionMatrix();
    },
    shading(reach: number, strength = 1.25) {
      if (shade) [shade.reach, shade.strength] = [reach, strength];
    },
    render() {
      if (composer) composer.render();
      else renderer.render(scene, camera);
    },
    dispose() {
      composer?.dispose();
      scene.environment?.dispose();
      renderer.dispose();
    },
  };
}
export type Studio = ReturnType<typeof createStudio>;
/** A key light with a shadow fitted to a box `reach` metres around `to`. */
export function key(at: V3, to: V3, reach: number, color: THREE.ColorRepresentation, strength: number, map = 2048) {
  const light = new THREE.DirectionalLight(color, strength);
  light.position.set(...at);
  light.target.position.set(...to);
  light.castShadow = true;
  light.shadow.mapSize.set(map, map);
  const c = light.shadow.camera;
  [c.left, c.right, c.top, c.bottom, c.near, c.far] = [-reach, reach, reach, -reach, 0.1, light.position.distanceTo(light.target.position) + reach * 2];
  light.shadow.bias = -0.0002;
  light.shadow.normalBias = 0.004 * reach;
  light.shadow.radius = 4;
  const both = new THREE.Group();
  both.add(light, light.target);
  return both;
}
