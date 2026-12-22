/** Models on their own, for src/preview.ts. Not part of the site. */
import * as THREE from "three";
import { lightsOn } from "./glass";
import { species } from "./growth";
import { box, finish, mapped, plain, turned, type V3 } from "./kit";
import { sheet } from "./leaves";
import { shown as buildings } from "./show/buildings";
import { shown as campus } from "./show/campus";
import { shown as cemetery } from "./show/cemetery";
import { shown as machines } from "./show/machines";
import { shown as vehicles } from "./show/vehicles";
import { createSky } from "./sky";
import { createStudio, key, type View } from "./studio";
import { surfaces } from "./surfaces";
import { details, plant, tree, treeMaterials } from "./trees";
import { Works } from "./works";

export interface Exhibit {
  root: THREE.Object3D;
  views: Record<string, View>;
  /** Advances the model by a number of seconds. */
  step?(seconds: number): void;
  report?(): string;
  background?: string;
  exposure?: number;
  /** Light the model brings itself instead of the studio's key. */
  ownLight?: boolean;
  /** Stand it outdoors, with the sun this many degrees up. */
  sun?: number;
  aspect?: number;
}
export type Make = (engine: () => Works, renderer: THREE.WebGLRenderer) => Exhibit | Promise<Exhibit>;

const chart: Make = () => {
  const root = new THREE.Group();
  const all = Object.entries(surfaces);
  all.forEach(([, make], i) => {
    const s = (make as (tint?: string) => ReturnType<typeof surfaces.brick>)(...(["paint", "cast"].includes(all[i]![0]) ? ["#39536b"] : []) as [string]);
    const at: V3 = [(i % 7) * 0.9 - 2.7, 0, Math.floor(i / 7) * 1.15 - 1.4];
    const m = new THREE.Mesh(box(0.78, 0.4, 0.5, 0.012), finish(s));
    m.position.set(at[0], 0.2, at[2]);
    const ball = new THREE.Mesh(turned(Array.from({ length: 17 }, (_, k) => [0.17 * Math.sin((k / 16) * Math.PI), -0.17 * Math.cos((k / 16) * Math.PI)] as [number, number]), 40), m.material);
    ball.position.set(at[0], 0.57, at[2]);
    for (const x of [m, ball]) x.castShadow = x.receiveShadow = true;
    root.add(m, ball);
  });
  return { root, views: { main: { from: [0, 4.2, 6.2], to: [0, 0.1, 0.1], fov: 34 }, near: { from: [-1.6, 1.3, 2.2], to: [-1.8, 0.2, -0.6], fov: 40 } } };
};

export const exhibits: Record<string, Make> = { surfaces: chart, ...buildings, ...campus, ...cemetery, ...vehicles, ...machines };

/** Runs in the browser. */
export async function photograph(o: { name: string; cameras: string[]; sun?: number; seconds: number; width: number; module: string }) {
  if (o.name === "town") return town(o);
  const make = exhibits[o.name];
  if (!make) throw Error(`no exhibit is called ${o.name}; there are ${Object.keys(exhibits).join(", ")}`);
  const canvas = document.createElement("canvas");
  document.body.replaceChildren(canvas);
  const studio = createStudio(canvas, { rich: true, shadows: true, samples: 8 });
  const compiled = o.module ? await WebAssembly.compile(Uint8Array.from(atob(o.module), (c) => c.charCodeAt(0))) : undefined;
  let engine: Works | undefined;
  const from = performance.now();
  const e = await make(() => {
    if (!compiled) throw Error("build the engine first: bun src/works.ts");
    return (engine ??= new Works(compiled));
  }, studio.renderer);
  const built = performance.now() - from;
  if (o.sun !== undefined) e.sun = o.sun;
  studio.scene.add(e.root);
  if (e.background) studio.scene.background = new THREE.Color(e.background);
  if (e.exposure) studio.renderer.toneMappingExposure = e.exposure;
  if (e.sun !== undefined) {
    const span = new THREE.Box3().setFromObject(e.root);
    const middle = span.getCenter(new THREE.Vector3());
    const reach = span.getSize(new THREE.Vector3()).length() / 2;
    const sky = createSky({ sunRound: 52 });
    const light = sky.set(e.sun);
    lightsOn(e.sun < 4 ? 1 : 0.08);
    if (!e.exposure) studio.renderer.toneMappingExposure = THREE.MathUtils.clamp(1.15 - e.sun * 0.13, 1.1, 2.4);
    studio.scene.background = null;
    studio.scene.add(sky.dome);
    studio.scene.environment = sky.surround(studio.renderer);
    studio.scene.add(key(light.from.multiplyScalar(reach * 3).add(middle).toArray(), middle.toArray(), reach, light.color, light.strength, 4096));
    const lawn = new THREE.Mesh(mapped(new THREE.CircleGeometry(reach * 30, 64)), finish(surfaces.turf()));
    lawn.rotation.x = -Math.PI / 2;
    lawn.receiveShadow = true;
    studio.scene.add(lawn);
    studio.camera.far = reach * 60;
    studio.shading(0.6, 1.4);
  } else if (!e.ownLight) {
    const span = new THREE.Box3().setFromObject(e.root);
    const middle = span.getCenter(new THREE.Vector3());
    const reach = span.getSize(new THREE.Vector3()).length() / 2;
    studio.scene.add(key([middle.x + reach * 0.9, middle.y + reach * 1.5, middle.z + reach * 1.1], middle.toArray(), reach, 0xfff1de, 2.4, 4096));
    const ground = new THREE.Mesh(new THREE.CircleGeometry(reach * 8, 64), new THREE.MeshStandardMaterial({ color: 0x2a2d31, roughness: 0.8 }));
    ground.rotation.x = -Math.PI / 2;
    ground.position.y = span.min.y - 0.002;
    ground.receiveShadow = true;
    studio.scene.add(ground);
    studio.shading(Math.min(0.25, reach * 0.08));
  }
  for (let t = 0; t < o.seconds; t += 1 / 60) e.step?.(1 / 60);
  const height = Math.round(o.width / (e.aspect ?? 16 / 9));
  studio.size(o.width, height, 1);
  const all = Object.keys(e.views);
  const pictures = (o.cameras[0] === "all" ? all : o.cameras.length ? o.cameras : all.slice(0, 1)).map((camera): [string, string] => {
    const view = e.views[camera];
    if (!view) throw Error(`${o.name} has ${all.join(", ")}`);
    studio.look(view);
    studio.render();
    return [camera, canvas.toDataURL("image/png")];
  });
  let triangles = 0;
  let meshes = 0;
  e.root.traverse((x) => {
    const m = x as THREE.InstancedMesh;
    if (!m.isMesh) return;
    meshes++;
    triangles += ((m.geometry.index?.count ?? m.geometry.getAttribute("position").count) / 3) * (m.isInstancedMesh ? m.count : 1);
  });
  return { pictures, report: `${meshes} meshes, ${Math.round(triangles).toLocaleString("en-US")} triangles, built in ${Math.round(built)} ms${e.report ? `\n${e.report()}` : ""}` };
}

/** The whole town, through its own cameras; `sun` is the hour of the night, 0 to 12. */
async function town(o: { cameras: string[]; sun?: number; seconds: number; width: number; module: string }) {
  const { createTown, looks } = await import("./town");
  const works = new Works(await WebAssembly.compile(Uint8Array.from(atob(o.module), (c) => c.charCodeAt(0))));
  const pictures: [string, string][] = [];
  let report = "";
  for (const camera of o.cameras[0] === "all" ? Object.keys(looks) : o.cameras.length ? o.cameras : ["hero"]) {
    const look = looks[camera as keyof typeof looks];
    if (!look) throw Error(`the town has ${Object.keys(looks).join(", ")}`);
    const canvas = document.createElement("canvas");
    document.body.replaceChildren(canvas);
    const from = performance.now();
    const t = createTown(canvas, { bloom: true, shadows: true, samples: 4, works, look, aspect: camera === "heroTall" ? 1 : 16 / 9 });
    const built = performance.now();
    await t.ready();
    const compiled = performance.now();
    t.size(o.width, Math.round(o.width / (camera === "heroTall" ? 1 : 16 / 9)), 1);
    t.look(look);
    const along = t.drive(0, "nursing", true, 0, o.seconds || 9);
    t.show({ bays: 3, occupied: 2, vans: [{ place: "nursing", along, back: true }, null], waiting: ["home"], minutes: (o.sun ?? 1) * 60 }, 0);
    t.renderer.info.autoReset = false;
    t.renderer.info.reset();
    t.render();
    pictures.push([camera, canvas.toDataURL("image/png")]);
    const { calls, triangles } = t.renderer.info.render;
    t.show({ bays: 3, occupied: 2, vans: [null, null], waiting: [], minutes: (o.sun ?? 1) * 60 }, 0.05);
    t.renderer.info.reset();
    const start = performance.now();
    for (let i = 0; i < 10; i++) t.render();
    t.renderer.getContext().readPixels(0, 0, 1, 1, 6408, 5121, new Uint8Array(4));
    report += `${camera}: built in ${Math.round(built - from)} ms, ${t.renderer.info.programs!.length} shaders in ${Math.round(compiled - built)} ms, first frame ${Math.round(start - compiled)} ms with ${calls} draws and ${(triangles / 1e6).toFixed(2)} M triangles; later frames ${((performance.now() - start) / 10).toFixed(1)} ms with ${(t.renderer.info.render.triangles / 1e7).toFixed(2)} M\n`;
    t.dispose();
  }
  return { pictures, report };
}

/* ---------- Trees ---------- */
const lone = (kind: number, detail: keyof typeof details = "near", seed = 11): Make => () => {
  const root = new THREE.Group();
  const [shape] = tree(kind, seed, [details[detail]]);
  const materials = treeMaterials(kind, shape!.height, [0, 0.09, 0.33, 0.66, 1]);
  root.add(plant({ shape: shape!, materials, places: [{ x: 0, y: 0, z: 0, turn: 0, size: 1 }] }, true).group);
  const h = shape!.height;
  // A person's height, for scale.
  const post = new THREE.Mesh(box(0.4, 1.75, 0.25), plain(0x99a3ad));
  post.position.set(shape!.spread * 0.8, 0.875, h * 0.25);
  root.add(post);
  return {
    root,
    aspect: 1,
    sun: 24,
    views: { main: { from: [0, h * 0.4, h * 2.5], to: [0, h * 0.48, 0], fov: 30 }, near: { from: [h * 0.1, 1.7, h * 0.72], to: [0, h * 0.42, 0], fov: 45 }, trunk: { from: [1.4, 1.6, 3.4], to: [0, 1.5, 0], fov: 40 } },
    report: () => `${species[kind]!.name}: ${h.toFixed(1)} m tall, ${(shape!.spread * 2).toFixed(1)} m wide, ${shape!.sheets} twig sheets, ${Math.round(shape!.wood.index!.count / 3)} triangles of wood`,
  };
};
species.forEach((s, kind) => {
  const name = s.name.split(" ").at(-1)!;
  exhibits[name] = lone(kind);
  for (const d of ["middle", "far"] as const) exhibits[`${name}-${d}`] = lone(kind, d);
  exhibits[`${name}-leaves`] = () => {
    const root = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.MeshBasicMaterial({ map: sheet(kind), transparent: true, toneMapped: false }));
    return { root, ownLight: true, aspect: 1, background: "#8fa0ae", views: { main: { from: [0, 0, 4], to: [0, 0, 0], fov: 29 } } };
  };
});
