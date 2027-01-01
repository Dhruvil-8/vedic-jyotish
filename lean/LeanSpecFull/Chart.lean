/-!
# Chart Extensions: Arudhas, Argala, Karakas, Rasi Drishti, Ekadhipatya Sodhana

Pure-integer Lean 4 mirror of the Jaimini & Ashtakavarga reduction formulas
in `crates/jyotish-chart/src/`.
-/

namespace LeanSpecFull.Chart

/-- Classical fixed sign lord `0..=6` (Sun=0, Moon=1, Mars=2, Merc=3, Jup=4, Ven=5, Sat=6). -/
def fixedSignLord (sign : Nat) : Nat :=
  match sign % 12 with
  | 0 | 7 => 2
  | 1 | 6 => 5
  | 2 | 5 => 3
  | 3 => 1
  | 4 => 0
  | 8 | 11 => 4
  | _ => 6

theorem fixedSignLord_lt_7 (s : Nat) : fixedSignLord s < 7 := by
  unfold fixedSignLord
  have h : s % 12 < 12 := Nat.mod_lt _ (by decide)
  match s % 12, h with
  | 0, _ | 1, _ | 2, _ | 3, _ | 4, _ | 5, _
  | 6, _ | 7, _ | 8, _ | 9, _ | 10, _ | 11, _ => decide

/-- Relative house distance `0..=11` from `base` sign to `target` sign. -/
def relDist (base target : Nat) : Nat :=
  (target % 12 + 12 - base % 12) % 12

theorem relDist_lt_12 (b t : Nat) : relDist b t < 12 := by
  unfold relDist
  omega

/-- Classical Jaimini Bhava Arudha (`A1..A12`) with the 1st/7th house exception
(if computed arudha lands in the 1st or 7th from the house, shift by +9 = 10th house from it). -/
def arudhaSign (houseSign lordSign : Nat) : Nat :=
  let h := houseSign % 12
  let d := relDist h lordSign
  let raw := (lordSign % 12 + d) % 12
  if raw == h || raw == (h + 6) % 12 then
    (raw + 9) % 12
  else
    raw

theorem arudhaSign_lt_12 (h l : Nat) : arudhaSign h l < 12 := by
  unfold arudhaSign
  dsimp only
  split <;> exact Nat.mod_lt _ (by decide)

/-- Classical Jaimini exception invariant: an arudha can never land in the 1st or 7th
from its own house sign! -/
theorem arudhaSign_not_1st_or_7th (h l : Nat) :
    arudhaSign h l ≠ h % 12 ∧ arudhaSign h l ≠ (h % 12 + 6) % 12 := by
  unfold arudhaSign
  dsimp only
  by_cases cond : (((l % 12 + relDist (h % 12) l) % 12 == h % 12) ||
                   ((l % 12 + relDist (h % 12) l) % 12 == (h % 12 + 6) % 12)) = true
  · rw [ite_eq_left cond]
    have hcases := Bool.or_eq_true_iff.mp cond
    rcases hcases with h1 | h2
    · have heq := beq_iff_eq.mp h1
      rw [heq]; constructor <;> omega
    · have heq := beq_iff_eq.mp h2
      rw [heq]; constructor <;> omega
  · rw [ite_eq_right cond]
    have hbf : (((l % 12 + relDist (h % 12) l) % 12 == h % 12) ||
                ((l % 12 + relDist (h % 12) l) % 12 == (h % 12 + 6) % 12)) = false :=
      Bool.eq_false_iff.mpr cond
    have hb := Bool.or_eq_false_iff.mp hbf
    constructor
    · intro heq; have h := hb.1; rw [heq] at h; simp at h
    · intro heq; have h := hb.2; rw [heq] at h; simp at h

/-- Primary Argala houses (0-based offsets from house: 2nd=1, 4th=3, 5th=4, 11th=10). -/
def isPrimaryArgala (offset : Nat) : Bool :=
  match offset % 12 with
  | 1 | 3 | 4 | 10 => true
  | _ => false

/-- Virodhargala (obstruction) houses: 12th=11 obstructs 2nd, 10th=9 obstructs 4th, 3rd=2 obstructs 11th. -/
def virodhargalaOf (offset : Nat) : Option Nat :=
  match offset % 12 with
  | 1 => some 11
  | 3 => some 9
  | 10 => some 2
  | 4 => some 8
  | _ => none

/-- Jaimini Rasi Drishti (sign aspect): movable aspects fixed (except adjacent),
fixed aspects movable (except adjacent), dual aspects the other 3 dual signs. -/
def rasiAspects (fromSign toSign : Nat) : Bool :=
  let a := fromSign % 12
  let b := toSign % 12
  if a == b then false
  else match a % 3 with
  | 0 => b % 3 == 1 && b != (a + 1) % 12
  | 1 => b % 3 == 0 && b != (a + 11) % 12
  | _ => b % 3 == 2

/-- Rasi Drishti is irreflexive (no sign aspects itself). -/
theorem rasiAspects_irrefl (s : Nat) : rasiAspects s s = false := by
  unfold rasiAspects
  simp

/-- Rasi Drishti is symmetric for every pair of signs! -/
theorem rasiAspects_symm (a b : Nat) : rasiAspects a b = rasiAspects b a := by
  unfold rasiAspects
  have ha : a % 12 < 12 := Nat.mod_lt _ (by decide)
  have hb : b % 12 < 12 := Nat.mod_lt _ (by decide)
  generalize a % 12 = x at ha ⊢
  generalize b % 12 = y at hb ⊢
  match x, y, ha, hb with
  | 0,0,_ ,_ | 0,1,_ ,_ | 0,2,_ ,_ | 0,3,_ ,_ | 0,4,_ ,_ | 0,5,_ ,_ | 0,6,_ ,_ | 0,7,_ ,_ | 0,8,_ ,_ | 0,9,_ ,_ | 0,10,_ ,_ | 0,11,_ ,_
  | 1,0,_ ,_ | 1,1,_ ,_ | 1,2,_ ,_ | 1,3,_ ,_ | 1,4,_ ,_ | 1,5,_ ,_ | 1,6,_ ,_ | 1,7,_ ,_ | 1,8,_ ,_ | 1,9,_ ,_ | 1,10,_ ,_ | 1,11,_ ,_
  | 2,0,_ ,_ | 2,1,_ ,_ | 2,2,_ ,_ | 2,3,_ ,_ | 2,4,_ ,_ | 2,5,_ ,_ | 2,6,_ ,_ | 2,7,_ ,_ | 2,8,_ ,_ | 2,9,_ ,_ | 2,10,_ ,_ | 2,11,_ ,_
  | 3,0,_ ,_ | 3,1,_ ,_ | 3,2,_ ,_ | 3,3,_ ,_ | 3,4,_ ,_ | 3,5,_ ,_ | 3,6,_ ,_ | 3,7,_ ,_ | 3,8,_ ,_ | 3,9,_ ,_ | 3,10,_ ,_ | 3,11,_ ,_
  | 4,0,_ ,_ | 4,1,_ ,_ | 4,2,_ ,_ | 4,3,_ ,_ | 4,4,_ ,_ | 4,5,_ ,_ | 4,6,_ ,_ | 4,7,_ ,_ | 4,8,_ ,_ | 4,9,_ ,_ | 4,10,_ ,_ | 4,11,_ ,_
  | 5,0,_ ,_ | 5,1,_ ,_ | 5,2,_ ,_ | 5,3,_ ,_ | 5,4,_ ,_ | 5,5,_ ,_ | 5,6,_ ,_ | 5,7,_ ,_ | 5,8,_ ,_ | 5,9,_ ,_ | 5,10,_ ,_ | 5,11,_ ,_
  | 6,0,_ ,_ | 6,1,_ ,_ | 6,2,_ ,_ | 6,3,_ ,_ | 6,4,_ ,_ | 6,5,_ ,_ | 6,6,_ ,_ | 6,7,_ ,_ | 6,8,_ ,_ | 6,9,_ ,_ | 6,10,_ ,_ | 6,11,_ ,_
  | 7,0,_ ,_ | 7,1,_ ,_ | 7,2,_ ,_ | 7,3,_ ,_ | 7,4,_ ,_ | 7,5,_ ,_ | 7,6,_ ,_ | 7,7,_ ,_ | 7,8,_ ,_ | 7,9,_ ,_ | 7,10,_ ,_ | 7,11,_ ,_
  | 8,0,_ ,_ | 8,1,_ ,_ | 8,2,_ ,_ | 8,3,_ ,_ | 8,4,_ ,_ | 8,5,_ ,_ | 8,6,_ ,_ | 8,7,_ ,_ | 8,8,_ ,_ | 8,9,_ ,_ | 8,10,_ ,_ | 8,11,_ ,_
  | 9,0,_ ,_ | 9,1,_ ,_ | 9,2,_ ,_ | 9,3,_ ,_ | 9,4,_ ,_ | 9,5,_ ,_ | 9,6,_ ,_ | 9,7,_ ,_ | 9,8,_ ,_ | 9,9,_ ,_ | 9,10,_ ,_ | 9,11,_ ,_
  | 10,0,_ ,_ | 10,1,_ ,_ | 10,2,_ ,_ | 10,3,_ ,_ | 10,4,_ ,_ | 10,5,_ ,_ | 10,6,_ ,_ | 10,7,_ ,_ | 10,8,_ ,_ | 10,9,_ ,_ | 10,10,_ ,_ | 10,11,_ ,_
  | 11,0,_ ,_ | 11,1,_ ,_ | 11,2,_ ,_ | 11,3,_ ,_ | 11,4,_ ,_ | 11,5,_ ,_ | 11,6,_ ,_ | 11,7,_ ,_ | 11,8,_ ,_ | 11,9,_ ,_ | 11,10,_ ,_ | 11,11,_ ,_ => rfl

/-- Ekadhipatya Sodhana rule for a pair of signs owned by the same planet:
given `(v1, occ1)` and `(v2, occ2)` (bindu count and whether sign is occupied),
returns the reduced pair `(v1', v2')`. -/
def ekadhipatyaPair (v1 v2 : Nat) (occ1 occ2 : Bool) : Nat × Nat :=
  if v1 == 0 || v2 == 0 then (v1, v2)
  else if occ1 && occ2 then (v1, v2)
  else if !occ1 && !occ2 then
    if v1 == v2 then (0, 0) else
      let m := min v1 v2
      (m, m)
  else if occ1 && !occ2 then
    if v2 <= v1 then (v1, 0) else (v1, v1)
  else
    if v1 <= v2 then (0, v2) else (v2, v2)

/-- Ekadhipatya Sodhana never increases either sign's bindu count! -/
theorem ekadhipatyaPair_le (v1 v2 : Nat) (occ1 occ2 : Bool) :
    (ekadhipatyaPair v1 v2 occ1 occ2).1 ≤ v1 ∧
    (ekadhipatyaPair v1 v2 occ1 occ2).2 ≤ v2 := by
  unfold ekadhipatyaPair
  by_cases hz : (v1 == 0 || v2 == 0) = true
  · simp [hz]
  · simp only [hz, Bool.false_eq_true, ↓reduceIte]
    cases occ1 <;> cases occ2 <;> simp only [Bool.false_eq_true, Bool.not_false,
      Bool.not_true, Bool.and_false, Bool.and_true, ↓reduceIte]
    · by_cases hv : (v1 == v2) = true
      · simp [hv]
      · simp only [hv, Bool.false_eq_true, ↓reduceIte]
        constructor <;> omega
    · split <;> omega
    · split <;> omega
    · constructor <;> omega

/-- Rasi Multiplier (Rasi Gunakara) for Shodhya Pinda (Aries..Pisces). -/
def rasiMultiplier (sign : Nat) : Nat :=
  match sign % 12 with
  | 0 => 7 | 1 => 10 | 2 => 8 | 3 => 4 | 4 => 10 | 5 => 5
  | 6 => 7 | 7 => 8  | 8 => 9 | 9 => 5 | 10 => 11 | _ => 12

/-- Graha Multiplier (Graha Gunakara) for Shodhya Pinda (Sun..Saturn). -/
def grahaMultiplier (planet : Nat) : Nat :=
  match planet with
  | 0 => 5 | 1 => 5 | 2 => 8 | 3 => 5 | 4 => 10 | 5 => 7 | 6 => 5
  | _ => 0

/-- Exact Shodhya Pinda formula: `rasiPinda + grahaPinda`. -/
def rasiPinda (sodhita : List Nat) : Nat :=
  (List.range 12).foldl (fun acc i => acc + sodhita.getD i 0 * rasiMultiplier i) 0

def grahaPinda (sodhita : List Nat) (planetSigns : List Nat) : Nat :=
  (List.range 7).foldl (fun acc p =>
    let s := planetSigns.getD p 0 % 12
    acc + sodhita.getD s 0 * grahaMultiplier p) 0

theorem rasiMultiplier_bounds (s : Nat) :
    4 ≤ rasiMultiplier s ∧ rasiMultiplier s ≤ 12 := by
  unfold rasiMultiplier
  have h : s % 12 < 12 := Nat.mod_lt _ (by decide)
  match s % 12, h with
  | 0, _ | 1, _ | 2, _ | 3, _ | 4, _ | 5, _
  | 6, _ | 7, _ | 8, _ | 9, _ | 10, _ | 11, _ => decide

end LeanSpecFull.Chart
