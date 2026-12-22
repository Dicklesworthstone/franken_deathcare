/**
 * The mechanics behind the 3D scenes: web/works, FrankenSim compiled to WebAssembly. It cuts the
 * gear teeth, works the machines and blows the wind. Nothing here or in the drawing code decides
 * how anything moves.
 */
interface Exports {
  memory: WebAssembly.Memory;
  write_text(length: number): number;
  text(): number;
  text_len(): number;
  numbers(): number;
  write_numbers(length: number): number;
  create(): number;
  act(machine: number, value: number): number;
  course(machine: number): number;
  step(machine: number, seconds: number): number;
  spur(teeth: number, module: number, shift: number, thinning: number, steps: number): number;
  bevel(teeth: number, mate: number, thinning: number, steps: number): number;
  sprocket(teeth: number, pitch: number, roller: number, steps: number): number;
  plant(speed: number, seed: number): number;
  blow(wind: number, seconds: number): number;
}
export type Tooth = Float64Array;
export interface Stand {
  species: number;
  height: number;
  /** Natural frequencies of the first two sways and of a limb. */
  hertz: [number, number, number];
  /** The first sway's shape at 0, 1/4, 1/2, 3/4 and the full height. */
  shape: number[];
}

/** A machine the engine is running. `spec` holds its fixed sizes, `state` what moves, both by name. */
export class Machine {
  readonly spec: Readonly<Record<string, number>>;
  state: Record<string, number> = {};
  private readonly names: string[];
  constructor(private readonly works: Works, private readonly id: number, spec: Record<string, number>, names: string[]) {
    this.spec = spec;
    this.names = names;
    this.step(0);
  }
  set(input: string, value: number | boolean) {
    this.works.act(this.id, input, Number(value));
    return this;
  }
  /** Gives a van its road, as the corners `[x, z]` of its lane. */
  course(corners: [number, number][]) {
    this.works.lay(this.id, corners.flat());
    this.step(0);
    return this;
  }
  step(seconds: number) {
    const values = this.works.run(this.id, seconds);
    this.names.forEach((name, i) => (this.state[name] = values[i]!));
    return this.state;
  }
}

export class Works {
  private readonly x: Exports;
  constructor(module: WebAssembly.Module) {
    // Leftovers of an async runtime that nothing here uses. Being called would be a fault.
    const imports: Record<string, Record<string, () => never>> = {};
    for (const { module: from, name } of WebAssembly.Module.imports(module))
      (imports[from] ??= {})[name] = () => {
        throw Error(`the scene engine called ${name}`);
      };
    this.x = new WebAssembly.Instance(module, imports).exports as unknown as Exports;
  }
  private say(words: string) {
    const bytes = new TextEncoder().encode(words);
    const at = this.x.write_text(bytes.length);
    new Uint8Array(this.x.memory.buffer, at, bytes.length).set(bytes);
  }
  private heard() {
    return new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.text(), this.x.text_len()));
  }
  private checked(answer: number) {
    if (answer < 0) throw Error(this.heard());
    return answer;
  }
  private read(length: number) {
    return new Float64Array(this.x.memory.buffer, this.x.numbers(), length).slice();
  }
  machine(kind: string) {
    this.say(kind);
    const id = this.checked(this.x.create());
    const [sizes, moving] = this.heard().split("\n").map((line) => line.split(" "));
    const values = this.read(sizes!.length);
    return new Machine(this, id, Object.fromEntries(sizes!.map((name, i) => [name, values[i]!])), moving!);
  }
  act(machine: number, input: string, value: number) {
    this.say(input);
    this.checked(this.x.act(machine, value));
  }
  lay(machine: number, numbers: number[]) {
    this.put(numbers);
    this.checked(this.x.course(machine));
  }
  private put(numbers: ArrayLike<number>) {
    // The engine makes no more room than this.
    if (numbers.length > 65_536) throw Error(`${numbers.length} numbers are more than the scene engine takes at once`);
    const at = this.x.write_numbers(numbers.length);
    new Float64Array(this.x.memory.buffer, at, numbers.length).set(numbers);
  }
  run(machine: number, seconds: number) {
    return this.read(this.checked(this.x.step(machine, seconds)));
  }
  /** One tooth of a 20° spur gear, in metres, centred on x. */
  spur(teeth: number, module: number, thinning = 0, shift = 0, steps = 7): Tooth {
    return this.read(this.checked(this.x.spur(teeth, module, shift, thinning, steps)));
  }
  /** One tooth of a bevel gear on the unit sphere. */
  bevel(teeth: number, mate: number, thinning = 0.004, steps = 6): Tooth {
    return this.read(this.checked(this.x.bevel(teeth, mate, thinning, steps)));
  }
  sprocket(teeth: number, pitch: number, roller: number, steps = 6): Tooth {
    return this.read(this.checked(this.x.sprocket(teeth, pitch, roller, steps)));
  }
  /** Plants trees, `[species, height, x, z]` each, and starts a wind of `speed` metres per second. */
  plant(trees: ArrayLike<number>, speed: number, seed = 1) {
    this.put(trees);
    const id = this.checked(this.x.plant(speed, seed));
    const stands: Stand[] = [];
    // Each species and height appears once, ten numbers each.
    const kinds = new Set<string>();
    for (let i = 0; i < trees.length; i += 4) kinds.add(`${trees[i]},${Math.round(trees[i + 1]! * 2)}`);
    const s = this.read(kinds.size * 10);
    for (let i = 0; i < s.length; i += 10) stands.push({ species: s[i]!, height: s[i + 1]!, hertz: [s[i + 2]!, s[i + 3]!, s[i + 4]!], shape: [...s.slice(i + 5, i + 10)] });
    return {
      stands,
      /** Blows for a while. Four numbers for each tree: sway along x and z in metres at the top, limb bend, gust. */
      blow: (seconds: number) => this.read(this.checked(this.x.blow(id, seconds))),
    };
  }
}
