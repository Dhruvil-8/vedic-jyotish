// SPDX-License-Identifier: AGPL-3.0-or-later
// Headless smoke test for the browser WASM adapter.
//
//   cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
//   wasm-bindgen --target nodejs --out-dir crates/jyotish-wasm/pkg-node \
//     target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
//   node crates/jyotish-wasm/js/smoke.mjs
//
// The provider below is deliberately a deterministic analytic stub.
// It proves that the Rust engine executes in WASM and that the JSON
// contract is intact. For parity-grade positions, pass a provider
// backed by swisseph JS (see provider.example.js).

import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const require = createRequire(import.meta.url);
const here = dirname(fileURLToPath(import.meta.url));
const { WasmEngine } = require(join(here, '..', 'pkg-node', 'jyotish_wasm.js'));

const J2000 = 2451545.0;

const provider = {
  planetLongitude(jdUt, planet) {
    const d = jdUt - J2000;
    const lon = [
      280.0 + 0.98564736 * d,
      100.0 + 13.176358 * d,
      50.0 + 0.524033 * d,
      120.0 + 1.383 * d,
      200.0 + 0.08309 * d,
      300.0 + 1.2 * d,
      330.0 + 0.03344 * d,
      20.0 - 0.05295 * d,
      200.0 - 0.05295 * d,
    ][planet];
    if (!Number.isFinite(lon)) throw new Error(`unknown planet ${planet}`);
    return ((lon % 360) + 360) % 360;
  },
};

const engine = new WasmEngine(provider);
const request = {
  birth_data: {
    date: '01/01/1990',
    time: '12:34',
    city: 'Delhi',
    lat: 28.6139,
    lon: 77.209,
    timezone_offset_hours: 5.5,
  },
  profile: { ayanamsa: 'Lahiri', node_type: 'Mean' },
};

const out = JSON.parse(engine.chartRasi(JSON.stringify(request)));
if (!out.ascendant || !out.planetary_table || !out.houses) {
  throw new Error('chart/rasi response is missing the hosted shape');
}

// Optional capability: a provider that supplies houses must produce
// the exact ascendant used by the native Swiss oracle.
const exactProvider = {
  ...provider,
  houses() {
    return {
      ascendant: 355.888558,
      mc: 0,
      cusps: Array.from({ length: 12 }, (_, i) => (355.888558 + i * 30) % 360),
    };
  },
};
const exactEngine = new WasmEngine(exactProvider);
const exact = JSON.parse(exactEngine.chartRasi(JSON.stringify(request)));
if (Math.abs(exact.ascendant.degree - 355.888558) > 1e-6) {
  throw new Error(`houses capability was not used: ${exact.ascendant.degree}`);
}

const panchanga = JSON.parse(
  engine.panchanga(
    JSON.stringify({
      date: '01/01/1990',
      time: '12:34',
      lat: 23.1885131,
      lon: 75.7716562,
      timezone_offset_hours: 5.5,
      place_name: 'Ujjain',
    }),
  ),
);
if (!panchanga.vedic_time || !panchanga.vedic_time.prahar_name) {
  throw new Error('panchanga response is missing vedic_time');
}

console.log(
  JSON.stringify(
    {
      version: engine.version(),
      endpoints: engine.endpoints().length,
      ascendant_fallback: out.ascendant,
      ascendant_exact: exact.ascendant,
      has_houses: exactEngine.hasHouses(),
      has_rise_set: exactEngine.hasRiseSet(),
      planets: out.planetary_table.length,
      houses: out.houses.length,
      panchanga: {
        sunrise: panchanga.sunrise,
        sunset: panchanga.sunset,
        vedic_time: panchanga.vedic_time,
      },
    },
    null,
    2,
  ),
);
