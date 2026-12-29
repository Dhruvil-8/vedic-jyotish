import LeanSpec
import JyotishCore

/-!
# Rust → Lean refinement proofs: exact core arithmetic

This file refines the Aeneas-translated `jyotish_core.exact` functions
`round_half_even_nat`, `civil_day_number`, and `balance_ymd_exact` against
the exact `Nat` specifications in `LeanSpec`.
-/

open Aeneas Aeneas.Std Result

set_option maxHeartbeats 1000000
set_option linter.unusedTactic false
set_option linter.unusedSimpArgs false

namespace JyotishRefinementCore

private theorem u64_val_zero : (0#u64 : Std.U64).val = 0 := by rfl
private theorem u64_val_one : (1#u64 : Std.U64).val = 1 := by rfl
private theorem u64_val_two : (2#u64 : Std.U64).val = 2 := by rfl

@[step]
theorem round_half_even_nat_spec (num den : Std.U64)
    (hden : 0 < den.val)
    (hden2 : den.val < 2^63)
    (hnum : num.val + 1 < 2^64) :
    jyotish_core.exact.round_half_even_nat num den
      ⦃ r => r.val = LeanSpec.roundHalfEvenNat num.val den.val ⦄ := by
  unfold jyotish_core.exact.round_half_even_nat
  unfold LeanSpec.roundHalfEvenNat LeanSpec.roundQuotRem
  step* by
    have hmax : U64.max = 18446744073709551615 := U64.max_eq
    have hv0 : (0#u64 : Std.U64).val = 0 := u64_val_zero
    have hv1 : (1#u64 : Std.U64).val = 1 := u64_val_one
    have hv2 : (2#u64 : Std.U64).val = 2 := u64_val_two
    first
    | omega
    | (have hmod : num.val % den.val < den.val := Nat.mod_lt num.val hden
       have hdiv : num.val / den.val ≤ num.val := Nat.div_le_self num.val den.val
       omega)
    | (
        try simp only [LeanSpec.roundHalfEvenNat, LeanSpec.roundQuotRem]
        simp only [UScalar.lt_equiv, UScalar.le_equiv, UScalar.eq_equiv] at *
        by_cases h1 : 2 * (num.val % den.val) < den.val
        · try simp only [ite_eq_left h1]
          omega
        · try simp only [ite_eq_right h1]
          by_cases h2lt : den.val < 2 * (num.val % den.val)
          · try simp only [ite_eq_left h2lt]
            omega
          · try simp only [ite_eq_right h2lt]
            by_cases h3 : (num.val / den.val) % 2 = 0
            · try simp only [ite_eq_left h3]
              omega
            · try simp only [ite_eq_right h3]
              omega)

@[step]
theorem civil_day_number_spec (year month day : Std.U64)
    (hy : 1 ≤ year.val)
    (hm1 : 1 ≤ month.val)
    (hm12 : month.val ≤ 12)
    (hd1 : 1 ≤ day.val)
    (hd31 : day.val ≤ 31)
    (hyear : year.val ≤ 1000000000) :
    jyotish_core.exact.civil_day_number year month day
      ⦃ r => r.val = LeanSpec.civilDayNumber year.val month.val day.val ⦄ := by
  unfold jyotish_core.exact.civil_day_number LeanSpec.civilDayNumber
  by_cases hm : month.val ≤ 2
  · have hleU : month ≤ 2#u64 := by
      rw [UScalar.le_equiv, u64_val_two]
      exact hm
    have hgtU : ¬ (month > 2#u64) := by
      simp only [gt_iff_lt, UScalar.lt_equiv, u64_val_two]
      omega
    have hgtN : ¬ (month.val > 2) := by omega
    simp only [ite_eq_left hleU, ite_eq_right hgtU,
      ite_eq_left hm, ite_eq_right hgtN]
    try dsimp only
    step* by
      have hmax : U64.max = 18446744073709551615 := U64.max_eq
      first
      | omega
      | (
          try simp only [UScalar.ofNatCore_val_eq] at *
          try simp only [← y_post]
          try simp only [← era_post]
          try simp only [← yoe_post]
          try simp only [← mp_post]
          try simp only [← i_post]
          try simp only [← i1_post]
          try simp only [← i2_post]
          try simp only [← i3_post]
          try simp only [← doy_post]
          try simp only [← i4_post]
          try simp only [← i5_post]
          try simp only [← i6_post]
          try simp only [← i7_post]
          try simp only [← i8_post]
          try simp only [← doe_post]
          try simp only [← i9_post]
          omega)
  · have hleU : ¬ (month ≤ 2#u64) := by
      rw [UScalar.le_equiv, u64_val_two]
      exact hm
    have hgtU : month > 2#u64 := by
      simp only [gt_iff_lt, UScalar.lt_equiv, u64_val_two]
      omega
    have hgtN : month.val > 2 := by omega
    simp only [ite_eq_right hleU, ite_eq_left hgtU,
      ite_eq_right hm, ite_eq_left hgtN]
    try dsimp only
    step* by
      have hmax : U64.max = 18446744073709551615 := U64.max_eq
      first
      | omega
      | (
          try simp only [UScalar.ofNatCore_val_eq] at *
          try simp only [← y_post]
          try simp only [← era_post]
          try simp only [← yoe_post]
          try simp only [← mp_post]
          try simp only [← i_post]
          try simp only [← i1_post]
          try simp only [← i2_post]
          try simp only [← i3_post]
          try simp only [← doy_post]
          try simp only [← i4_post]
          try simp only [← i5_post]
          try simp only [← i6_post]
          try simp only [← i7_post]
          try simp only [← i8_post]
          try simp only [← doe_post]
          try simp only [← i9_post]
          omega)

theorem balance_ymd_exact_spec
    (y1 m1 d1 y2 m2 d2 : Std.U64)
    (hy1 : 1 ≤ y1.val) (hm1 : 1 ≤ m1.val) (hm1' : m1.val ≤ 12)
    (hd1 : 1 ≤ d1.val) (hd1' : d1.val ≤ 31) (hy1hi : y1.val ≤ 1000000000)
    (hy2 : 1 ≤ y2.val) (hm2 : 1 ≤ m2.val) (hm2' : m2.val ≤ 12)
    (hd2 : 1 ≤ d2.val) (hd2' : d2.val ≤ 31) (hy2hi : y2.val ≤ 1000000000)
    (horder : LeanSpec.civilDayNumber y1.val m1.val d1.val ≤
              LeanSpec.civilDayNumber y2.val m2.val d2.val)
    (hno_mul : (LeanSpec.civilDayNumber y2.val m2.val d2.val -
                LeanSpec.civilDayNumber y1.val m1.val d1.val) * 1000000 < 2^64) :
    jyotish_core.exact.balance_ymd_exact y1 m1 d1 y2 m2 d2
      ⦃ r =>
        r.1.val =
          (LeanSpec.balanceYmd y1.val m1.val d1.val
            y2.val m2.val d2.val).1 ∧
        r.2.1.val =
          (LeanSpec.balanceYmd y1.val m1.val d1.val
            y2.val m2.val d2.val).2.1 ∧
        r.2.2.val =
          (LeanSpec.balanceYmd y1.val m1.val d1.val
            y2.val m2.val d2.val).2.2 ⦄ := by
  unfold jyotish_core.exact.balance_ymd_exact LeanSpec.balanceYmd
  unfold jyotish_core.exact.balance_ymd_exact.MICRO_DAYS_PER_DAY
  unfold jyotish_core.exact.balance_ymd_exact.SIDEREAL_YEAR_MICRO
  unfold LeanSpec.microDaysPerDay LeanSpec.siderealYearMicro
  dsimp only
  step*

end JyotishRefinementCore
