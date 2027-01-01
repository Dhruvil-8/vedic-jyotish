/-!
# Rasi Dashas (Chara, Narayana, Shoola, Nirayana Shoola, Mandooka, Varnada)

Pure-integer Lean 4 formalization of the classical Jaimini sign-based dasha
progression, direction (odd/even footed), and year-duration rules.
-/

namespace LeanSpecFull.RasiDashas

/-- Odd-footed signs (Savya / forward): Aries(0), Taurus(1), Gemini(2),
Libra(6), Scorpio(7), Sagittarius(8).
Even-footed signs (Apasavya / reverse): Cancer(3), Leo(4), Virgo(5),
Capricorn(9), Aquarius(10), Pisces(11). -/
def isOddFooted (sign : Nat) : Bool :=
  match sign % 12 with
  | 0 | 1 | 2 | 6 | 7 | 8 => true
  | _ => false

/-- Exaltation sign test including the Rahu/Ketu rows of the engine's
`house_strengths_of_planets` table (Rahu exalted Taurus/Gemini, Ketu
exalted Scorpio/Sagittarius). -/
def isExaltedAt (planet sign : Nat) : Bool :=
  match planet, sign % 12 with
  | 0, 0   -- Sun: Aries
  | 1, 1   -- Moon: Taurus
  | 2, 9   -- Mars: Capricorn
  | 3, 5   -- Mercury: Virgo
  | 4, 3   -- Jupiter: Cancer
  | 5, 11  -- Venus: Pisces
  | 6, 6   -- Saturn: Libra
  | 7, 1 | 7, 2   -- Rahu: Taurus, Gemini
  | 8, 7 | 8, 8   -- Ketu: Scorpio, Sagittarius
  => true
  | _, _ => false

/-- Debilitation sign test including Rahu/Ketu rows. -/
def isDebilitatedAt (planet sign : Nat) : Bool :=
  match planet, sign % 12 with
  | 0, 6   -- Sun: Libra
  | 1, 7   -- Moon: Scorpio
  | 2, 3   -- Mars: Cancer
  | 3, 11  -- Mercury: Pisces
  | 4, 9   -- Jupiter: Capricorn
  | 5, 5   -- Venus: Virgo
  | 6, 0   -- Saturn: Aries
  | 7, 7 | 7, 8   -- Rahu: Scorpio, Sagittarius
  | 8, 1 | 8, 2   -- Ketu: Taurus, Gemini
  => true
  | _, _ => false

/-- Chara dasha duration in years (`1..=12`, K.N. Rao method):
distance from sign to its lord (forward if odd-footed, reverse if even-footed).
If lord is in its own sign, duration is 12 years. -/
def charaDurationYears (sign lordSign : Nat) : Nat :=
  let s := sign % 12
  let l := lordSign % 12
  if l == s then 12
  else if isOddFooted s then (l + 12 - s) % 12
  else (s + 12 - l) % 12

theorem charaDuration_bounds (s l : Nat) :
    1 ≤ charaDurationYears s l ∧ charaDurationYears s l ≤ 12 := by
  unfold charaDurationYears
  dsimp only
  by_cases heq : (l % 12 == s % 12) = true
  · simp [heq]
  · simp only [heq, Bool.false_eq_true, ↓reduceIte]
    have hne : l % 12 ≠ s % 12 := fun h => by simp [h] at heq
    cases isOddFooted (s % 12) <;> simp only [↓reduceIte, Bool.false_eq_true] <;> omega

/-- Chara/Narayana dasha duration with exaltation (+1) / debilitation
(-1) adjustment, mirroring Rust/PyJHora `house_strengths_of_planets`.
For the seven planets, a lord in its own sign keeps base 12 (strength 5,
not exalted) — relevant to Mercury/Virgo. Nodes have no own sign; Ketu
exalted in Scorpio as its co-lord gives 12 + 1 = 13. Debilitation can
reduce a 1-year base to 0. -/
def charaDurationWithExalt (sign lord lordSign : Nat) : Nat :=
  let base := charaDurationYears sign lordSign
  let ls := lordSign % 12
  if lord < 7 && ls == sign % 12 then base
  else if isExaltedAt lord ls then base + 1
  else if isDebilitatedAt lord ls then base - 1
  else base

theorem charaDurationWithExalt_bounds (s p ls : Nat) :
    0 ≤ charaDurationWithExalt s p ls ∧ charaDurationWithExalt s p ls ≤ 13 := by
  unfold charaDurationWithExalt
  dsimp only
  have hb := charaDuration_bounds s ls
  by_cases hown : (p < 7 && (ls % 12 == s % 12)) = true
  · simp only [hown, ↓reduceIte]
    omega
  · simp only [hown, Bool.false_eq_true, ↓reduceIte]
    by_cases h1 : isExaltedAt p (ls % 12) = true
    · simp only [h1, ↓reduceIte]
      omega
    · simp only [h1, Bool.false_eq_true, ↓reduceIte]
      by_cases h2 : isDebilitatedAt p (ls % 12) = true
      · simp only [h2, ↓reduceIte]
        omega
      · simp only [h2, Bool.false_eq_true, ↓reduceIte]
        omega

/-- Next sign in sequence by step (e.g. Chara/Shoola step 1, Mandooka jump 3, etc.). -/
def nextRasiSign (sign step : Nat) (forward : Bool) : Nat :=
  if forward then (sign + step) % 12
  else (sign % 12 + 12 - (step % 12)) % 12

theorem nextRasiSign_lt_12 (s step : Nat) (fwd : Bool) :
    nextRasiSign s step fwd < 12 := by
  unfold nextRasiSign
  cases fwd <;> simp <;> omega

/-- Shoola dasha always runs 9 years per sign (108-year full cycle). -/
def shoolaSignYears : Nat := 9

theorem shoola_full_cycle : 12 * shoolaSignYears = 108 := by decide

/-- Four-sign modality group of Mandooka order, stepping by `step` (3 forward
or 9 = -3 mod 12) within one `mod 3` residue class. -/
def mandookaGroup (start step : Nat) : List Nat :=
  [start % 12, (start + step) % 12, (start + 2 * step) % 12, (start + 3 * step) % 12]

/-- Full 12-sign Mandooka progression for a seed sign and direction (`true` =
increasing signs, `false` = decreasing). Mirrors Rust `MANDOOKA_ORDER[seed]`
(`mandooka.dhasa_order`): start with the seed's own `mod 3` group step 3,
then the group offset `+2 mod 3`, then `+1 mod 3`. -/
def mandookaOrder (seed : Nat) (forward : Bool) : List Nat :=
  let s := seed % 12
  let step := if forward then 3 else 9
  mandookaGroup s step ++
    mandookaGroup ((s + 2) % 3) step ++
    mandookaGroup ((s + 1) % 3) step

/-- Sign at a given step index (0..11) of the seed's Mandooka progression. -/
def mandookaSignAt (seed stepIdx : Nat) (forward : Bool) : Nat :=
  (mandookaOrder seed forward).getD (stepIdx % 12) (seed % 12)

theorem mandookaOrder_length (seed : Nat) (forward : Bool) :
    (mandookaOrder seed forward).length = 12 := by
  unfold mandookaOrder mandookaGroup
  simp

/-- Regression vector from Rust `MANDOOKA_ORDER`: seed 0 forward is
`[0,3,6,9,2,5,8,11,1,4,7,8...]`-style modality blocks, so step 4 is 2. -/
example : mandookaOrder 0 true = [0, 3, 6, 9, 2, 5, 8, 11, 1, 4, 7, 10] := by decide
example : mandookaOrder 0 false = [0, 9, 6, 3, 2, 11, 8, 5, 1, 10, 7, 4] := by decide
example : mandookaSignAt 0 4 true = 2 := by decide

/-- Varnada duration (0..=11) as modular distance between MD lord sign and Varnada sign. -/
def varnadaDuration (mdLordSign varnadaSign : Nat) : Nat :=
  (mdLordSign % 12 + 12 - varnadaSign % 12) % 12

theorem varnadaDuration_lt_12 (a b : Nat) : varnadaDuration a b < 12 := by
  unfold varnadaDuration
  omega

/-- Narayana/Chara dasha duration with exaltation/debilitation adjustment
(`narayana._dhasa_duration`), range `0..=13` (0 for 1-year debilitated
lord; 13 when Ketu co-owns Scorpio and is placed in Scorpio exalted). -/
def narayanaDuration (sign lord lordSign : Nat) : Nat :=
  charaDurationWithExalt sign lord lordSign

theorem narayanaDuration_bounds (s p l : Nat) :
    0 ≤ narayanaDuration s p l ∧ narayanaDuration s p l ≤ 13 :=
  charaDurationWithExalt_bounds s p l

example : narayanaDuration 8 4 9 = 0 := by decide  -- Sagittarius, Jupiter in Capricorn (debilitated)
example : narayanaDuration 5 3 5 = 12 := by decide -- Virgo, Mercury in own Virgo
example : narayanaDuration 7 8 1 = 5 := by decide  -- Scorpio, Ketu in Taurus (debilitated)
example : narayanaDuration 7 8 7 = 13 := by decide -- Scorpio, Ketu in Scorpio (exalted)

end LeanSpecFull.RasiDashas
