import LeanSpec
import JyotishCore

/-!
# Refinement proofs for the varga sign functions

This file connects the Aeneas-translated Rust functions in
`JyotishCore.lean` (`jyotish_core.exact`) to their `Nat` specification in
`LeanSpec.lean`:

* `navamsa_start_milli`  ↔ `LeanSpec.navamsaStart`
* `varga_sign_in_sign_milli` ↔ `LeanSpec.vargaSign`
* `varga_sign_lon_milli` ↔ `LeanSpec.vargaSignLon`

## Arithmetic/overflow preconditions

The Rust code uses checked `u64` arithmetic, so Aeneas' weakest-precondition
semantics requires showing every intermediate operation stays below `2^64`.
For `varga_sign_lon_milli` this is automatic: the longitude is first reduced
modulo `360_000`, then divided/modulo `30_000`, so the degree passed to the
dispatcher is `< 30_000` and every multiplied factor is at most `150`.

For the standalone `varga_sign_in_sign_milli` theorem we therefore assume the
natural in-sign domain `deg_milli.val < 30000`.  This implies all products
`deg_milli * factor` (factor in `{2,3,4,5,6,7,8,9,10,11,12,16,20,24,27,40,45,
60,81,108,144,150}`) are at most `29999 * 150 < 2^64`, and all additions are
between small remainders (`< 12`) and segment indices (`< 150`).  Without such
a bound, e.g. `deg_milli = 2^64 - 1` and `factor = 2` makes segment computation
overflow and return a failure, so the refinement statement is conditional on
the no-overflow domain.

The factor match in the translated dispatcher is on `Std.U64` literal
patterns; to keep elaboration predictable we isolate each branch by a `rfl`
equation lemma (`varga_eq_*`) and expose the small lookup tables and checked
segment arithmetic through named helpers with `@[step]` specifications.
-/

open Aeneas Aeneas.Std Result
open Aeneas.Std.WP

namespace JyotishRefinementVarga

set_option maxHeartbeats 1000000
set_option maxRecDepth 4096
set_option linter.unusedVariables false
set_option linter.unusedTactic false

/-! ## Named helpers for reusable pieces of the varga computation -/

/-- Unfolded closure helper: checked `(deg * k) / 30000`. -/
private def segDo (deg k : Std.U64) : Result Std.U64 := do
  let i ← deg * k
  i / 30000#u64

@[step]
private theorem segDo_spec (deg k : Std.U64)
    (hprod : deg.val * k.val ≤ 4500000) :
    segDo deg k ⦃ r => r.val = (deg.val * k.val) / 30000 ∧ r.val ≤ 150 ⦄ := by
  unfold segDo
  step*

/-- Shared even/odd branch helper for the D2/D6/D24/D40 parity starts. -/
private def pick (x a b : Std.U64) : Result Std.U64 :=
  if x = 0#u64 then ok a else ok b

@[step]
private theorem pick_spec (x a b : Std.U64) (ha : a.val < 12) (hb : b.val < 12) :
    pick x a b ⦃ r =>
      r.val = (if x.val = 0 then a.val else b.val) ∧ r.val < 12 ⦄ := by
  unfold pick
  by_cases h : x = 0#u64
  · rw [ite_eq_left h, WP.spec_ok]
    have hv : x.val = 0 := by
      have := congrArg UScalar.val h
      simpa using this
    simp [hv, ha]
  · rw [ite_eq_right h, WP.spec_ok]
    have hv : x.val ≠ 0 := by
      intro hv0
      apply h
      apply UScalar.eq_of_val_eq
      simpa using hv0
    simp [hv, hb]

/-- D7/D10-style parity start: either the sign itself, or `(s + k) % 12`. -/
private def startIf (x s k : Std.U64) : Result Std.U64 :=
  if x = 0#u64 then ok s else do
    let i1 ← s + k
    i1 % 12#u64

@[step]
private theorem startIf_spec (x s k : Std.U64)
    (hs : s.val < 12) (_hk : k.val ≤ 8) (hsum : s.val + k.val < 2 ^ 64) :
    startIf x s k ⦃ r =>
      r.val = (if x.val = 0 then s.val else (s.val + k.val) % 12) ∧
        r.val < 12 ⦄ := by
  unfold startIf
  by_cases h : x = 0#u64
  · rw [ite_eq_left h, WP.spec_ok]
    have hv : x.val = 0 := by
      have := congrArg UScalar.val h
      simpa using this
    simp [hv, hs]
  · rw [ite_eq_right h]
    have hv : x.val ≠ 0 := by
      intro hv0
      apply h
      apply UScalar.eq_of_val_eq
      simpa using hv0
    step*
    all_goals simp_all
    all_goals omega

/-- Three-entry U64 lookup table (D3/D8/D16/D20/D45). -/
private def table3 (x a b c : Std.U64) : Result Std.U64 :=
  match x with
  | 0#uscalar => ok a
  | 1#uscalar => ok b
  | _ => ok c

@[step]
private theorem table3_spec (x a b c : Std.U64)
    (hx : x.val < 3) (ha : a.val < 12) (hb : b.val < 12) (hc : c.val < 12) :
    table3 x a b c ⦃ r =>
      r.val = (match x.val with | 0 => a.val | 1 => b.val | _ => c.val) ∧
        r.val < 12 ⦄ := by
  have hcases : x.val = 0 ∨ x.val = 1 ∨ x.val = 2 := by omega
  rcases hcases with h | h | h
  · have hx0 : x = 0#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table3 0#u64 a b c = ok a := by with_unfolding_all rfl
    rw [hx0, hm, WP.spec_ok]
    simp [ha]
  · have hx1 : x = 1#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table3 1#u64 a b c = ok b := by with_unfolding_all rfl
    rw [hx1, hm, WP.spec_ok]
    simp [hb]
  · have hx2 : x = 2#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table3 2#u64 a b c = ok c := by with_unfolding_all rfl
    rw [hx2, hm, WP.spec_ok]
    simp [hc]

/-- Four-entry U64 lookup table (D4/D27). -/
private def table4 (x a b c d : Std.U64) : Result Std.U64 :=
  match x with
  | 0#uscalar => ok a
  | 1#uscalar => ok b
  | 2#uscalar => ok c
  | _ => ok d

@[step]
private theorem table4_spec (x a b c d : Std.U64)
    (hx : x.val < 4) (ha : a.val < 12) (hb : b.val < 12)
    (hc : c.val < 12) (hd : d.val < 12) :
    table4 x a b c d ⦃ r =>
      r.val = (match x.val with
        | 0 => a.val | 1 => b.val | 2 => c.val | _ => d.val) ∧
        r.val < 12 ⦄ := by
  have hcases : x.val = 0 ∨ x.val = 1 ∨ x.val = 2 ∨ x.val = 3 := by omega
  rcases hcases with h | h | h | h
  · have hx0 : x = 0#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table4 0#u64 a b c d = ok a := by with_unfolding_all rfl
    rw [hx0, hm, WP.spec_ok]
    simp [ha]
  · have hx1 : x = 1#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table4 1#u64 a b c d = ok b := by with_unfolding_all rfl
    rw [hx1, hm, WP.spec_ok]
    simp [hb]
  · have hx2 : x = 2#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table4 2#u64 a b c d = ok c := by with_unfolding_all rfl
    rw [hx2, hm, WP.spec_ok]
    simp [hc]
  · have hx3 : x = 3#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table4 3#u64 a b c d = ok d := by with_unfolding_all rfl
    rw [hx3, hm, WP.spec_ok]
    simp [hd]

/-- Five-entry U64 lookup table (D5 odd/even sequences). -/
private def table5 (x a b c d e : Std.U64) : Result Std.U64 :=
  match x with
  | 0#uscalar => ok a
  | 1#uscalar => ok b
  | 2#uscalar => ok c
  | 3#uscalar => ok d
  | _ => ok e

@[step]
private theorem table5_spec (x a b c d e : Std.U64)
    (hx : x.val < 5) (ha : a.val < 12) (hb : b.val < 12)
    (hc : c.val < 12) (hd : d.val < 12) (he : e.val < 12) :
    table5 x a b c d e ⦃ r =>
      r.val = (match x.val with
        | 0 => a.val | 1 => b.val | 2 => c.val | 3 => d.val | _ => e.val) ∧
        r.val < 12 ⦄ := by
  have hcases : x.val = 0 ∨ x.val = 1 ∨ x.val = 2 ∨ x.val = 3 ∨ x.val = 4 := by omega
  rcases hcases with h | h | h | h | h
  · have hx0 : x = 0#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table5 0#u64 a b c d e = ok a := by with_unfolding_all rfl
    rw [hx0, hm, WP.spec_ok]
    simp [ha]
  · have hx1 : x = 1#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table5 1#u64 a b c d e = ok b := by with_unfolding_all rfl
    rw [hx1, hm, WP.spec_ok]
    simp [hb]
  · have hx2 : x = 2#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table5 2#u64 a b c d e = ok c := by with_unfolding_all rfl
    rw [hx2, hm, WP.spec_ok]
    simp [hc]
  · have hx3 : x = 3#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table5 3#u64 a b c d e = ok d := by with_unfolding_all rfl
    rw [hx3, hm, WP.spec_ok]
    simp [hd]
  · have hx4 : x = 4#u64 := UScalar.eq_of_val_eq (by simpa using h)
    have hm : table5 4#u64 a b c d e = ok e := by with_unfolding_all rfl
    rw [hx4, hm, WP.spec_ok]
    simp [he]

/-! ## Navamsa start sign -/

/-- `navamsa_start_milli` refines `LeanSpec.navamsaStart` for every `u64`
(only a remainder by `4` and a match occur, so there is no overflow). -/
@[step]
theorem navamsa_start_milli_spec (sign : Std.U64) :
    jyotish_core.exact.navamsa_start_milli sign
      ⦃ r => r.val = LeanSpec.navamsaStart sign.val ∧ r.val < 12 ⦄ := by
  unfold jyotish_core.exact.navamsa_start_milli LeanSpec.navamsaStart
  step
  have hcases : sign.val % 4 = 0 ∨ sign.val % 4 = 1 ∨ sign.val % 4 = 2 ∨ sign.val % 4 = 3 := by omega
  rcases hcases with h | h | h | h
  · have hi : i = 0#u64 := by
      apply UScalar.eq_of_val_eq
      simp [i_post, h]
    rw [hi, h]
    change WP.spec (ok 0#u64) (fun r => r.val = 0 ∧ r.val < 12)
    rw [WP.spec_ok]
    simp
  · have hi : i = 1#u64 := by
      apply UScalar.eq_of_val_eq
      simp [i_post, h]
    rw [hi, h]
    change WP.spec (ok 9#u64) (fun r => r.val = 9 ∧ r.val < 12)
    rw [WP.spec_ok]
    simp
  · have hi : i = 2#u64 := by
      apply UScalar.eq_of_val_eq
      simp [i_post, h]
    rw [hi, h]
    change WP.spec (ok 6#u64) (fun r => r.val = 6 ∧ r.val < 12)
    rw [WP.spec_ok]
    simp
  · have hi : i = 3#u64 := by
      apply UScalar.eq_of_val_eq
      simp [i_post, h]
    rw [hi, h]
    change WP.spec (ok 3#u64) (fun r => r.val = 3 ∧ r.val < 12)
    rw [WP.spec_ok]
    simp

/-- The closure helper `seg(f) = (deg_milli * f) / 30000` refines
`LeanSpec.segIdx`.  The multiplication is checked `u64`, hence the explicit
no-overflow hypothesis. -/
theorem varga_seg_spec (factor deg_milli : Std.U64)
    (hmul : factor.val * deg_milli.val < 2 ^ 64) :
    jyotish_core.exact.varga_sign_in_sign_milli.closure.Insts.CoreOpsFunctionFnTupleU64U64.call
        factor deg_milli
      ⦃ r => r.val = LeanSpec.segIdx deg_milli.val factor.val ⦄ := by
  unfold jyotish_core.exact.varga_sign_in_sign_milli.closure.Insts.CoreOpsFunctionFnTupleU64U64.call
    LeanSpec.segIdx
  step*
private theorem varga_eq_2 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 2#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let g ← segDo deg_milli 2#u64
        if i = 0#u64
        then let i1 ← 2#u64 * s
             let i2 ← i1 + g
             i2 % 12#u64
        else
          if g = 0#u64
          then let i1 ← 2#u64 * s
               let i2 ← i1 + 1#u64
               i2 % 12#u64
          else let i1 ← 2#u64 * s
               i1 % 12#u64
      ) := by
  rfl

private theorem varga_eq_3 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 3#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 3#u64
        let i2 ← i1 % 3#u64
        let i3 ←
          table3 i2 0#u64 4#u64 8#u64
        let i4 ← s + i3
        i4 % 12#u64
      ) := by
  rfl

private theorem varga_eq_4 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 4#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 4#u64
        let i2 ← i1 % 4#u64
        let i3 ←
          table4 i2 0#u64 3#u64 6#u64 9#u64
        let i4 ← s + i3
        i4 % 12#u64
      ) := by
  rfl

private theorem varga_eq_5 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 5#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 5#u64
        let g ← i1 % 5#u64
        if i = 0#u64
        then
          table5 g 0#u64 10#u64 8#u64 2#u64 6#u64
        else
          table5 g 1#u64 5#u64 11#u64 9#u64 7#u64
      ) := by
  rfl

private theorem varga_eq_6 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 6#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← pick i 0#u64 6#u64
        let i2 ← segDo deg_milli 6#u64
        let i3 ← i1 + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_7 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 7#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let s1 ← startIf i s 6#u64
        let i1 ← segDo deg_milli 7#u64
        let i2 ← s1 + i1
        i2 % 12#u64
      ) := by
  rfl

private theorem varga_eq_8 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 8#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 3#u64
        let start ←
          table3 i1 0#u64 8#u64 4#u64
        let i2 ← segDo deg_milli 8#u64
        let i3 ← start + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_9 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 9#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← jyotish_core.exact.navamsa_start_milli s
        let i2 ← segDo deg_milli 9#u64
        let i3 ← i1 + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_10 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 10#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let start ← startIf i s 8#u64
        let i1 ← segDo deg_milli 10#u64
        let i2 ← start + i1
        i2 % 12#u64
      ) := by
  rfl

private theorem varga_eq_11 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 11#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 12#u64
        let i2 ← 12#u64 - i1
        let i3 ← i2 % 12#u64
        let i4 ← segDo deg_milli 11#u64
        let i5 ← i3 + i4
        i5 % 12#u64
      ) := by
  rfl

private theorem varga_eq_12 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 12#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 12#u64
        let i2 ← s + i1
        i2 % 12#u64
      ) := by
  rfl

private theorem varga_eq_16 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 16#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 3#u64
        let start ←
          table3 i1 0#u64 4#u64 8#u64
        let i2 ← segDo deg_milli 16#u64
        let i3 ← start + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_20 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 20#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 3#u64
        let start ←
          table3 i1 0#u64 8#u64 4#u64
        let i2 ← segDo deg_milli 20#u64
        let i3 ← start + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_24 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 24#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← pick i 4#u64 3#u64
        let i2 ← segDo deg_milli 24#u64
        let i3 ← i1 + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_27 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 27#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 4#u64
        let start ←
          table4 i1 0#u64 3#u64 6#u64 9#u64
        let i2 ← segDo deg_milli 27#u64
        let i3 ← start + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_30 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 30#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        if i = 0#u64
        then
          if deg_milli < 5000#u64
          then ok 0#u64
          else
            if deg_milli < 10000#u64
            then ok 10#u64
            else
              if deg_milli < 18000#u64
              then ok 8#u64
              else if deg_milli < 25000#u64
                   then ok 2#u64
                   else ok 6#u64
        else
          if deg_milli < 5000#u64
          then ok 1#u64
          else
            if deg_milli < 12000#u64
            then ok 5#u64
            else
              if deg_milli < 20000#u64
              then ok 11#u64
              else if deg_milli < 25000#u64
                   then ok 9#u64
                   else ok 7#u64
      ) := by
  rfl

private theorem varga_eq_40 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 40#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← pick i 0#u64 6#u64
        let i2 ← segDo deg_milli 40#u64
        let i3 ← i1 + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_45 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 45#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s % 3#u64
        let start ←
          table3 i1 0#u64 4#u64 8#u64
        let i2 ← segDo deg_milli 45#u64
        let i3 ← start + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_60 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 60#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 60#u64
        let i2 ← s + i1
        i2 % 12#u64
      ) := by
  rfl

private theorem varga_eq_81 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 81#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← s * 81#u64
        let i2 ← segDo deg_milli 81#u64
        let i3 ← i1 + i2
        i3 % 12#u64
      ) := by
  rfl

private theorem varga_eq_108 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 108#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← deg_milli * 9#u64
        let seg9 ← i1 / 30000#u64
        let i2 ← jyotish_core.exact.navamsa_start_milli s
        let i3 ← i2 + seg9
        let s9 ← i3 % 12#u64
        let d9 ← i1 % 30000#u64
        let i4 ← d9 * 12#u64
        let seg12 ← i4 / 30000#u64
        let i5 ← s9 + seg12
        i5 % 12#u64
      ) := by
  rfl

private theorem varga_eq_144 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 144#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← deg_milli * 12#u64
        let seg12a ← i1 / 30000#u64
        let i2 ← s + seg12a
        let s12 ← i2 % 12#u64
        let d12 ← i1 % 30000#u64
        let i3 ← d12 * 12#u64
        let seg12b ← i3 / 30000#u64
        let i4 ← s12 + seg12b
        i4 % 12#u64
      ) := by
  rfl

private theorem varga_eq_150 (sign_idx deg_milli : Std.U64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli 150#u64 =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        let i1 ← segDo deg_milli 150#u64
        let i2 ← s + i1
        i2 % 12#u64
      ) := by
  rfl

/-- Fallback branch: if the factor is not one of the translated literals,
the Rust dispatcher returns the reduced sign index. -/
private theorem varga_eq_default (sign_idx deg_milli factor : Std.U64)
    (h2 : factor ≠ 2#u64)
    (h3 : factor ≠ 3#u64)
    (h4 : factor ≠ 4#u64)
    (h5 : factor ≠ 5#u64)
    (h6 : factor ≠ 6#u64)
    (h7 : factor ≠ 7#u64)
    (h8 : factor ≠ 8#u64)
    (h9 : factor ≠ 9#u64)
    (h10 : factor ≠ 10#u64)
    (h11 : factor ≠ 11#u64)
    (h12 : factor ≠ 12#u64)
    (h16 : factor ≠ 16#u64)
    (h20 : factor ≠ 20#u64)
    (h24 : factor ≠ 24#u64)
    (h27 : factor ≠ 27#u64)
    (h30 : factor ≠ 30#u64)
    (h40 : factor ≠ 40#u64)
    (h45 : factor ≠ 45#u64)
    (h60 : factor ≠ 60#u64)
    (h81 : factor ≠ 81#u64)
    (h108 : factor ≠ 108#u64)
    (h144 : factor ≠ 144#u64)
    (h150 : factor ≠ 150#u64) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli factor =
      (do
        let s ← sign_idx % 12#u64
        let i ← s % 2#u64
        ok s) := by
  unfold jyotish_core.exact.varga_sign_in_sign_milli
  split
  · exact absurd (by with_unfolding_all rfl) h2
  · exact absurd (by with_unfolding_all rfl) h3
  · exact absurd (by with_unfolding_all rfl) h4
  · exact absurd (by with_unfolding_all rfl) h5
  · exact absurd (by with_unfolding_all rfl) h6
  · exact absurd (by with_unfolding_all rfl) h7
  · exact absurd (by with_unfolding_all rfl) h8
  · exact absurd (by with_unfolding_all rfl) h9
  · exact absurd (by with_unfolding_all rfl) h10
  · exact absurd (by with_unfolding_all rfl) h11
  · exact absurd (by with_unfolding_all rfl) h12
  · exact absurd (by with_unfolding_all rfl) h16
  · exact absurd (by with_unfolding_all rfl) h20
  · exact absurd (by with_unfolding_all rfl) h24
  · exact absurd (by with_unfolding_all rfl) h27
  · exact absurd (by with_unfolding_all rfl) h30
  · exact absurd (by with_unfolding_all rfl) h40
  · exact absurd (by with_unfolding_all rfl) h45
  · exact absurd (by with_unfolding_all rfl) h60
  · exact absurd (by with_unfolding_all rfl) h81
  · exact absurd (by with_unfolding_all rfl) h108
  · exact absurd (by with_unfolding_all rfl) h144
  · exact absurd (by with_unfolding_all rfl) h150
  · rfl

/-- Shared cleanup for a selected factor branch. -/
macro "finish_varga" : tactic =>
  `(tactic| (
    step*
    all_goals simp_all [UScalar.eq_equiv, LeanSpec.vargaSign,
      LeanSpec.segIdx,
      LeanSpec.navamsaStart,
      LeanSpec.d2Sign, LeanSpec.d3Sign, LeanSpec.d3Offset,
      LeanSpec.d4Sign, LeanSpec.d4Start, LeanSpec.d4Offset,
      LeanSpec.d5Sign, LeanSpec.d5Odd, LeanSpec.d5Even,
      LeanSpec.d6Sign, LeanSpec.d6Start,
      LeanSpec.d7Sign, LeanSpec.d7Start,
      LeanSpec.d8Sign, LeanSpec.d8Start,
      LeanSpec.d9Sign, LeanSpec.d10Sign,
      LeanSpec.d11Sign, LeanSpec.d11Start,
      LeanSpec.d12Sign, LeanSpec.d12Start,
      LeanSpec.d16Sign, LeanSpec.d16Start,
      LeanSpec.d20Sign, LeanSpec.d20Start,
      LeanSpec.d24Sign, LeanSpec.d24Start,
      LeanSpec.d27Sign, LeanSpec.d27Start,
      LeanSpec.d30SignOdd, LeanSpec.d30SignEven,
      LeanSpec.d40Sign, LeanSpec.d40Start,
      LeanSpec.d45Sign, LeanSpec.d45Start,
      LeanSpec.d60Sign, LeanSpec.d60Start,
      LeanSpec.d81Sign, LeanSpec.d108Sign, LeanSpec.d144Sign,
      LeanSpec.d150UniformSign]
    all_goals first | rfl | omega | (split_ifs <;> omega) | scalar_tac
  ))

/-- `varga_sign_in_sign_milli` refines `LeanSpec.vargaSign` provided the
in-sign degree is below 30 degrees (`30000` milli-degrees), which guarantees
that all `deg_milli * factor` multiplications fit in `u64`. -/
theorem varga_sign_in_sign_milli_spec
    (sign_idx deg_milli factor : Std.U64)
    (hdeg : deg_milli.val < 30000) :
    jyotish_core.exact.varga_sign_in_sign_milli sign_idx deg_milli factor
      ⦃ r => r.val = LeanSpec.vargaSign sign_idx.val deg_milli.val factor.val ⦄ := by
  by_cases h2 : factor.val = 2
  · have hf : factor = 2#u64 := UScalar.eq_of_val_eq (by simpa using h2)
    rw [hf, varga_eq_2]
    finish_varga
  · by_cases h3 : factor.val = 3
    · have hf : factor = 3#u64 := UScalar.eq_of_val_eq (by simpa using h3)
      rw [hf, varga_eq_3]
      finish_varga
    · by_cases h4 : factor.val = 4
      · have hf : factor = 4#u64 := UScalar.eq_of_val_eq (by simpa using h4)
        rw [hf, varga_eq_4]
        finish_varga
      · by_cases h5 : factor.val = 5
        · have hf : factor = 5#u64 := UScalar.eq_of_val_eq (by simpa using h5)
          rw [hf, varga_eq_5]
          finish_varga
        · by_cases h6 : factor.val = 6
          · have hf : factor = 6#u64 := UScalar.eq_of_val_eq (by simpa using h6)
            rw [hf, varga_eq_6]
            finish_varga
          · by_cases h7 : factor.val = 7
            · have hf : factor = 7#u64 := UScalar.eq_of_val_eq (by simpa using h7)
              rw [hf, varga_eq_7]
              finish_varga
            · by_cases h8 : factor.val = 8
              · have hf : factor = 8#u64 := UScalar.eq_of_val_eq (by simpa using h8)
                rw [hf, varga_eq_8]
                finish_varga
              · by_cases h9 : factor.val = 9
                · have hf : factor = 9#u64 := UScalar.eq_of_val_eq (by simpa using h9)
                  rw [hf, varga_eq_9]
                  finish_varga
                · by_cases h10 : factor.val = 10
                  · have hf : factor = 10#u64 := UScalar.eq_of_val_eq (by simpa using h10)
                    rw [hf, varga_eq_10]
                    finish_varga
                  · by_cases h11 : factor.val = 11
                    · have hf : factor = 11#u64 := UScalar.eq_of_val_eq (by simpa using h11)
                      rw [hf, varga_eq_11]
                      finish_varga
                    · by_cases h12 : factor.val = 12
                      · have hf : factor = 12#u64 := UScalar.eq_of_val_eq (by simpa using h12)
                        rw [hf, varga_eq_12]
                        finish_varga
                      · by_cases h16 : factor.val = 16
                        · have hf : factor = 16#u64 := UScalar.eq_of_val_eq (by simpa using h16)
                          rw [hf, varga_eq_16]
                          finish_varga
                        · by_cases h20 : factor.val = 20
                          · have hf : factor = 20#u64 := UScalar.eq_of_val_eq (by simpa using h20)
                            rw [hf, varga_eq_20]
                            finish_varga
                          · by_cases h24 : factor.val = 24
                            · have hf : factor = 24#u64 := UScalar.eq_of_val_eq (by simpa using h24)
                              rw [hf, varga_eq_24]
                              finish_varga
                            · by_cases h27 : factor.val = 27
                              · have hf : factor = 27#u64 := UScalar.eq_of_val_eq (by simpa using h27)
                                rw [hf, varga_eq_27]
                                finish_varga
                              · by_cases h30 : factor.val = 30
                                · have hf : factor = 30#u64 := UScalar.eq_of_val_eq (by simpa using h30)
                                  rw [hf, varga_eq_30]
                                  finish_varga
                                · by_cases h40 : factor.val = 40
                                  · have hf : factor = 40#u64 := UScalar.eq_of_val_eq (by simpa using h40)
                                    rw [hf, varga_eq_40]
                                    finish_varga
                                  · by_cases h45 : factor.val = 45
                                    · have hf : factor = 45#u64 := UScalar.eq_of_val_eq (by simpa using h45)
                                      rw [hf, varga_eq_45]
                                      finish_varga
                                    · by_cases h60 : factor.val = 60
                                      · have hf : factor = 60#u64 := UScalar.eq_of_val_eq (by simpa using h60)
                                        rw [hf, varga_eq_60]
                                        finish_varga
                                      · by_cases h81 : factor.val = 81
                                        · have hf : factor = 81#u64 := UScalar.eq_of_val_eq (by simpa using h81)
                                          rw [hf, varga_eq_81]
                                          finish_varga
                                        · by_cases h108 : factor.val = 108
                                          · have hf : factor = 108#u64 := UScalar.eq_of_val_eq (by simpa using h108)
                                            rw [hf, varga_eq_108]
                                            finish_varga
                                          · by_cases h144 : factor.val = 144
                                            · have hf : factor = 144#u64 := UScalar.eq_of_val_eq (by simpa using h144)
                                              rw [hf, varga_eq_144]
                                              finish_varga
                                            · by_cases h150 : factor.val = 150
                                              · have hf : factor = 150#u64 := UScalar.eq_of_val_eq (by simpa using h150)
                                                rw [hf, varga_eq_150]
                                                finish_varga
                                              · have hf2u : factor ≠ 2#u64 := by
                                                  intro hfe
                                                  apply h2
                                                  simpa using congrArg UScalar.val hfe
                                                have hf3u : factor ≠ 3#u64 := by
                                                  intro hfe
                                                  apply h3
                                                  simpa using congrArg UScalar.val hfe
                                                have hf4u : factor ≠ 4#u64 := by
                                                  intro hfe
                                                  apply h4
                                                  simpa using congrArg UScalar.val hfe
                                                have hf5u : factor ≠ 5#u64 := by
                                                  intro hfe
                                                  apply h5
                                                  simpa using congrArg UScalar.val hfe
                                                have hf6u : factor ≠ 6#u64 := by
                                                  intro hfe
                                                  apply h6
                                                  simpa using congrArg UScalar.val hfe
                                                have hf7u : factor ≠ 7#u64 := by
                                                  intro hfe
                                                  apply h7
                                                  simpa using congrArg UScalar.val hfe
                                                have hf8u : factor ≠ 8#u64 := by
                                                  intro hfe
                                                  apply h8
                                                  simpa using congrArg UScalar.val hfe
                                                have hf9u : factor ≠ 9#u64 := by
                                                  intro hfe
                                                  apply h9
                                                  simpa using congrArg UScalar.val hfe
                                                have hf10u : factor ≠ 10#u64 := by
                                                  intro hfe
                                                  apply h10
                                                  simpa using congrArg UScalar.val hfe
                                                have hf11u : factor ≠ 11#u64 := by
                                                  intro hfe
                                                  apply h11
                                                  simpa using congrArg UScalar.val hfe
                                                have hf12u : factor ≠ 12#u64 := by
                                                  intro hfe
                                                  apply h12
                                                  simpa using congrArg UScalar.val hfe
                                                have hf16u : factor ≠ 16#u64 := by
                                                  intro hfe
                                                  apply h16
                                                  simpa using congrArg UScalar.val hfe
                                                have hf20u : factor ≠ 20#u64 := by
                                                  intro hfe
                                                  apply h20
                                                  simpa using congrArg UScalar.val hfe
                                                have hf24u : factor ≠ 24#u64 := by
                                                  intro hfe
                                                  apply h24
                                                  simpa using congrArg UScalar.val hfe
                                                have hf27u : factor ≠ 27#u64 := by
                                                  intro hfe
                                                  apply h27
                                                  simpa using congrArg UScalar.val hfe
                                                have hf30u : factor ≠ 30#u64 := by
                                                  intro hfe
                                                  apply h30
                                                  simpa using congrArg UScalar.val hfe
                                                have hf40u : factor ≠ 40#u64 := by
                                                  intro hfe
                                                  apply h40
                                                  simpa using congrArg UScalar.val hfe
                                                have hf45u : factor ≠ 45#u64 := by
                                                  intro hfe
                                                  apply h45
                                                  simpa using congrArg UScalar.val hfe
                                                have hf60u : factor ≠ 60#u64 := by
                                                  intro hfe
                                                  apply h60
                                                  simpa using congrArg UScalar.val hfe
                                                have hf81u : factor ≠ 81#u64 := by
                                                  intro hfe
                                                  apply h81
                                                  simpa using congrArg UScalar.val hfe
                                                have hf108u : factor ≠ 108#u64 := by
                                                  intro hfe
                                                  apply h108
                                                  simpa using congrArg UScalar.val hfe
                                                have hf144u : factor ≠ 144#u64 := by
                                                  intro hfe
                                                  apply h144
                                                  simpa using congrArg UScalar.val hfe
                                                have hf150u : factor ≠ 150#u64 := by
                                                  intro hfe
                                                  apply h150
                                                  simpa using congrArg UScalar.val hfe
                                                rw [varga_eq_default sign_idx deg_milli factor hf2u hf3u hf4u hf5u hf6u hf7u hf8u hf9u hf10u hf11u hf12u hf16u hf20u hf24u hf27u hf30u hf40u hf45u hf60u hf81u hf108u hf144u hf150u]
                                                finish_varga


/-- `varga_sign_lon_milli` refines `LeanSpec.vargaSignLon` for all `u64`
longitudes and factors; reducing modulo `360_000` supplies the `< 30000`
degree bound needed by the dispatcher theorem. -/
theorem varga_sign_lon_milli_spec (lon_milli factor : Std.U64) :
    jyotish_core.exact.varga_sign_lon_milli lon_milli factor
      ⦃ r => r.val = LeanSpec.vargaSignLon lon_milli.val factor.val ⦄ := by
  unfold jyotish_core.exact.varga_sign_lon_milli LeanSpec.vargaSignLon
  repeat step
  have hi : i.val = lon_milli.val % 360000 / 30000 := by
    rw [i_post, lon_post]
  have hi1 : i1.val = lon_milli.val % 360000 % 30000 := by
    rw [i1_post, lon_post]
  have hdeg : i1.val < 30000 := by
    rw [hi1]
    omega
  refine WP.spec_mono (varga_sign_in_sign_milli_spec i i1 factor hdeg) ?_
  intro r hr
  rw [← hi, ← hi1]
  exact hr

end JyotishRefinementVarga
