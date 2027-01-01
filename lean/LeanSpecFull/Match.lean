/-!
# Ashtakoota (North) & Porutham (South) Marriage Compatibility

Pure-integer Lean 4 mirror of `crates/jyotish-match/src/lib.rs` (half-point
units: `score2 = 2 * score`, so the North Ashtakoota maximum is `72 = 2 * 36`).
Every lookup table and formula is total over valid inputs (`nak ∈ 1..=27`,
`pada ∈ 1..=4`), with machine-checked bounds and conservation theorems.
-/

namespace LeanSpecFull.Match

/-- Raasi index `1..=12` containing the midpoint of `(nak, pada)`
(`nak ∈ 1..=27`, `pada ∈ 1..=4`). Since 1 rasi = 9 padas = 30°,
exact integer form: `((nak - 1) * 4 + (pada - 1)) / 9 + 1`. -/
def raasiFromNakPada (nak pada : Nat) : Nat :=
  ((nak - 1) * 4 + (pada - 1)) / 9 + 1

theorem raasiFromNakPada_bounds {nak pada : Nat}
    (hn1 : 1 ≤ nak) (hn2 : nak ≤ 27) (hp1 : 1 ≤ pada) (hp2 : pada ≤ 4) :
    1 ≤ raasiFromNakPada nak pada ∧ raasiFromNakPada nak pada ≤ 12 := by
  unfold raasiFromNakPada
  omega

/-- Count stars from `fromStar` to `toStar` inclusive (`1..=27`). -/
def countStars (fromStar toStar : Nat) : Nat :=
  (27 + toStar - fromStar) % 27 + 1

theorem countStars_bounds (fromStar toStar : Nat) :
    1 ≤ countStars fromStar toStar ∧ countStars fromStar toStar ≤ 27 := by
  unfold countStars
  omega

/-- Count rasis from `fromRasi` to `toRasi` inclusive (`1..=12`). -/
def countRasis (fromRasi toRasi : Nat) : Nat :=
  (12 + toRasi - fromRasi) % 12 + 1

theorem countRasis_bounds (fromRasi toRasi : Nat) :
    1 ≤ countRasis fromRasi toRasi ∧ countRasis fromRasi toRasi ≤ 12 := by
  unfold countRasis
  omega

/-- Varna class `0..=3` per 1-based raasi (`vasiya_raasi_list`). -/
def varnaOfRasi (rasi : Nat) : Nat :=
  match rasi with
  | 1 | 5 | 9 => 1
  | 2 | 6 | 10 => 3
  | 3 | 7 | 11 => 2
  | 4 | 8 | 12 => 0
  | _ => 0

theorem varnaOfRasi_lt_4 (r : Nat) : varnaOfRasi r < 4 := by
  unfold varnaOfRasi
  split <;> omega

/-- North Varna score in half-points (`0` or `2`, max `2 = 1.0`). -/
def varnaScore2 (girlRasi boyRasi : Nat) : Nat :=
  let gv := varnaOfRasi girlRasi
  let bv := varnaOfRasi boyRasi
  if bv ≤ gv then 2 else 0

theorem varnaScore2_le_2 (g b : Nat) : varnaScore2 g b ≤ 2 := by
  unfold varnaScore2
  by_cases h : varnaOfRasi b ≤ varnaOfRasi g <;> simp [h]

/-- Vashya class `0..=4`: 0=chatushpada, 1=manava, 2=jalachara, 3=vanachara, 4=keeta. -/
def vashyaClass (rasi pada : Nat) : Nat :=
  let chatushpada := rasi == 1 || rasi == 2 ||
    (rasi == 9 && (pada == 3 || pada == 4)) ||
    (rasi == 10 && (pada == 1 || pada == 2))
  let manava := rasi == 3 || rasi == 6 || rasi == 7 || rasi == 11 ||
    (rasi == 9 && (pada == 1 || pada == 2))
  let jalachara := rasi == 4 || rasi == 12 ||
    (rasi == 10 && (pada == 3 || pada == 4))
  if chatushpada then 0
  else if manava then 1
  else if jalachara then 2
  else if rasi == 5 then 3
  else 4

theorem vashyaClass_lt_5 (r p : Nat) : vashyaClass r p < 5 := by
  unfold vashyaClass
  by_cases h0 : (r == 1 || r == 2 || (r == 9 && (p == 3 || p == 4)) || (r == 10 && (p == 1 || p == 2))) = true
  · simp [h0]
  · by_cases h1 : (r == 3 || r == 6 || r == 7 || r == 11 || (r == 9 && (p == 1 || p == 2))) = true
    · simp [h0, h1]
    · by_cases h2 : (r == 4 || r == 12 || (r == 10 && (p == 3 || p == 4))) = true
      · simp [h0, h1, h2]
      · by_cases h3 : (r == 5) = true
        · simp [h0, h1, h2, h3]
        · simp [h0, h1, h2, h3]

/-- Saravali Vashya table in half-points (`0..=4`). -/
def vashyaTable2 (gc bc : Nat) : Nat :=
  match gc, bc with
  | 0, 0 => 4 | 0, 1 => 1 | 0, 2 => 2 | 0, 3 => 0 | 0, 4 => 4
  | 1, 0 => 1 | 1, 1 => 4 | 1, 2 => 0 | 1, 3 => 0 | 1, 4 => 0
  | 2, 0 => 2 | 2, 1 => 0 | 2, 2 => 4 | 2, 3 => 4 | 2, 4 => 4
  | 3, 0 => 0 | 3, 1 => 0 | 3, 2 => 4 | 3, 3 => 4 | 3, 4 => 0
  | 4, 0 => 2 | 4, 1 => 0 | 4, 2 => 2 | 4, 3 => 0 | 4, 4 => 4
  | _, _ => 0

theorem vashyaTable2_le_4 (gc bc : Nat) : vashyaTable2 gc bc ≤ 4 := by
  unfold vashyaTable2
  split <;> omega

/-- AstroYogi Vashya table in half-points (`0..=4`). -/
def vashyaAstroYogi2 (gc bc : Nat) : Nat :=
  match gc, bc with
  | 0, 0 => 4 | 0, 1 => 2 | 0, 2 => 2 | 0, 3 => 3 | 0, 4 => 2
  | 1, 0 => 2 | 1, 1 => 4 | 1, 2 => 3 | 1, 3 => 0 | 1, 4 => 2
  | 2, 0 => 2 | 2, 1 => 3 | 2, 2 => 4 | 2, 3 => 2 | 2, 4 => 2
  | 3, 0 => 0 | 3, 1 => 0 | 3, 2 => 0 | 3, 3 => 4 | 3, 4 => 0
  | 4, 0 => 2 | 4, 1 => 2 | 4, 2 => 2 | 4, 3 => 0 | 4, 4 => 4
  | _, _ => 0

theorem vashyaAstroYogi2_le_4 (gc bc : Nat) : vashyaAstroYogi2 gc bc ≤ 4 := by
  unfold vashyaAstroYogi2
  split <;> omega

def vashyaScore2 (girlRasi girlPada boyRasi boyPada : Nat) (astroYogi : Bool := false) : Nat :=
  let gc := vashyaClass girlRasi girlPada
  let bc := vashyaClass boyRasi boyPada
  if astroYogi then vashyaAstroYogi2 gc bc else vashyaTable2 gc bc

theorem vashyaScore2_le_4 (gr gp br bp : Nat) (ay : Bool := false) :
    vashyaScore2 gr gp br bp ay ≤ 4 := by
  unfold vashyaScore2
  cases ay
  · simpa using vashyaTable2_le_4 (vashyaClass gr gp) (vashyaClass br bp)
  · simpa using vashyaAstroYogi2_le_4 (vashyaClass gr gp) (vashyaClass br bp)

/-- Gana of 0-based nakshatra: 0=deva, 1=manushya, 2=rakshasa. -/
def ganaOfNak0 (n0 : Nat) : Nat :=
  match n0 with
  | 0 | 4 | 6 | 7 | 12 | 14 | 16 | 21 | 26 => 0
  | 1 | 3 | 5 | 10 | 11 | 19 | 20 | 24 | 25 => 1
  | _ => 2

theorem ganaOfNak0_lt_3 (n0 : Nat) : ganaOfNak0 n0 < 3 := by
  unfold ganaOfNak0
  split <;> omega

/-- Gana table in half-points (`0..=12`, max `12 = 6.0`). -/
def ganaTable2 (gg bg : Nat) : Nat :=
  match gg, bg with
  | 0, 0 => 12 | 0, 1 => 12 | 0, 2 => 0
  | 1, 0 => 10 | 1, 1 => 12 | 1, 2 => 0
  | 2, 0 => 2  | 2, 1 => 0  | 2, 2 => 12
  | _, _ => 0

theorem ganaTable2_le_12 (gg bg : Nat) : ganaTable2 gg bg ≤ 12 := by
  unfold ganaTable2
  split <;> omega

def ganaScore2 (girlNak boyNak : Nat) : Nat :=
  ganaTable2 (ganaOfNak0 (girlNak - 1)) (ganaOfNak0 (boyNak - 1))

theorem ganaScore2_le_12 (gn bn : Nat) : ganaScore2 gn bn ≤ 12 :=
  ganaTable2_le_12 _ _

/-- Tara / Dina score in half-points (`0`, `3`, or `6`, max `6 = 3.0`). -/
def taraDirScore2 (count : Nat) : Nat :=
  match count % 9 with
  | 3 | 5 | 7 => 3
  | _ => 0

def taraScore2 (girlNak boyNak : Nat) : Nat :=
  taraDirScore2 (countStars girlNak boyNak) + taraDirScore2 (countStars boyNak girlNak)

theorem taraDirScore2_le_3 (c : Nat) : taraDirScore2 c ≤ 3 := by
  unfold taraDirScore2
  split <;> omega

theorem taraScore2_le_6 (gn bn : Nat) : taraScore2 gn bn ≤ 6 := by
  unfold taraScore2
  have h1 := taraDirScore2_le_3 (countStars gn bn)
  have h2 := taraDirScore2_le_3 (countStars bn gn)
  omega

/-- Yoni animal index `0..=13` per 1-based nakshatra. -/
def yoniOfNak (nak : Nat) : Nat :=
  match nak with
  | 1 | 24 => 0
  | 2 | 27 => 1
  | 3 | 8  => 2
  | 4 | 5  => 3
  | 6 | 19 => 4
  | 7 | 9  => 5
  | 10 | 11 => 6
  | 12 | 26 => 7
  | 13 | 15 => 8
  | 14 | 16 => 9
  | 17 | 18 => 10
  | 20 | 22 => 11
  | 21 => 12
  | 23 | 25 => 13
  | _ => 0

theorem yoniOfNak_lt_14 (n : Nat) : yoniOfNak n < 14 := by
  unfold yoniOfNak
  split <;> omega

/-- Yoni table in half-points (`0..=8`, max `8 = 4.0`). -/
def yoniTable2 (gy by_ : Nat) : Nat :=
  match gy, by_ with
  | 0, 0 => 8 | 0, 1 => 4 | 0, 2 => 4 | 0, 3 => 6 | 0, 4 => 4 | 0, 5 => 4 | 0, 6 => 4 | 0, 7 => 2 | 0, 8 => 0 | 0, 9 => 2 | 0, 10 => 2 | 0, 11 => 6 | 0, 12 => 4 | 0, 13 => 2
  | 1, 0 => 4 | 1, 1 => 8 | 1, 2 => 6 | 1, 3 => 6 | 1, 4 => 4 | 1, 5 => 4 | 1, 6 => 4 | 1, 7 => 4 | 1, 8 => 6 | 1, 9 => 2 | 1, 10 => 4 | 1, 11 => 6 | 1, 12 => 4 | 1, 13 => 0
  | 2, 0 => 4 | 2, 1 => 6 | 2, 2 => 8 | 2, 3 => 4 | 2, 4 => 2 | 2, 5 => 4 | 2, 6 => 2 | 2, 7 => 6 | 2, 8 => 6 | 2, 9 => 2 | 2, 10 => 4 | 2, 11 => 0 | 2, 12 => 6 | 2, 13 => 2
  | 3, 0 => 6 | 3, 1 => 6 | 3, 2 => 4 | 3, 3 => 8 | 3, 4 => 4 | 3, 5 => 2 | 3, 6 => 2 | 3, 7 => 2 | 3, 8 => 2 | 3, 9 => 4 | 3, 10 => 4 | 3, 11 => 4 | 3, 12 => 0 | 3, 13 => 4
  | 4, 0 => 4 | 4, 1 => 4 | 4, 2 => 2 | 4, 3 => 4 | 4, 4 => 8 | 4, 5 => 4 | 4, 6 => 2 | 4, 7 => 4 | 4, 8 => 4 | 4, 9 => 2 | 4, 10 => 0 | 4, 11 => 4 | 4, 12 => 2 | 4, 13 => 2
  | 5, 0 => 4 | 5, 1 => 4 | 5, 2 => 4 | 5, 3 => 2 | 5, 4 => 4 | 5, 5 => 8 | 5, 6 => 0 | 5, 7 => 4 | 5, 8 => 4 | 5, 9 => 2 | 5, 10 => 6 | 5, 11 => 6 | 5, 12 => 4 | 5, 13 => 2
  | 6, 0 => 4 | 6, 1 => 4 | 6, 2 => 2 | 6, 3 => 2 | 6, 4 => 2 | 6, 5 => 0 | 6, 6 => 8 | 6, 7 => 4 | 6, 8 => 4 | 6, 9 => 4 | 6, 10 => 4 | 6, 11 => 4 | 6, 12 => 2 | 6, 13 => 4
  | 7, 0 => 2 | 7, 1 => 4 | 7, 2 => 6 | 7, 3 => 2 | 7, 4 => 4 | 7, 5 => 4 | 7, 6 => 4 | 7, 7 => 8 | 7, 8 => 6 | 7, 9 => 0 | 7, 10 => 6 | 7, 11 => 4 | 7, 12 => 4 | 7, 13 => 2
  | 8, 0 => 0 | 8, 1 => 6 | 8, 2 => 6 | 8, 3 => 2 | 8, 4 => 4 | 8, 5 => 4 | 8, 6 => 4 | 8, 7 => 6 | 8, 8 => 8 | 8, 9 => 2 | 8, 10 => 4 | 8, 11 => 4 | 8, 12 => 4 | 8, 13 => 2
  | 9, 0 => 2 | 9, 1 => 2 | 9, 2 => 2 | 9, 3 => 4 | 9, 4 => 2 | 9, 5 => 2 | 9, 6 => 4 | 9, 7 => 0 | 9, 8 => 2 | 9, 9 => 8 | 9, 10 => 2 | 9, 11 => 2 | 9, 12 => 4 | 9, 13 => 2
  | 10, 0 => 2 | 10, 1 => 4 | 10, 2 => 4 | 10, 3 => 4 | 10, 4 => 0 | 10, 5 => 6 | 10, 6 => 4 | 10, 7 => 6 | 10, 8 => 4 | 10, 9 => 2 | 10, 10 => 8 | 10, 11 => 4 | 10, 12 => 4 | 10, 13 => 2
  | 11, 0 => 6 | 11, 1 => 6 | 11, 2 => 0 | 11, 3 => 4 | 11, 4 => 4 | 11, 5 => 6 | 11, 6 => 4 | 11, 7 => 4 | 11, 8 => 4 | 11, 9 => 2 | 11, 10 => 4 | 11, 11 => 8 | 11, 12 => 6 | 11, 13 => 4
  | 12, 0 => 4 | 12, 1 => 4 | 12, 2 => 6 | 12, 3 => 0 | 12, 4 => 2 | 12, 5 => 4 | 12, 6 => 2 | 12, 7 => 4 | 12, 8 => 4 | 12, 9 => 4 | 12, 10 => 4 | 12, 11 => 6 | 12, 12 => 8 | 12, 13 => 4
  | 13, 0 => 2 | 13, 1 => 0 | 13, 2 => 2 | 13, 3 => 4 | 13, 4 => 2 | 13, 5 => 2 | 13, 6 => 4 | 13, 7 => 2 | 13, 8 => 2 | 13, 9 => 2 | 13, 10 => 2 | 13, 11 => 4 | 13, 12 => 4 | 13, 13 => 8
  | _, _ => 0

theorem yoniTable2_le_8 (gy by_ : Nat) : yoniTable2 gy by_ ≤ 8 := by
  unfold yoniTable2
  split <;> omega

theorem yoniTable2_symm (gy by_ : Nat) : yoniTable2 gy by_ = yoniTable2 by_ gy := by
  unfold yoniTable2
  match gy, by_ with
  | 0, 0 | 0, 1 | 0, 2 | 0, 3 | 0, 4 | 0, 5 | 0, 6 | 0, 7 | 0, 8 | 0, 9 | 0, 10 | 0, 11 | 0, 12 | 0, 13
  | 1, 0 | 1, 1 | 1, 2 | 1, 3 | 1, 4 | 1, 5 | 1, 6 | 1, 7 | 1, 8 | 1, 9 | 1, 10 | 1, 11 | 1, 12 | 1, 13
  | 2, 0 | 2, 1 | 2, 2 | 2, 3 | 2, 4 | 2, 5 | 2, 6 | 2, 7 | 2, 8 | 2, 9 | 2, 10 | 2, 11 | 2, 12 | 2, 13
  | 3, 0 | 3, 1 | 3, 2 | 3, 3 | 3, 4 | 3, 5 | 3, 6 | 3, 7 | 3, 8 | 3, 9 | 3, 10 | 3, 11 | 3, 12 | 3, 13
  | 4, 0 | 4, 1 | 4, 2 | 4, 3 | 4, 4 | 4, 5 | 4, 6 | 4, 7 | 4, 8 | 4, 9 | 4, 10 | 4, 11 | 4, 12 | 4, 13
  | 5, 0 | 5, 1 | 5, 2 | 5, 3 | 5, 4 | 5, 5 | 5, 6 | 5, 7 | 5, 8 | 5, 9 | 5, 10 | 5, 11 | 5, 12 | 5, 13
  | 6, 0 | 6, 1 | 6, 2 | 6, 3 | 6, 4 | 6, 5 | 6, 6 | 6, 7 | 6, 8 | 6, 9 | 6, 10 | 6, 11 | 6, 12 | 6, 13
  | 7, 0 | 7, 1 | 7, 2 | 7, 3 | 7, 4 | 7, 5 | 7, 6 | 7, 7 | 7, 8 | 7, 9 | 7, 10 | 7, 11 | 7, 12 | 7, 13
  | 8, 0 | 8, 1 | 8, 2 | 8, 3 | 8, 4 | 8, 5 | 8, 6 | 8, 7 | 8, 8 | 8, 9 | 8, 10 | 8, 11 | 8, 12 | 8, 13
  | 9, 0 | 9, 1 | 9, 2 | 9, 3 | 9, 4 | 9, 5 | 9, 6 | 9, 7 | 9, 8 | 9, 9 | 9, 10 | 9, 11 | 9, 12 | 9, 13
  | 10, 0 | 10, 1 | 10, 2 | 10, 3 | 10, 4 | 10, 5 | 10, 6 | 10, 7 | 10, 8 | 10, 9 | 10, 10 | 10, 11 | 10, 12 | 10, 13
  | 11, 0 | 11, 1 | 11, 2 | 11, 3 | 11, 4 | 11, 5 | 11, 6 | 11, 7 | 11, 8 | 11, 9 | 11, 10 | 11, 11 | 11, 12 | 11, 13
  | 12, 0 | 12, 1 | 12, 2 | 12, 3 | 12, 4 | 12, 5 | 12, 6 | 12, 7 | 12, 8 | 12, 9 | 12, 10 | 12, 11 | 12, 12 | 12, 13
  | 13, 0 | 13, 1 | 13, 2 | 13, 3 | 13, 4 | 13, 5 | 13, 6 | 13, 7 | 13, 8 | 13, 9 | 13, 10 | 13, 11 | 13, 12 | 13, 13 => rfl
  | g + 14, b + 14 => rfl
  | g + 14, 0 | g + 14, 1 | g + 14, 2 | g + 14, 3 | g + 14, 4 | g + 14, 5 | g + 14, 6 | g + 14, 7 | g + 14, 8 | g + 14, 9 | g + 14, 10 | g + 14, 11 | g + 14, 12 | g + 14, 13 => rfl
  | 0, b + 14 | 1, b + 14 | 2, b + 14 | 3, b + 14 | 4, b + 14 | 5, b + 14 | 6, b + 14 | 7, b + 14 | 8, b + 14 | 9, b + 14 | 10, b + 14 | 11, b + 14 | 12, b + 14 | 13, b + 14 => rfl

def yoniScore2 (girlNak boyNak : Nat) : Nat :=
  yoniTable2 (yoniOfNak girlNak) (yoniOfNak boyNak)

theorem yoniScore2_le_8 (gn bn : Nat) : yoniScore2 gn bn ≤ 8 :=
  yoniTable2_le_8 _ _

/-- Raasi lord `0..=6` (Sun..Saturn) per 1-based raasi. -/
def raasiLord (rasi : Nat) : Nat :=
  match rasi with
  | 1 | 8 => 2
  | 2 | 7 => 5
  | 3 | 6 => 3
  | 4 => 1
  | 5 => 0
  | 9 | 12 => 4
  | 10 | 11 => 6
  | _ => 0

theorem raasiLord_lt_7 (r : Nat) : raasiLord r < 7 := by
  unfold raasiLord
  split <;> omega

/-- North Graha Maitri table in half-points (`0..=10`, max `10 = 5.0`). -/
def maitriTable2 (gl bl : Nat) : Nat :=
  match gl, bl with
  | 0, 0 => 10 | 0, 1 => 10 | 0, 2 => 10 | 0, 3 => 8  | 0, 4 => 10 | 0, 5 => 0  | 0, 6 => 0
  | 1, 0 => 10 | 1, 1 => 10 | 1, 2 => 8  | 1, 3 => 2  | 1, 4 => 8  | 1, 5 => 1  | 1, 6 => 1
  | 2, 0 => 10 | 2, 1 => 8  | 2, 2 => 10 | 2, 3 => 1  | 2, 4 => 10 | 2, 5 => 6  | 2, 6 => 1
  | 3, 0 => 8  | 3, 1 => 2  | 3, 2 => 1  | 3, 3 => 10 | 3, 4 => 1  | 3, 5 => 10 | 3, 6 => 8
  | 4, 0 => 10 | 4, 1 => 8  | 4, 2 => 10 | 4, 3 => 1  | 4, 4 => 10 | 4, 5 => 1  | 4, 6 => 6
  | 5, 0 => 0  | 5, 1 => 1  | 5, 2 => 6  | 5, 3 => 10 | 5, 4 => 1  | 5, 5 => 10 | 5, 6 => 10
  | 6, 0 => 0  | 6, 1 => 1  | 6, 2 => 1  | 6, 3 => 8  | 6, 4 => 6  | 6, 5 => 10 | 6, 6 => 10
  | _, _ => 0

theorem maitriTable2_le_10 (gl bl : Nat) : maitriTable2 gl bl ≤ 10 := by
  unfold maitriTable2
  split <;> omega

def grahaMaitriScore2 (girlRasi boyRasi : Nat) : Nat :=
  maitriTable2 (raasiLord girlRasi) (raasiLord boyRasi)

theorem grahaMaitriScore2_le_10 (gr br : Nat) : grahaMaitriScore2 gr br ≤ 10 :=
  maitriTable2_le_10 _ _

/-- North Bhakoot score in half-points (`0` or `14`, max `14 = 7.0`).
Favorable relative counts: 1, 3, 4, 7, 10, 11 (2/12, 5/9, 6/8 give 0). -/
def bhakootScore2 (girlRasi boyRasi : Nat) : Nat :=
  match countRasis girlRasi boyRasi with
  | 1 | 3 | 4 | 7 | 10 | 11 => 14
  | _ => 0

theorem bhakootScore2_le_14 (gr br : Nat) : bhakootScore2 gr br ≤ 14 := by
  unfold bhakootScore2
  split <;> omega

/-- Nadi index `0..=2` (Adi/Madhya/Antya) per 1-based nakshatra. -/
def nadiOfNak (nak : Nat) : Nat :=
  match nak with
  | 1 | 6 | 7 | 12 | 13 | 18 | 19 | 24 | 25 => 0
  | 2 | 5 | 8 | 11 | 14 | 17 | 20 | 23 | 26 => 1
  | 3 | 4 | 9 | 10 | 15 | 16 | 21 | 22 | 27 => 2
  | _ => 0

theorem nadiOfNak_lt_3 (n : Nat) : nadiOfNak n < 3 := by
  unfold nadiOfNak
  split <;> omega

/-- North Nadi score in half-points (`0` or `16`, max `16 = 8.0`). -/
def nadiScore2 (boyNak girlNak : Nat) : Nat :=
  if nadiOfNak boyNak == nadiOfNak girlNak then 0 else 16

theorem nadiScore2_le_16 (bn gn : Nat) : nadiScore2 bn gn ≤ 16 := by
  unfold nadiScore2
  by_cases h : (nadiOfNak bn == nadiOfNak gn) = true <;> simp [h]

/-- Total North Ashtakoota score in half-points (`0..=72`, i.e. `0.0..=36.0`). -/
structure NorthResult where
  varna2 : Nat
  vashya2 : Nat
  gana2 : Nat
  tara2 : Nat
  yoni2 : Nat
  maitri2 : Nat
  bhakoot2 : Nat
  nadi2 : Nat
  total2 : Nat
  mahendra : Bool
  vedha : Bool
  rajju : Bool
  sthreeDheerga : Bool
deriving Repr, DecidableEq

def mahendraFlag (countFromGirl : Nat) : Bool :=
  match countFromGirl with
  | 4 | 7 | 10 | 13 | 16 | 19 | 22 | 25 => true
  | _ => false

/-- Classical Vedha (inimical nakshatra) pairs: 13 pairs from the
standard table. Using `boy + girl ∈ {19,28,37}` over-flags extra pairs
(such as 5+14=19). -/
def vedhaPairs : List (Nat × Nat) :=
  [(1, 18), (2, 17), (3, 16), (4, 15), (5, 23), (6, 22), (7, 21),
   (8, 20), (9, 19), (10, 27), (11, 26), (12, 25), (13, 24)]

def vedhaFlag (boyNak girlNak : Nat) : Bool :=
  !(vedhaPairs.any (fun p =>
    (p.1 == boyNak && p.2 == girlNak) ||
    (p.1 == girlNak && p.2 == boyNak)))

example : vedhaFlag 1 18 = false := by decide
example : vedhaFlag 5 14 = true := by decide
example : vedhaFlag 5 23 = false := by decide

def rajjuGroup (nak : Nat) : Nat :=
  match nak with
  | 5 | 14 | 23 => 0
  | 4 | 6 | 13 | 15 | 22 | 24 => 1
  | 3 | 7 | 12 | 16 | 21 | 25 => 2
  | 2 | 8 | 11 | 17 | 20 | 26 => 3
  | 1 | 9 | 10 | 18 | 19 | 27 => 4
  | _ => 5

def computeNorth (boyNak boyPada girlNak girlPada : Nat) (astroYogi : Bool := false) : NorthResult :=
  let br := raasiFromNakPada boyNak boyPada
  let gr := raasiFromNakPada girlNak girlPada
  let va := varnaScore2 gr br
  let vs := vashyaScore2 gr girlPada br boyPada astroYogi
  let ga := ganaScore2 girlNak boyNak
  let ta := taraScore2 girlNak boyNak
  let yo := yoniScore2 girlNak boyNak
  let ma := grahaMaitriScore2 gr br
  let bh := bhakootScore2 gr br
  let na := nadiScore2 boyNak girlNak
  let cfg := countStars girlNak boyNak
  { varna2 := va
    vashya2 := vs
    gana2 := ga
    tara2 := ta
    yoni2 := yo
    maitri2 := ma
    bhakoot2 := bh
    nadi2 := na
    total2 := va + vs + ga + ta + yo + ma + bh + na
    mahendra := mahendraFlag cfg
    vedha := vedhaFlag boyNak girlNak
    rajju := rajjuGroup boyNak != rajjuGroup girlNak
    sthreeDheerga := cfg > 13 }

/-- Fundamental conservation theorem: every North Ashtakoota total lies in `0..=72` (i.e. `0..=36` points). -/
theorem computeNorth_total_le_72 (bn bp gn gp : Nat) (ay : Bool := false) :
    (computeNorth bn bp gn gp ay).total2 ≤ 72 := by
  unfold computeNorth
  dsimp only
  have h1 := varnaScore2_le_2 (raasiFromNakPada gn gp) (raasiFromNakPada bn bp)
  have h2 := vashyaScore2_le_4 (raasiFromNakPada gn gp) gp (raasiFromNakPada bn bp) bp ay
  have h3 := ganaScore2_le_12 gn bn
  have h4 := taraScore2_le_6 gn bn
  have h5 := yoniScore2_le_8 gn bn
  have h6 := grahaMaitriScore2_le_10 (raasiFromNakPada gn gp) (raasiFromNakPada bn bp)
  have h7 := bhakootScore2_le_14 (raasiFromNakPada gn gp) (raasiFromNakPada bn bp)
  have h8 := nadiScore2_le_16 bn gn
  omega

/-- South classical Graha Maitri (`raasi_adhipathi_array_south`). -/
def maitriSouth (gl bl : Nat) : Bool :=
  match gl, bl with
  | 0, 4 => true
  | 1, 3 | 1, 4 => true
  | 2, 3 | 2, 5 => true
  | 3, 1 | 3, 2 | 3, 4 | 3, 5 | 3, 6 => true
  | 4, 0 | 4, 1 | 4, 3 | 4, 5 | 4, 6 => true
  | 5, 2 | 5, 3 | 5, 4 | 5, 6 => true
  | 6, 3 | 6, 4 | 6, 5 => true
  | _, _ => false

/-- South classical Vashya match (`vasiya_list`). -/
def vashyaSouth (gr br : Nat) : Bool :=
  match gr - 1, br - 1 with
  | 0, 4 | 0, 7 => true
  | 1, 3 | 1, 6 => true
  | 2, 5 => true
  | 3, 7 | 3, 8 => true
  | 4, 6 => true
  | 5, 2 | 5, 11 => true
  | 6, 5 | 6, 9 => true
  | 7, 3 => true
  | 8, 11 => true
  | 9, 0 | 9, 10 => true
  | 10, 0 => true
  | 11, 9 => true
  | _, _ => false

/-- South Yoni enemy pairs. -/
def yoniEnemySouth (gy by_ : Nat) : Bool :=
  match gy, by_ with
  | 0, 8 | 8, 0 | 1, 13 | 13, 1 | 2, 11 | 11, 2
  | 3, 12 | 12, 3 | 3, 6 | 6, 3 | 4, 10 | 10, 4
  | 5, 6 | 6, 5 | 7, 9 | 9, 7 => true
  | _, _ => false

theorem yoniEnemySouth_symm (a b : Nat) :
    yoniEnemySouth a b = yoniEnemySouth b a := by
  unfold yoniEnemySouth
  by_cases ha : a < 14 <;> by_cases hb : b < 14
  · match a, b, ha, hb with
    | 0,0,_,_ | 0,1,_,_ | 0,2,_,_ | 0,3,_,_ | 0,4,_,_ | 0,5,_,_ | 0,6,_,_ | 0,7,_,_ | 0,8,_,_ | 0,9,_,_ | 0,10,_,_ | 0,11,_,_ | 0,12,_,_ | 0,13,_,_
    | 1,0,_,_ | 1,1,_,_ | 1,2,_,_ | 1,3,_,_ | 1,4,_,_ | 1,5,_,_ | 1,6,_,_ | 1,7,_,_ | 1,8,_,_ | 1,9,_,_ | 1,10,_,_ | 1,11,_,_ | 1,12,_,_ | 1,13,_,_
    | 2,0,_,_ | 2,1,_,_ | 2,2,_,_ | 2,3,_,_ | 2,4,_,_ | 2,5,_,_ | 2,6,_,_ | 2,7,_,_ | 2,8,_,_ | 2,9,_,_ | 2,10,_,_ | 2,11,_,_ | 2,12,_,_ | 2,13,_,_
    | 3,0,_,_ | 3,1,_,_ | 3,2,_,_ | 3,3,_,_ | 3,4,_,_ | 3,5,_,_ | 3,6,_,_ | 3,7,_,_ | 3,8,_,_ | 3,9,_,_ | 3,10,_,_ | 3,11,_,_ | 3,12,_,_ | 3,13,_,_
    | 4,0,_,_ | 4,1,_,_ | 4,2,_,_ | 4,3,_,_ | 4,4,_,_ | 4,5,_,_ | 4,6,_,_ | 4,7,_,_ | 4,8,_,_ | 4,9,_,_ | 4,10,_,_ | 4,11,_,_ | 4,12,_,_ | 4,13,_,_
    | 5,0,_,_ | 5,1,_,_ | 5,2,_,_ | 5,3,_,_ | 5,4,_,_ | 5,5,_,_ | 5,6,_,_ | 5,7,_,_ | 5,8,_,_ | 5,9,_,_ | 5,10,_,_ | 5,11,_,_ | 5,12,_,_ | 5,13,_,_
    | 6,0,_,_ | 6,1,_,_ | 6,2,_,_ | 6,3,_,_ | 6,4,_,_ | 6,5,_,_ | 6,6,_,_ | 6,7,_,_ | 6,8,_,_ | 6,9,_,_ | 6,10,_,_ | 6,11,_,_ | 6,12,_,_ | 6,13,_,_
    | 7,0,_,_ | 7,1,_,_ | 7,2,_,_ | 7,3,_,_ | 7,4,_,_ | 7,5,_,_ | 7,6,_,_ | 7,7,_,_ | 7,8,_,_ | 7,9,_,_ | 7,10,_,_ | 7,11,_,_ | 7,12,_,_ | 7,13,_,_
    | 8,0,_,_ | 8,1,_,_ | 8,2,_,_ | 8,3,_,_ | 8,4,_,_ | 8,5,_,_ | 8,6,_,_ | 8,7,_,_ | 8,8,_,_ | 8,9,_,_ | 8,10,_,_ | 8,11,_,_ | 8,12,_,_ | 8,13,_,_
    | 9,0,_,_ | 9,1,_,_ | 9,2,_,_ | 9,3,_,_ | 9,4,_,_ | 9,5,_,_ | 9,6,_,_ | 9,7,_,_ | 9,8,_,_ | 9,9,_,_ | 9,10,_,_ | 9,11,_,_ | 9,12,_,_ | 9,13,_,_
    | 10,0,_,_ | 10,1,_,_ | 10,2,_,_ | 10,3,_,_ | 10,4,_,_ | 10,5,_,_ | 10,6,_,_ | 10,7,_,_ | 10,8,_,_ | 10,9,_,_ | 10,10,_,_ | 10,11,_,_ | 10,12,_,_ | 10,13,_,_
    | 11,0,_,_ | 11,1,_,_ | 11,2,_,_ | 11,3,_,_ | 11,4,_,_ | 11,5,_,_ | 11,6,_,_ | 11,7,_,_ | 11,8,_,_ | 11,9,_,_ | 11,10,_,_ | 11,11,_,_ | 11,12,_,_ | 11,13,_,_
    | 12,0,_,_ | 12,1,_,_ | 12,2,_,_ | 12,3,_,_ | 12,4,_,_ | 12,5,_,_ | 12,6,_,_ | 12,7,_,_ | 12,8,_,_ | 12,9,_,_ | 12,10,_,_ | 12,11,_,_ | 12,12,_,_ | 12,13,_,_
    | 13,0,_,_ | 13,1,_,_ | 13,2,_,_ | 13,3,_,_ | 13,4,_,_ | 13,5,_,_ | 13,6,_,_ | 13,7,_,_ | 13,8,_,_ | 13,9,_,_ | 13,10,_,_ | 13,11,_,_ | 13,12,_,_ | 13,13,_,_ => rfl
  · match a, b, hb with | a, b + 14, _ => split <;> split <;> first | rfl | omega
  · match a, b, ha with | a + 14, b, _ => split <;> split <;> first | rfl | omega
  · match a, b, ha, hb with | a + 14, b + 14, _, _ => rfl

/-- Concrete self-check: same nakshatra/pada (Ashwini 1) has Nadi 0, Bhakoot 7, Yoni 4, Gana 6. -/
example : (computeNorth 1 1 1 1).nadi2 = 0 := by decide
example : (computeNorth 1 1 1 1).bhakoot2 = 14 := by decide
example : (computeNorth 1 1 1 1).yoni2 = 8 := by decide
example : (computeNorth 1 1 1 1).gana2 = 12 := by decide
example : (computeNorth 1 1 1 1).total2 = 50 := by decide

end LeanSpecFull.Match
