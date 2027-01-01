/-!
# Strengths (Shadbala & Vimshopaka Bala) — Exact Bounded Arithmetic

Pure-integer Lean 4 formalization of the classical *BPHS* Shadbala components
in **milli-shashtiamsas** (`60000 = 60.0` shashtiamsas = 1.0 rupa), proving
every component stays strictly within `[0, 60000]` (with Moon Paksha doubled to
`[0, 120000]`), plus exact Vimshopaka Bala weight conservation (`sum = 20`)!
-/

namespace LeanSpecFull.Strengths

def circleMilli : Nat := 360000
def maxShashtiMilli : Nat := 60000

/-- Shortest angular arc `0..=180000` milli-degrees (guarantees classical 0..60 bounds!). -/
def shortestArcMilli (a b : Nat) : Nat :=
  let am := a % circleMilli
  let bm := b % circleMilli
  let d := if am ≥ bm then am - bm else bm - am
  if d ≤ 180000 then d else circleMilli - d

theorem shortestArcMilli_le_180 (a b : Nat) : shortestArcMilli a b ≤ 180000 := by
  unfold shortestArcMilli circleMilli
  dsimp only
  have ha : a % 360000 < 360000 := Nat.mod_lt _ (by decide)
  have hb : b % 360000 < 360000 := Nat.mod_lt _ (by decide)
  split <;> split <;> omega

/-- Classical Dig Bala (`0..=60000` milli-shashtiamsas = `0.0..=60.0` shashtiamsas):
`shortestArc(planet, powerlessCusp) / 3`. -/
def digBalaMilli (planetMilli powerlessCuspMilli : Nat) : Nat :=
  shortestArcMilli planetMilli powerlessCuspMilli / 3

theorem digBalaMilli_le_60 (p c : Nat) : digBalaMilli p c ≤ maxShashtiMilli := by
  unfold digBalaMilli maxShashtiMilli
  have h := shortestArcMilli_le_180 p c
  omega

/-- Classical Paksha Bala base value (`0..=60000` milli-shashtiamsas):
`shortestArc(sun, moon) / 3`. Benefics receive `pb`, malefics `60 - pb`, Moon `2 * pb`. -/
def pakshaBaseMilli (sunMilli moonMilli : Nat) : Nat :=
  shortestArcMilli sunMilli moonMilli / 3

theorem pakshaBaseMilli_le_60 (s m : Nat) : pakshaBaseMilli s m ≤ maxShashtiMilli := by
  unfold pakshaBaseMilli maxShashtiMilli
  have h := shortestArcMilli_le_180 s m
  omega

def pakshaBalaMilli (sunMilli moonMilli : Nat) (isBenefic isMoon : Bool) : Nat :=
  let pb := pakshaBaseMilli sunMilli moonMilli
  let base := if isBenefic then pb else maxShashtiMilli - pb
  if isMoon then 2 * base else base

theorem pakshaBalaMilli_bounds (s m : Nat) (b isMoon : Bool) :
    (if isMoon then pakshaBalaMilli s m b true ≤ 120000
     else pakshaBalaMilli s m b false ≤ 60000) := by
  have h := pakshaBaseMilli_le_60 s m
  unfold pakshaBalaMilli maxShashtiMilli at *
  cases isMoon <;> cases b <;> simp <;> omega

/-- Deep debilitation points in milli-degrees for Sun..Saturn (`0..=6`). -/
def deepDebilMilli (planet : Nat) : Nat :=
  match planet with
  | 0 => 190000  -- Sun: Libra 10°
  | 1 => 213000  -- Moon: Scorpio 3°
  | 2 => 118000  -- Mars: Cancer 28°
  | 3 => 345000  -- Mercury: Pisces 15°
  | 4 => 275000  -- Jupiter: Capricorn 5°
  | 5 => 177000  -- Venus: Virgo 27°
  | 6 => 20000   -- Saturn: Aries 20°
  | _ => 0

/-- Classical Uchcha Bala (`0..=60000` milli-shashtiamsas):
`shortestArc(planet, deepDebil) / 3`. -/
def uchchaBalaMilli (planet planetMilli : Nat) : Nat :=
  shortestArcMilli planetMilli (deepDebilMilli planet) / 3

theorem uchchaBalaMilli_le_60 (p lon : Nat) : uchchaBalaMilli p lon ≤ maxShashtiMilli := by
  unfold uchchaBalaMilli maxShashtiMilli
  have h := shortestArcMilli_le_180 lon (deepDebilMilli p)
  omega

/-- Classical Naisargika Bala (fixed natural strength) in centi-shashtiamsas
(60.00, 51.43, 17.14, 25.71, 34.29, 42.86, 8.57). -/
def naisargikaCenti (planet : Nat) : Nat :=
  match planet with
  | 0 => 6000 | 1 => 5143 | 2 => 1714 | 3 => 2571
  | 4 => 3429 | 5 => 4286 | 6 => 857  | _ => 0

theorem naisargika_strict_order :
    naisargikaCenti 0 > naisargikaCenti 1 ∧
    naisargikaCenti 1 > naisargikaCenti 5 ∧
    naisargikaCenti 5 > naisargikaCenti 4 ∧
    naisargikaCenti 4 > naisargikaCenti 3 ∧
    naisargikaCenti 3 > naisargikaCenti 2 ∧
    naisargikaCenti 2 > naisargikaCenti 6 := by decide

/-- Shadvarga Vimshopaka weights (D1, D2, D3, D9, D12, D30), sum = 20. -/
def shadvargaWeights : List Nat := [6, 2, 4, 5, 2, 1]
/-- Saptavarga Vimshopaka weights (D1, D2, D3, D7, D9, D12, D30), scaled ×2 = 40.
Classical BPHS: D1=5, D2=2, D3=3, D7=1, D9=2.5, D12=4.5, D30=2 (sum = 20). -/
def saptavargaWeights2 : List Nat := [10, 4, 6, 2, 5, 9, 4]
/-- Dasavarga Vimshopaka weights (D1, D2, D3, D7, D9, D10, D12, D16, D30, D60), scaled ×2 = 40.
Classical BPHS: D1=3, D60=5, each of the other 8 vargas = 1.5 (3 + 8×1.5 + 5 = 20). -/
def dasavargaWeights2 : List Nat := [6, 3, 3, 3, 3, 3, 3, 3, 3, 10]
/-- Shodasavarga Vimshopaka weights (scaled ×2 = 40), in BPHS factor
order D1, D2, D3, D4, D7, D9, D10, D12, D16, D20, D24, D27, D30, D40,
D45, D60 (`[3.5,1,1,0.5,0.5,3,0.5,0.5,2,0.5,0.5,0.5,1,0.5,0.5,4]`). -/
def shodasavargaWeights2 : List Nat :=
  [7, 2, 2, 1, 1, 6, 1, 1, 4, 1, 1, 1, 2, 1, 1, 8]

theorem shadvarga_sum_20 : shadvargaWeights.sum = 20 := by decide
theorem saptavarga_sum_40 : saptavargaWeights2.sum = 40 := by decide
theorem dasavarga_sum_40 : dasavargaWeights2.sum = 40 := by decide
theorem shodasavarga_sum_40 : shodasavargaWeights2.sum = 40 := by decide

end LeanSpecFull.Strengths
