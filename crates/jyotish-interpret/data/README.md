# Classical Interpretation Reference Data

`classical_interpretations.json` is the deterministic reference dataset consumed by
`jyotish-interpret` (shared by REST, MCP, Web WASM, Desktop and Android FFI).

## Sources & Attribution

- **PyJHora language resources** — `src/jhora/lang/prediction_msgs_en.json`,
  `yoga_msgs_en.json`, `raja_yoga_msgs_en.json`, `dosha_msgs_en.json` from
  <https://github.com/naturalstupid/PyJHora> (AGPL-3.0, © Open Astro Technologies,
  USA / Sundar Sundaresan). Extract includes:
  - `planets_in_houses` (9 planets × 12 houses classical placement references)
  - `lord_of_a_house_joining_lord_of_another_house` (house-lord placement references)
  - `janma_raasi_1` (Moon-sign general tendencies, three sections per sign)
  - Yoga rule/result text (`yoga_msgs_en.json`, 284 classical yogas; `raja_yoga_msgs_en.json`, 3 Raja Yoga entries)
  - Dosha reference text (`dosha_msgs_en.json`, by-house / general references)
- **VedAstro** — sign metadata (`quality`, `element`, `lord`, `positive_trait`,
  `growth_area`, `body_part`, `purushartha`, `guna`, `constitution`, `direction`,
  `symbol`, `mode_of_rising`) adapted from `Library/Data/Enum/SignProperties.cs`
  in <https://github.com/VedAstro/VedAstro> (MIT License, © VedAstro.org).
- Original PyJHora notice: these classical reference excerpts are general in
  nature; the exact result must be judged with planetary dignity, strength,
  aspects, divisional charts and dasha. The Rust engine composes them with the
  actual chart context and does not present them as verdicts.

See the repository `NOTICE` and `THIRD_PARTY_NOTICES.md` files for full license
and attribution details.
