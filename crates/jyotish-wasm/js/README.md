# Browser adapter quick start

Build the Rust engine to WASM and generate the JS bindings:

```bash
rustup target add wasm32-unknown-unknown
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir crates/jyotish-wasm/pkg \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
```

Then in your web project:

```js
import init, { WasmEngine } from './jyotish-wasm/pkg/jyotish_wasm.js';
import { createSwissProvider } from './jyotish-wasm/js/provider.example.js';

await init();
const engine = new WasmEngine(createSwissProvider('/ephe'));

const chart = JSON.parse(engine.chartFull(JSON.stringify({
  birth_data: {
    date: '01/01/1990', time: '12:34', city: 'Delhi',
    lat: 28.6139, lon: 77.209, timezone_offset_hours: 5.5,
  },
  profile: { ayanamsa: 'Lahiri', node_type: 'Mean' },
})));
console.log(chart.ascendant, chart.planetary_table);
```

The provider contract is documented in `src/lib.rs` and
[`docs/PLATFORMS.md`](../../../docs/PLATFORMS.md). Missing optional
methods (`houses`, `riseSetHindu`, speeds) fall back to the engine's
documented approximations; `planetLongitude` is required.

`panchanga` defaults to the PyJHora/Jagannatha Hora Hindu-rising sunrise
(exact Swiss `swe_rise_trans`) and returns a `vedic_time` block. Pass
`"rise_set_mode": "apparent"` for the civil upper-limb convention.

## Headless check

```bash
wasm-bindgen --target nodejs --out-dir crates/jyotish-wasm/pkg-node \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
node crates/jyotish-wasm/js/smoke.mjs
```

The smoke test uses an analytic provider; it verifies the WASM module
loads, the engine dispatches, and the JSON shape is intact. It is not
an ephemeris-parity test.

## Data

The Rust engine does not bundle `.se1` files. Point the JS provider at
the Swiss data it already uses (the `swisseph` package's data
directory), or ship the 1800–2399 subset (`sepl_18.se1`,
`semo_18.se1`, ~1.8 MB) and set `swe_set_ephe_path`.
