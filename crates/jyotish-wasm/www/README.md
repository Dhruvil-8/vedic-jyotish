# Browser demo

Build the WASM package (see `../js/README.md`) and serve this crate's
directory with any static server:

```bash
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir crates/jyotish-wasm/pkg \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
python -m http.server 8080 --directory crates/jyotish-wasm
# open http://localhost:8080/www/
```

The demo uses an analytic provider so it runs without Swiss data. To
use a real ephemeris, import `js/provider.example.js` and pass its
provider to `new WasmEngine(provider)`.
