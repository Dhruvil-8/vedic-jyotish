/-!
# Tajaka (Varshaphal): Muntha, Sahams, Combustion & Annual Dashas

Pure-integer Lean 4 mirror of `crates/jyotish-tajaka/src/lib.rs` (including the
classical Moon 12° orb and exact 0°/360° wraparound fix from BUG-40).
-/

namespace LeanSpecFull.Tajaka

def circleMilli : Nat := 360000

/-- Shortest angular distance `0..=180000` milli-degrees (handles 0°/360° wrap). -/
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

theorem shortestArcMilli_symm (a b : Nat) : shortestArcMilli a b = shortestArcMilli b a := by
  unfold shortestArcMilli circleMilli
  dsimp only
  have hdiff : (if a % 360000 ≥ b % 360000 then a % 360000 - b % 360000 else b % 360000 - a % 360000) =
               (if b % 360000 ≥ a % 360000 then b % 360000 - a % 360000 else a % 360000 - b % 360000) := by
    split <;> split <;> omega
  rw [hdiff]

/-- Classical Tajaka combustion orbs in milli-degrees (Moon..Saturn, `planet ∈ 1..=6`).
Moon is never retrograde and always uses 12° (12000 milli-deg). -/
def combustionOrbMilli (planet : Nat) (retrograde : Bool) : Nat :=
  match planet, retrograde with
  | 1, _     => 12000
  | 2, false => 17000 | 2, true => 8000
  | 3, false => 14000 | 3, true => 12000
  | 4, false => 11000 | 4, true => 11000
  | 5, false => 10000 | 5, true => 8000
  | 6, false => 15000 | 6, true => 16000
  | _, _     => 0

/-- Classical combustion test using wrapped shortest arc `≤ orb`. -/
def isCombust (planet : Nat) (retrograde : Bool) (sunMilli planetMilli : Nat) : Bool :=
  planet ≥ 1 && planet ≤ 6 && shortestArcMilli sunMilli planetMilli ≤ combustionOrbMilli planet retrograde

/-- Wraparound regression check: Sun 359.5° + Mercury 0.5° -> separation 1° (combust!). -/
example : isCombust 3 false 359500 500 = true := by decide
/-- Moon classical 12° boundary check: 12° combust, 12.001° not combust. -/
example : isCombust 1 false 10000 22000 = true := by decide
example : isCombust 1 false 10000 22001 = false := by decide
example : isCombust 1 false 10000 25000 = false := by decide
/-- Classical Jupiter 11° (direct) and Venus 10° (direct) boundaries. -/
example : isCombust 4 false 100000 111000 = true := by decide
example : isCombust 4 false 100000 111001 = false := by decide
example : isCombust 5 false 100000 110000 = true := by decide
example : isCombust 5 false 100000 110001 = false := by decide

/-- Muntha sign index `0..=11`: advances 1 sign per completed year from the
natal Lagna (`natalLagnaSign` is the natal ascendant, `yearsCompleted` is
the elapsed/completed years, not the inclusive year ordinal). -/
def munthaSign (natalLagnaSign yearsCompleted : Nat) : Nat :=
  (natalLagnaSign + yearsCompleted) % 12

theorem munthaSign_lt_12 (l y : Nat) : munthaSign l y < 12 := by
  unfold munthaSign
  omega

/-- Is the correction point `p` on the forward zodiacal arc from `b` to `a`
(inclusive), i.e. `(p-b) mod 360 <= (a-b) mod 360`? -/
def cBetweenMilli (a b p : Nat) : Bool :=
  ((p % circleMilli + circleMilli - b % circleMilli) % circleMilli) ≤
  ((a % circleMilli + circleMilli - b % circleMilli) % circleMilli)

/-- Classical Tajaka Saham formula:
day: `(a - b + c) mod 360°`, night: `(b - a + c) mod 360°` (swapping A/B).
If the correction point `c` does not lie on the forward arc from B to A,
add `30°` (30000 milli-deg). Mirrors Rust `saham.rs::abc`/`c_between`. -/
def sahamMilli (a b c : Nat) (isDay : Bool) : Nat :=
  let (aa, bb) := if isDay then (a, b) else (b, a)
  let am := aa % circleMilli
  let bm := bb % circleMilli
  let cm := c % circleMilli
  let base := (am + circleMilli - bm + cm) % circleMilli
  if cBetweenMilli am bm cm then base else (base + 30000) % circleMilli

theorem sahamMilli_lt_circle (a b c : Nat) (isDay : Bool) :
    sahamMilli a b c isDay < circleMilli := by
  unfold sahamMilli cBetweenMilli
  dsimp only
  cases isDay <;> simp only [Bool.false_eq_true, ↓reduceIte] <;>
    (split <;> exact Nat.mod_lt _ (by decide : 0 < circleMilli))

/-- Punya Saham (Fortune): day `(Moon - Sun + Lagna)`, night `(Sun - Moon + Lagna)`. -/
def punyaSaham (sun moon lagna : Nat) (isDay : Bool) : Nat :=
  sahamMilli moon sun lagna isDay

/-- Vidya Saham (Education): day `(Sun - Moon + Lagna)`, night `(Moon - Sun + Lagna)`. -/
def vidyaSaham (sun moon lagna : Nat) (isDay : Bool) : Nat :=
  sahamMilli sun moon lagna isDay

/-- Saham arc correction counterexample: day Punya with Sun 10°, Moon 100°,
Lagna 200° gives base 290°; Lagna is outside arc Sun->Moon, so add 30° = 320°. -/
example : punyaSaham 10000 100000 200000 true = 320000 := by decide
example : vidyaSaham 10000 100000 200000 true = 110000 := by decide
/-- Delhi-1990 day Punya in milli-degrees (Sun 256.889°, Moon 306.782°,
Lagna 355.889°) matches Rust/vector `75.781256°`. -/
example : punyaSaham 256889 306782 355888 true = 75781 := by decide

/-- Tajaka exact speed retrograde test (signed milli-degrees/day; `< 0` means retrograde). -/
def isRetrograde (speedMilliDay : Int) : Bool := speedMilliDay < 0

/-- Mudda (Varsha Vimshottari) annual dasha duration in days out of 365256 milli-days (365.256363d)
scaled by `periodYears / 120`. -/
def muddaDurationMilliDays (periodYears yearMilliDays : Nat) : Nat :=
  periodYears * yearMilliDays / 120

theorem muddaDuration_le_year {p y : Nat} (hp : p ≤ 120) :
    muddaDurationMilliDays p y ≤ y := by
  unfold muddaDurationMilliDays
  exact Nat.div_le_of_le_mul (by
    have h := Nat.mul_le_mul_right y hp
    omega)

end LeanSpecFull.Tajaka
