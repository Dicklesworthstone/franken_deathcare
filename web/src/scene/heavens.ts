/**
 * Where the sun and the moon stand, from the short series in the Astronomical Almanac: good to about
 * 0.02 degrees for the sun and 0.3 for the moon. In the scene +x is east and -z north, and `round` is
 * measured as scene/sky.ts does, in degrees from +z (south) toward +x.
 */
export interface Body {
  /** Degrees above the horizon. */
  height: number;
  round: number;
}
const rad = Math.PI / 180;
const [sin, cos] = [(d: number) => Math.sin(d * rad), (d: number) => Math.cos(d * rad)];

/** @param time seconds since 1970 */
export function heavens(time: number, latitude: number, longitude: number): { sun: Body; moon: Body & { lit: number } } {
  const n = time / 86400 + 2440587.5 - 2451545;
  const t = n / 36525;
  const tilt = 23.439 - 4e-7 * n;
  const sidereal = 280.46061837 + 360.98564736629 * n + longitude;
  const stand = (long: number, lat: number): Body => {
    const right = Math.atan2(sin(long) * cos(tilt) - Math.tan(lat * rad) * sin(tilt), cos(long)) / rad;
    const up = Math.asin(sin(lat) * cos(tilt) + cos(lat) * sin(tilt) * sin(long)) / rad;
    const hour = sidereal - right;
    const height = Math.asin(sin(latitude) * sin(up) + cos(latitude) * cos(up) * cos(hour)) / rad;
    // From the south toward the west.
    const west = Math.atan2(sin(hour), cos(hour) * sin(latitude) - Math.tan(up * rad) * cos(latitude)) / rad;
    return { height, round: -west };
  };
  const g = 357.528 + 0.9856003 * n;
  const sunLong = 280.46 + 0.9856474 * n + 1.915 * sin(g) + 0.02 * sin(2 * g);
  const long =
    218.32 + 481267.881 * t + 6.29 * sin(135 + 477198.87 * t) - 1.27 * sin(259.3 - 413335.36 * t) + 0.66 * sin(235.7 + 890534.22 * t) + 0.21 * sin(269.9 + 954397.74 * t) - 0.19 * sin(357.5 + 35999.05 * t) - 0.11 * sin(186.5 + 966404.03 * t);
  const lat = 5.13 * sin(93.3 + 483202.02 * t) + 0.28 * sin(228.2 + 960400.89 * t) - 0.28 * sin(318.3 + 6003.15 * t) - 0.17 * sin(217.6 - 407332.21 * t);
  const moon = stand(long, lat);
  // The moon is near enough that standing on the ground, not at its centre, lowers it by up to a degree.
  moon.height -= 0.951 * cos(moon.height);
  return { sun: stand(sunLong, 0), moon: { ...moon, lit: (1 - cos(lat) * cos(long - sunLong)) / 2 } };
}
