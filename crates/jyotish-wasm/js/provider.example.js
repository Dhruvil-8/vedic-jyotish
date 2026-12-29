// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Example browser ephemeris provider backed by the `swisseph` npm
// package. Install it in your web project (`npm i swisseph`); the Rust
// engine stays unchanged.
//
// The provider must be synchronous. `swisseph`'s Node/WASM build is
// synchronous; if your Swiss build is async, pre-load the needed
// positions or expose a synchronous wrapper around a precomputed
// cache.
//
// Flags: SEFLG_SWIEPH | SEFLG_SIDEREAL | SEFLG_SPEED, with the
// Lahiri sidereal mode selected once. Adjust to match the profile you
// pass to the engine.

import swisseph from 'swisseph';

const SEFLG_SWIEPH = 2;
const SEFLG_SPEED = 256;
const SEFLG_SIDEREAL = 65536;
const SE_SIDM_LAHIRI = 1;
const FLAGS = SEFLG_SWIEPH | SEFLG_SIDEREAL | SEFLG_SPEED;

// Engine planet ids: 0=Sun..6=Saturn, 7=Rahu, 8=Ketu.
const BODY = [
  swisseph.SE_SUN,
  swisseph.SE_MOON,
  swisseph.SE_MARS,
  swisseph.SE_MERCURY,
  swisseph.SE_JUPITER,
  swisseph.SE_VENUS,
  swisseph.SE_SATURN,
  swisseph.SE_MEAN_NODE,
];

export function createSwissProvider(ephePath) {
  if (ephePath) swisseph.swe_set_ephe_path(ephePath);
  swisseph.swe_set_sid_mode(SE_SIDM_LAHIRI, 0, 0);

  function calc(jdUt, planet) {
    if (planet === 8) {
      const rahu = calc(jdUt, 7);
      return (rahu + 180) % 360;
    }
    const body = BODY[planet];
    if (body === undefined) throw new Error(`unknown planet ${planet}`);
    const result = swisseph.swe_calc_ut(jdUt, body, FLAGS);
    if (result.error) throw new Error(result.error);
    return result.longitude;
  }

  return {
    ayanamsa: 'Lahiri',
    nodeType: 'Mean',
    planetLongitude: calc,

    planetLongitudeAndSpeed(jdUt, planet) {
      if (planet === 8) {
        const [lon, speed] = this.planetLongitudeAndSpeed(jdUt, 7);
        return [(lon + 180) % 360, speed];
      }
      const body = BODY[planet];
      const result = swisseph.swe_calc_ut(jdUt, body, FLAGS);
      if (result.error) throw new Error(result.error);
      return [result.longitude, result.longitudeSpeed];
    },

    // Optional: exact houses for the profile ayanamsa. `hsys` is the
    // ASCII byte (80 = 'P' Placidus); swisseph wants the character.
    houses(jdUt, lat, lon, hsys) {
      const system = String.fromCharCode(hsys);
      const result = swisseph.swe_houses_ex(jdUt, FLAGS, lat, lon, system);
      if (result.error) throw new Error(result.error);
      return {
        ascendant: result.ascendant,
        mc: result.mc,
        cusps: result.house.slice(0, 12),
      };
    },

    // Optional: drik Hindu-rising rise/set. swisseph's rise_trans
    // signature differs by build; adapt the flags to your version.
    riseSetHindu(jdUt, body, rising, lat, lon, elevation) {
      const flags = rising
        ? swisseph.SE_CALC_RISE | 896
        : swisseph.SE_CALC_SET | 896;
      const result = swisseph.swe_rise_trans(
        jdUt,
        BODY[body],
        null,
        SEFLG_SWIEPH | 16,
        flags,
        [lon, lat, elevation],
        0,
        0,
      );
      if (result.error) return null;
      return result.time;
    },
  };
}
