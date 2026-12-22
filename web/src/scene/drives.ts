/** The roads the vans take. web/works/src/van.rs drives them: engine and brakes, steering, springs. */
import { across, up, type P2 } from "./land";

/** From the crown of the street to the middle of the lane. Traffic keeps to the right. */
const LANE = 2.25;
const [main, second, third] = across as [number, number, number, number];
const [elm, oak] = up as [number, number, number];
/** Where each van stands between calls, in front of the receiving doors, facing east. */
export const stalls: P2[] = [[41, 26.6], [41, 22.9]];
/** The one-way drive past the receiving doors: in from the street at the first, out at the second. */
export const loop = { in: 13.5, out: 65.5 };
/** Lanes by the way they run. */
const [west, east] = [(z: number) => z - LANE, (z: number) => z + LANE];
const [north, south] = [(x: number) => x + LANE, (x: number) => x - LANE];

/** Where a van stops at each place, and which way in and out. */
export const stops: Record<string, P2> = {
  nursing: [-49, 22.4],
  hospice: [-33, -42.6],
  home: [-60, west(second) - 1.1],
  hospital: [-42, -108.4],
  examiner: [north(elm) + 1.1, -61],
};
/** Half the length of the drop-off drives in front of the three homes. */
export const SWEEP = 15;
/** How far a van slants across the kerb on its way into a drive or out of one, either side of the opening's middle. */
const SLANT = 1.3;

/** Corners of the drive to a place, or home from it. The first and last points are where the van stands. */
export function corners(place: string, back: boolean, van: number): P2[] {
  const stall = stalls[van % stalls.length]!;
  const [x, z] = stops[place]!;
  // Out of the loop is a half turn into the near lane, so the van first keeps well to the left. The
  // outer van moves over once it has passed the other.
  const leave: P2[] = [stall, [47, stall[1]], [57, 22], [loop.out, 22], [loop.out, west(main) + 0.4], [44, west(main)]];
  // In by the inner line; the outer van moves over before the stalls.
  const enter: P2[] = [[loop.in - SLANT, east(main)], [loop.in + SLANT, stalls[1]![1]], ...(stall === stalls[1] ? [] : ([[24, stalls[1]![1]], [33, stall[1]]] as P2[])), stall];
  const round = (street: number): P2[] => [[south(oak), west(street)], [south(oak), east(main)], ...enter];
  /** Into a drop-off drive from the street in front, and out of its other end. */
  const inTo = (street: number): P2[] => [[x + SWEEP + SLANT, west(street)], [x + SWEEP - SLANT, z], [x, z]];
  const outOf = (street: number, lane: number): P2[] => [[x, z], [x - SWEEP + SLANT, z], [x - SWEEP + (lane === 1 ? SLANT : -SLANT), lane === 1 ? east(street) : west(street)]];
  if (!back)
    switch (place) {
      case "nursing":
        return [...leave, ...inTo(main)];
      case "examiner":
        return [...leave, [north(elm), west(main)], [north(elm), z + 16], [x, z + 7], [x, z]];
      case "home":
        return [...leave, [north(elm), west(main)], [north(elm), west(second)], [x + 16, west(second)], [x + 7, z], [x, z]];
      case "hospice":
        return [...leave, [north(elm), west(main)], [north(elm), west(second)], ...inTo(second)];
      default:
        return [...leave, [north(elm), west(main)], [north(elm), west(third)], ...inTo(third)];
    }
  switch (place) {
    case "nursing":
      return [...outOf(main, 1), ...enter];
    case "examiner":
      return [[x, z], [x, z - 7], [north(elm), z - 16], [north(elm), west(third)], ...round(third)];
    case "home":
      return [[x, z], [x - 7, z], [x - 16, west(second)], ...round(second)];
    case "hospice":
      return [...outOf(second, 0), ...round(second)];
    default:
      return [...outOf(third, 0), ...round(third)];
  }
}
