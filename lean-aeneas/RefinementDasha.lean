import LeanSpec
import JyotishCore

/-!
# Rust → Lean refinement proofs for exact dasha arithmetic

Connects the Aeneas-translated Rust functions in `JyotishCore.lean`
(namespace `jyotish_core.exact_dasha`) to the `LeanSpec` model.
-/

open Aeneas Aeneas.Std Result

namespace JyotishRefinementDasha

set_option maxHeartbeats 1000000

/-! ## Saturating subtraction helper -/

theorem saturating_sub_val (x y : Std.U64) :
    (core.num.U64.saturating_sub x y).val = x.val - y.val := by
  unfold core.num.U64.saturating_sub UScalar.saturating_sub
  have hx := x.hBounds
  simp only [UScalar.val, BitVec.toNat_ofNat, UScalarTy.numBits]
  omega

@[step]
theorem lift_saturating_sub_spec (x y : Std.U64) :
    Std.lift (core.num.U64.saturating_sub x y)
      ⦃ r => r.val = x.val - y.val ⦄ := by
  unfold Std.lift
  simp only [Std.WP.spec_ok]
  rw [saturating_sub_val]

theorem add_mul_mod9 (a b s i : Nat) :
    (a + b + s * (i % 9)) % 9 = (a + b + s * i) % 9 := by
  have hmul : s * (i % 9) % 9 = s * i % 9 := by
    rw [Nat.mul_mod s (i % 9) 9, Nat.mul_mod s i 9, Nat.mod_mod]
  calc (a + b + s * (i % 9)) % 9
      = ((a + b) + s * (i % 9)) % 9 := rfl
    _ = ((a + b) % 9 + (s * (i % 9)) % 9) % 9 := Nat.add_mod _ _ 9
    _ = ((a + b) % 9 + (s * i) % 9) % 9 := by rw [hmul]
    _ = ((a + b) + s * i) % 9 := (Nat.add_mod _ _ 9).symm
    _ = (a + b + s * i) % 9 := rfl

theorem U64.max_eq : U64.max = 18446744073709551615 := by
  norm_num [U64.max, U64.numBits, UScalarTy.numBits]

theorem antardhasa_shift_le_8 (opt : Nat) : LeanSpec.antardhasaShift opt ≤ 8 := by
  unfold LeanSpec.antardhasaShift
  split_ifs <;> omega

theorem antardhasa_step_le_8 (opt : Nat) : LeanSpec.antardhasaStep opt ≤ 8 := by
  unfold LeanSpec.antardhasaStep
  split_ifs <;> omega

/-! ## Seed-lord tables -/

@[step]
theorem tithi_seed_lord_spec (t : Std.U64) :
    jyotish_core.exact_dasha.tithi_seed_lord t
      ⦃ r => r.val = LeanSpec.tithiSeedLord t.val ⦄ := by
  unfold jyotish_core.exact_dasha.tithi_seed_lord LeanSpec.tithiSeedLord
  split
  all_goals first
    | (simp only [Aeneas.Std.WP.spec_ok]; decide)
    | (simp only [Aeneas.Std.WP.spec_ok]
       simp only [UScalar.eq_equiv, UScalar.val, UScalarTy.numBits,
         BitVec.toNat_ofNat] at *
       norm_num at *
       split
       all_goals first | decide | omega)

@[step]
theorem karana_seed_lord_spec (k : Std.U64) :
    jyotish_core.exact_dasha.karana_seed_lord k
      ⦃ r => r.val = LeanSpec.karanaSeedLord k.val ⦄ := by
  unfold jyotish_core.exact_dasha.karana_seed_lord LeanSpec.karanaSeedLord
  step*

@[step]
theorem yoga_seed_lord_spec (y : Std.U64) :
    jyotish_core.exact_dasha.yoga_seed_lord y
      ⦃ r => r.val = LeanSpec.yogaSeedLord y.val ⦄ := by
  unfold jyotish_core.exact_dasha.yoga_seed_lord LeanSpec.yogaSeedLord
  step
  step
  rw [← i_post, ← i1_post]
  split
  all_goals simp only [Aeneas.Std.WP.spec_ok]
  all_goals first
    | decide
    | (simp only [UScalar.eq_equiv, UScalar.val, UScalarTy.numBits,
         BitVec.toNat_ofNat] at *
       norm_num at *
       split
       all_goals first | decide | omega)

theorem event_seed_lord_spec (kind index : Std.U64) :
    jyotish_core.exact_dasha.event_seed_lord kind index
      ⦃ r => r.val = LeanSpec.eventSeedLord kind.val index.val ⦄ := by
  unfold jyotish_core.exact_dasha.event_seed_lord LeanSpec.eventSeedLord
  step*
  simp only [UScalar.eq_equiv, UScalar.val, UScalarTy.numBits] at *
  norm_num at *
  simp_all

/-! ## Lord positions and ids -/

@[step]
theorem lord_pos_of_nak_spec (nak : Std.U64) :
    jyotish_core.exact_dasha.lord_pos_of_nak nak
      ⦃ r => r.val = LeanSpec.lordPosOfNak nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.lord_pos_of_nak LeanSpec.lordPosOfNak
  step*

@[step]
theorem lord_id_of_pos_spec (lord_pos : Std.U64) :
    jyotish_core.exact_dasha.lord_id_of_pos lord_pos
      ⦃ r => r.val = LeanSpec.lordIdOfPos lord_pos.val ⦄ := by
  unfold jyotish_core.exact_dasha.lord_id_of_pos LeanSpec.lordIdOfPos
  step
  rw [← i_post]
  split
  all_goals simp only [Aeneas.Std.WP.spec_ok]
  all_goals first
    | decide
    | (simp only [UScalar.eq_equiv, UScalar.val, UScalarTy.numBits,
         BitVec.toNat_ofNat] at *
       norm_num at *
       split
       all_goals first | decide | omega)

theorem lord_id_of_nak_spec (nak : Std.U64) :
    jyotish_core.exact_dasha.lord_id_of_nak nak
      ⦃ r => r.val = LeanSpec.lordIdOfNak nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.lord_id_of_nak LeanSpec.lordIdOfNak
  step*

@[step]
theorem md_years_milli_spec (lord_pos : Std.U64) :
    jyotish_core.exact_dasha.md_years_milli lord_pos
      ⦃ r => r.val = LeanSpec.mdYearsMilli lord_pos.val ⦄ := by
  unfold jyotish_core.exact_dasha.md_years_milli LeanSpec.mdYearsMilli
  step
  rw [← i_post]
  split
  all_goals simp only [Aeneas.Std.WP.spec_ok]
  all_goals first
    | decide
    | (simp only [UScalar.eq_equiv, UScalar.val, UScalarTy.numBits,
         BitVec.toNat_ofNat] at *
       norm_num at *
       split
       all_goals first | decide | omega)

/-! ## Antardhasa options -/

@[step]
theorem antardhasa_shift_spec (opt : Std.U64) :
    jyotish_core.exact_dasha.antardhasa_shift opt
      ⦃ r => r.val = LeanSpec.antardhasaShift opt.val ⦄ := by
  unfold jyotish_core.exact_dasha.antardhasa_shift LeanSpec.antardhasaShift
  step*

@[step]
theorem antardhasa_step_spec (opt : Std.U64) :
    jyotish_core.exact_dasha.antardhasa_step opt
      ⦃ r => r.val = LeanSpec.antardhasaStep opt.val ⦄ := by
  unfold jyotish_core.exact_dasha.antardhasa_step LeanSpec.antardhasaStep
  step*

theorem antardhasa_pos_spec (opt md_pos i : Std.U64) :
    jyotish_core.exact_dasha.antardhasa_pos opt md_pos i
      ⦃ r => r.val = LeanSpec.antardhasaPos opt.val md_pos.val i.val ⦄ := by
  unfold jyotish_core.exact_dasha.antardhasa_pos LeanSpec.antardhasaPos
  step*
  · have h1 : i1.val < 9 := by
      rw [i1_post]; exact Nat.mod_lt _ (by decide : 0 < 9)
    have h2 : i2.val ≤ 8 := by
      rw [i2_post]; exact antardhasa_shift_le_8 _
    have hM := U64.max_eq
    omega
  · have h4 : i4.val ≤ 8 := by
      rw [i4_post]; exact antardhasa_step_le_8 _
    have h5 : i5.val ≤ 8 := by
      rw [i5_post]
      have := Nat.mod_lt i.val (by decide : 0 < 9)
      omega
    have h6 : i4.val * i5.val ≤ 64 := by
      have := Nat.mul_le_mul h4 h5
      omega
    have hM := U64.max_eq
    omega
  · have h1 : i1.val < 9 := by
      rw [i1_post]; exact Nat.mod_lt _ (by decide : 0 < 9)
    have h2 : i2.val ≤ 8 := by
      rw [i2_post]; exact antardhasa_shift_le_8 _
    have h4 : i4.val ≤ 8 := by
      rw [i4_post]; exact antardhasa_step_le_8 _
    have h5 : i5.val ≤ 8 := by
      rw [i5_post]
      have := Nat.mod_lt i.val (by decide : 0 < 9)
      omega
    have h3 : i3.val ≤ 16 := by
      rw [i3_post]; omega
    have h6 : i6.val ≤ 64 := by
      rw [i6_post]
      have := Nat.mul_le_mul h4 h5
      omega
    have hM := U64.max_eq
    omega
  · rw [r_post, i7_post, i3_post, i6_post, i1_post, i2_post, i4_post, i5_post]
    exact add_mul_mod9 _ _ _ _

/-! ## Nakshatra boundaries, remaining degrees and balance -/

@[step]
theorem nak_idx_milli_spec (lon_milli : Std.U64)
    (h : lon_milli.val * 108 < 2^64) :
    jyotish_core.exact_dasha.nak_idx_milli lon_milli
      ⦃ r => r.val = LeanSpec.nakIdx lon_milli.val ⦄ := by
  unfold jyotish_core.exact_dasha.nak_idx_milli LeanSpec.nakIdx
    LeanSpec.padaIdx LeanSpec.circleMilli
  step*

@[step]
theorem nak_end_milli_spec (nak : Std.U64)
    (h1 : nak.val + 1 < 2^64) (h2 : (nak.val + 1) * 360000 < 2^64) :
    jyotish_core.exact_dasha.nak_end_milli nak
      ⦃ r => r.val = LeanSpec.nakEndMilli nak.val ⦄ := by
  unfold jyotish_core.exact_dasha.nak_end_milli LeanSpec.nakEndMilli
  step*

@[step]
theorem remaining_milli_spec (moon_milli : Std.U64)
    (hm : moon_milli.val < 360000)
    (h108 : moon_milli.val * 108 < 2^64) :
    jyotish_core.exact_dasha.remaining_milli moon_milli
      ⦃ r => r.val = LeanSpec.remainingMilli moon_milli.val ⦄ := by
  unfold jyotish_core.exact_dasha.remaining_milli LeanSpec.remainingMilli
  step
  have hi_lt : i.val < 27 := by
    rw [i_post]
    exact LeanSpec.nakIdx_lt hm
  have h1 : i.val + 1 < 2^64 := by omega
  have h2 : (i.val + 1) * 360000 < 2^64 := by
    have hle : i.val + 1 ≤ 27 := by omega
    calc (i.val + 1) * 360000 ≤ 27 * 360000 :=
          Nat.mul_le_mul_right 360000 hle
      _ < 2^64 := by norm_num
  step
  rw [saturating_sub_val, i1_post, i_post]

theorem balance_milli_years_spec (moon_milli : Std.U64)
    (hm : moon_milli.val < 360000)
    (h108 : moon_milli.val * 108 < 2^64) :
    jyotish_core.exact_dasha.balance_milli_years moon_milli
      ⦃ r => r.val = LeanSpec.balanceMilliYears moon_milli.val ⦄ := by
  unfold jyotish_core.exact_dasha.balance_milli_years LeanSpec.balanceMilliYears
  step
  have hrem : i.val * 27 ≤ 360000 := by
    rw [i_post]
    exact LeanSpec.remainingMilli_mul27_le hm
  have h25v : (27#u64 : Std.U64).val = 27 := by decide
  have h27max : i.val * (27#u64 : Std.U64).val ≤ U64.max := by
    rw [U64.max_eq, h25v]
    omega
  step
  have h1_le : i1.val ≤ 360000 := by
    rw [i1_post]
    exact hrem
  step
  step
  step
  have h4_le : i4.val ≤ 20000 := by
    rw [i4_post]
    exact LeanSpec.mdYearsMilli_le_20000 i3.val
  have hmulmax : i1.val * i4.val ≤ U64.max := by
    rw [U64.max_eq]
    have := Nat.mul_le_mul h1_le h4_le
    omega
  step
  step
  rw [r_post, i5_post, i4_post, i3_post, i2_post, i1_post, i_post]

end JyotishRefinementDasha
