/-!
# Longevity Classification (Three Pairs, Balarishta, Lifespan Range)

Pure-integer Lean 4 mirror of the classical Jaimini three-pairs longevity
method (`Alpayu=0`, `Madhyayu=1`, `Poornayu=2`) and base Pindayu/Nisargayu tables.
-/

namespace LeanSpecFull.Longevity

/-- Sign modality: `0 = Chara (movable)`, `1 = Sthira (fixed)`, `2 = Dwiswabhava (dual)`. -/
def modality (sign : Nat) : Nat := sign % 3

/-- Classical Jaimini three-pairs combination rule:
- Same modality: Chara+Chara → Poornayu(2), Sthira+Sthira → Alpayu(0), Dual+Dual → Madhyayu(1)
- Chara+Sthira (or vice versa) → Madhyayu(1)
- Chara+Dual (or vice versa) → Alpayu(0)
- Sthira+Dual (or vice versa) → Poornayu(2). -/
def pairLongevity (s1 s2 : Nat) : Nat :=
  match modality s1, modality s2 with
  | 0, 0 => 2
  | 1, 1 => 0
  | 2, 2 => 1
  | 0, 1 | 1, 0 => 1
  | 0, 2 | 2, 0 => 0
  | _, _ => 2

theorem pairLongevity_lt_3 (a b : Nat) : pairLongevity a b < 3 := by
  unfold pairLongevity modality
  have ha : a % 3 < 3 := Nat.mod_lt _ (by decide)
  have hb : b % 3 < 3 := Nat.mod_lt _ (by decide)
  match a % 3, b % 3, ha, hb with
  | 0, 0, _, _ | 0, 1, _, _ | 0, 2, _, _
  | 1, 0, _, _ | 1, 1, _, _ | 1, 2, _, _
  | 2, 0, _, _ | 2, 1, _, _ | 2, 2, _, _ => decide

theorem pairLongevity_symm (a b : Nat) : pairLongevity a b = pairLongevity b a := by
  unfold pairLongevity modality
  have ha : a % 3 < 3 := Nat.mod_lt _ (by decide)
  have hb : b % 3 < 3 := Nat.mod_lt _ (by decide)
  match a % 3, b % 3, ha, hb with
  | 0, 0, _, _ | 0, 1, _, _ | 0, 2, _, _
  | 1, 0, _, _ | 1, 1, _, _ | 1, 2, _, _
  | 2, 0, _, _ | 2, 1, _, _ | 2, 2, _, _ => rfl

/-- Majority-of-three classification; when all three differ (`0,1,2`), the
caller-supplied `tiebreak` selects the result. (The Python all-equal crash
is not represented: the equal branches return the shared class directly.) -/
def classifyThreePairs (p1 p2 p3 tiebreak : Nat) : Nat :=
  if p1 == p2 then p1 % 3
  else if p1 == p3 then p1 % 3
  else if p2 == p3 then p2 % 3
  else tiebreak % 3

theorem classifyThreePairs_lt_3 (p1 p2 p3 tb : Nat) :
    classifyThreePairs p1 p2 p3 tb < 3 := by
  unfold classifyThreePairs
  by_cases h1 : (p1 == p2) = true
  · simp [h1]; omega
  · by_cases h2 : (p1 == p3) = true
    · simp [h1, h2]; omega
    · by_cases h3 : (p2 == p3) = true
      · simp [h1, h2, h3]; omega
      · simp [h1, h2, h3]; omega

/-- All-equal case returns that exact class cleanly (no Python Counter
`dict_keys[0]` crash). -/
theorem classifyThreePairs_all_equal (c tb : Nat) (hc : c < 3) :
    classifyThreePairs c c c tb = c := by
  unfold classifyThreePairs
  simp; omega

/-- Rust/PyJHora `life_span_classification` three-pairs rule: all equal or
two equal choose the majority; when all three differ, use pair 1
(Lagna-Moon) only if the Moon is in the Lagna sign or its 7th, otherwise
use pair 2 (Lagna-Hora Lagna). -/
def classifyLifeSpan (g0 g1 g2 : Nat) (moonInLagnaOr7th : Bool) : Nat :=
  let tiebreak := if moonInLagnaOr7th then g1 else g2
  classifyThreePairs g0 g1 g2 tiebreak

theorem classifyLifeSpan_lt_3 (g0 g1 g2 : Nat) (m : Bool) :
    classifyLifeSpan g0 g1 g2 m < 3 :=
  classifyThreePairs_lt_3 g0 g1 g2 _

example : classifyLifeSpan 0 1 2 true = 1 := by decide
example : classifyLifeSpan 0 1 2 false = 2 := by decide

/-- Classical Pindayu maximum years (Sun..Saturn: 19, 25, 15, 12, 15, 21, 20; sum = 127). -/
def pindayuMaxYears (planet : Nat) : Nat :=
  match planet with
  | 0 => 19 | 1 => 25 | 2 => 15 | 3 => 12 | 4 => 15 | 5 => 21 | 6 => 20 | _ => 0

theorem pindayu_sum_127 :
    (List.range 7).foldl (fun acc p => acc + pindayuMaxYears p) 0 = 127 := by decide

/-- Classical Nisargayu maximum years (Sun..Saturn: 20, 1, 2, 9, 18, 20, 50; sum = 120). -/
def nisargayuMaxYears (planet : Nat) : Nat :=
  match planet with
  | 0 => 20 | 1 => 1 | 2 => 2 | 3 => 9 | 4 => 18 | 5 => 20 | 6 => 50 | _ => 0

theorem nisargayu_sum_120 :
    (List.range 7).foldl (fun acc p => acc + nisargayuMaxYears p) 0 = 120 := by decide

end LeanSpecFull.Longevity
