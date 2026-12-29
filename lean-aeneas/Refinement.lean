import LeanSpec
import JyotishCore

/-!
# Rust → Lean refinement proofs

This file proves that the Aeneas-translated pure-integer Rust functions in
`JyotishCore.lean` refine the machine-checked `LeanSpec` model.

The first proved batch covers:
* panchanga indices (`tithi_idx_milli`, `yoga_idx_milli`, `karana_idx_milli`)
* Vimshottari lord position (`lord_pos_of_nak`)
* antardhasa option tables (`antardhasa_shift`, `antardhasa_step`)
* nakshatra boundaries (`nak_start_milli`, `nak_end_milli`)

Remaining target programs in `JyotishCore.lean` (varga dispatcher, event seed
tables, civil-day/balance, Vimshottari balance) are still to be proved.
-/

open Aeneas Aeneas.Std Result

namespace JyotishRefinement

theorem tithi_idx_milli_spec (sun moon : Std.U64)
    (hs : sun.val < 360000) (hm : moon.val < 360000) :
    jyotish_core.exact.tithi_idx_milli sun moon
      ⦃ r => r.val = LeanSpec.tithiIdx sun.val moon.val ⦄ := by
  unfold jyotish_core.exact.tithi_idx_milli LeanSpec.tithiIdx
  step*

theorem yoga_idx_milli_spec (sun moon : Std.U64)
    (hs : sun.val < 360000) (hm : moon.val < 360000) :
    jyotish_core.exact.yoga_idx_milli sun moon
      ⦃ r => r.val = LeanSpec.yogaIdx sun.val moon.val ⦄ := by
  unfold jyotish_core.exact.yoga_idx_milli LeanSpec.yogaIdx
  step*

theorem karana_idx_milli_spec (sun moon : Std.U64)
    (hs : sun.val < 360000) (hm : moon.val < 360000) :
    jyotish_core.exact.karana_idx_milli sun moon
      ⦃ r => r.val = LeanSpec.karanaIdx sun.val moon.val ⦄ := by
  unfold jyotish_core.exact.karana_idx_milli LeanSpec.karanaIdx
  step*

theorem lord_pos_of_nak_spec (nak : Std.U64) :
    jyotish_core.exact_dasha.lord_pos_of_nak nak
      ⦃ r => r.val = LeanSpec.lordPosOfNak nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.lord_pos_of_nak LeanSpec.lordPosOfNak
  step*

theorem antardhasa_shift_spec (opt : Std.U64) :
    jyotish_core.exact_dasha.antardhasa_shift opt
      ⦃ r => r.val = LeanSpec.antardhasaShift opt.val ⦄ := by
  unfold jyotish_core.exact_dasha.antardhasa_shift LeanSpec.antardhasaShift
  step*

theorem antardhasa_step_spec (opt : Std.U64) :
    jyotish_core.exact_dasha.antardhasa_step opt
      ⦃ r => r.val = LeanSpec.antardhasaStep opt.val ⦄ := by
  unfold jyotish_core.exact_dasha.antardhasa_step LeanSpec.antardhasaStep
  step*

theorem nak_start_milli_spec (nak : Std.U64)
    (h : nak.val * 360000 < 2^64) :
    jyotish_core.exact_dasha.nak_start_milli nak
      ⦃ r => r.val = LeanSpec.nakStartMilli nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.nak_start_milli LeanSpec.nakStartMilli
  step*

theorem nak_end_milli_spec (nak : Std.U64)
    (h1 : nak.val + 1 < 2^64) (h2 : (nak.val + 1) * 360000 < 2^64) :
    jyotish_core.exact_dasha.nak_end_milli nak
      ⦃ r => r.val = LeanSpec.nakEndMilli nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.nak_end_milli LeanSpec.nakEndMilli
  step*

end JyotishRefinement
