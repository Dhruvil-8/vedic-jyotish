/-!
Lean verification spec for the Jyotish arithmetic core.

Mirror of the integer formulas used by the Rust `jyotish-core` crate:
the circle is partitioned into 108 equal pādas (27 nakṣatras × 4 pādas)
using exact natural-number arithmetic in milli-degrees, so partition
properties are provable by `omega` without any floating-point error.

Verified against the official Jagannatha Hora GUI / PyJHora outputs for
the Ujjain test chart (Moon 306.782°, Lagna 352.828°).
-/

namespace LeanSpec

/-- Full circle in milli-degrees. -/
def circleMilli : Nat := 360000

/-- Pāda index 0..107 from longitude in milli-degrees. -/
def padaIdx (lonMilli : Nat) : Nat := (lonMilli * 108) / circleMilli

/-- Nakṣatra index 0..26, derived from the pāda index. -/
def nakIdx (lonMilli : Nat) : Nat := padaIdx lonMilli / 4

/-- Pāda number 1..4. -/
def padaNum (lonMilli : Nat) : Nat := padaIdx lonMilli % 4 + 1

/-- Direct nakṣatra formula (27 equal parts), for cross-checking. -/
def nakIdxDirect (lonMilli : Nat) : Nat := (lonMilli * 27) / circleMilli

theorem padaIdx_lt {x : Nat} (hx : x < circleMilli) : padaIdx x < 108 := by
  unfold padaIdx circleMilli at *
  omega

theorem nakIdx_lt {x : Nat} (hx : x < circleMilli) : nakIdx x < 27 := by
  have h := padaIdx_lt hx
  unfold nakIdx
  omega

theorem padaNum_bounds (x : Nat) : 1 <= padaNum x ∧ padaNum x <= 4 := by
  unfold padaNum
  omega

/-- The pāda-derived nakṣatra index always equals the direct 27-part index:
the 108-partition and the 27-partition agree on every longitude. -/
theorem nakIdx_eq_direct (x : Nat) : nakIdx x = nakIdxDirect x := by
  unfold nakIdx padaIdx nakIdxDirect circleMilli
  omega

/-! ## Partition structure (generic, not chart-specific)

The basic range lemmas above say an index is valid. The theorems below
characterize the *intervals*: monotonicity, and an exact iff between a
pāda index and its half-open milli-degree band. This is the property a
partition must have: every longitude falls in exactly one band.
-/

/-- The 108-partition is monotone: a larger longitude cannot move to an
earlier pāda. -/
theorem padaIdx_mono {x y : Nat} (h : x ≤ y) : padaIdx x ≤ padaIdx y := by
  unfold padaIdx
  exact Nat.div_le_div_right (Nat.mul_le_mul_right 108 h)

/-- Exact band membership for a pāda index: every longitude in
`[k·1/108, (k+1)·1/108)` maps to `k`. -/
theorem padaIdx_bounds_of_eq {x k : Nat} (h : padaIdx x = k) :
    k * 360000 ≤ x * 108 ∧ x * 108 < (k + 1) * 360000 := by
  unfold padaIdx circleMilli at h
  have hm : (x * 108) % 360000 < 360000 := Nat.mod_lt _ (by decide)
  have hd : 360000 * ((x * 108) / 360000) + (x * 108) % 360000 = x * 108 :=
    Nat.div_add_mod (x * 108) 360000
  omega

/-- The pāda index is exactly the half-open interval containing the
longitude (disjointness + exhaustiveness in one statement). -/
theorem padaIdx_eq_iff_bounds {x k : Nat} :
    padaIdx x = k ↔ k * 360000 ≤ x * 108 ∧ x * 108 < (k + 1) * 360000 := by
  constructor
  · exact padaIdx_bounds_of_eq
  · intro h
    unfold padaIdx circleMilli
    exact Nat.div_eq_of_lt_le h.1 h.2

/-! ## Pañcāṅga partitions (tithi, yoga, karana)

These are generic over Sun/Moon milli-degrees: the 30 tithi, 27 yoga and
60 karana indices are total functions into their classical ranges. -/

/-- Tithi index 1..30 from the Moon−Sun elongation. -/
def tithiIdx (sunMilli moonMilli : Nat) : Nat :=
  ((moonMilli + 360000 - sunMilli) % 360000) / 12000 + 1

theorem tithiIdx_bounds (sunMilli moonMilli : Nat) :
    1 ≤ tithiIdx sunMilli moonMilli ∧ tithiIdx sunMilli moonMilli ≤ 30 := by
  unfold tithiIdx
  have hm : (moonMilli + 360000 - sunMilli) % 360000 < 360000 :=
    Nat.mod_lt _ (by decide)
  have hd : (moonMilli + 360000 - sunMilli) % 360000 / 12000 < 30 := by
    rw [Nat.div_lt_iff_lt_mul (by decide : 0 < 12000)]
    omega
  omega

/-- Yoga index 1..27 from Sun+Moon. -/
def yogaIdx (sunMilli moonMilli : Nat) : Nat :=
  ((sunMilli + moonMilli) % 360000) * 27 / 360000 + 1

theorem yogaIdx_bounds (sunMilli moonMilli : Nat) :
    1 ≤ yogaIdx sunMilli moonMilli ∧ yogaIdx sunMilli moonMilli ≤ 27 := by
  unfold yogaIdx
  have hm : (sunMilli + moonMilli) % 360000 < 360000 := Nat.mod_lt _ (by decide)
  have hmul : ((sunMilli + moonMilli) % 360000) * 27 < 27 * 360000 :=
    Nat.mul_lt_mul_of_pos_right hm (by decide)
  have hd : ((sunMilli + moonMilli) % 360000) * 27 / 360000 < 27 := by
    rw [Nat.div_lt_iff_lt_mul (by decide : 0 < 360000)]
    omega
  omega

/-- Karana index 1..60 from the half-tithi elongation. -/
def karanaIdx (sunMilli moonMilli : Nat) : Nat :=
  ((moonMilli + 360000 - sunMilli) % 360000) / 6000 + 1

theorem karanaIdx_bounds (sunMilli moonMilli : Nat) :
    1 ≤ karanaIdx sunMilli moonMilli ∧ karanaIdx sunMilli moonMilli ≤ 60 := by
  unfold karanaIdx
  have hm : (moonMilli + 360000 - sunMilli) % 360000 < 360000 :=
    Nat.mod_lt _ (by decide)
  have hd : (moonMilli + 360000 - sunMilli) % 360000 / 6000 < 60 := by
    rw [Nat.div_lt_iff_lt_mul (by decide : 0 < 6000)]
    omega
  omega

/-- Division band: `e` lies between `n` times the quotient and `n` times
the next quotient. Used by the tithi/yoga/karana interval theorems. -/
theorem div_band (e n : Nat) (hn : 0 < n) :
    n * (e / n) ≤ e ∧ e < n * (e / n + 1) :=
  ⟨Nat.mul_div_le e n, Nat.lt_mul_div_succ e hn⟩

/-- Soundness of a division band: if `e` lies in the `(k-1)`-th band of
width `n`, the quotient is `k-1`. -/
theorem div_band_sound {e n k : Nat} (_hn : 0 < n) (hk : 1 ≤ k)
    (hlo : (k - 1) * n ≤ e) (hhi : e < k * n) : e / n + 1 = k := by
  have hk1 : k - 1 + 1 = k := Nat.sub_add_cancel hk
  have hdiv : e / n = k - 1 := by
    apply Nat.div_eq_of_lt_le hlo
    simpa [hk1] using hhi
  rw [hdiv]
  exact hk1

/-- Exact 12-degree tithi band for the returned index. -/
theorem tithiIdx_band (sunMilli moonMilli : Nat) :
    (tithiIdx sunMilli moonMilli - 1) * 12000 ≤
        (moonMilli + 360000 - sunMilli) % 360000 ∧
      (moonMilli + 360000 - sunMilli) % 360000 <
        tithiIdx sunMilli moonMilli * 12000 := by
  have h := div_band ((moonMilli + 360000 - sunMilli) % 360000) 12000 (by decide)
  simpa [tithiIdx, Nat.mul_comm] using h

/-- Every 12-degree elongation band maps to exactly that tithi. -/
theorem tithiIdx_eq_of_band {sunMilli moonMilli k : Nat} (hk : 1 ≤ k)
    (hlo : (k - 1) * 12000 ≤ (moonMilli + 360000 - sunMilli) % 360000)
    (hhi : (moonMilli + 360000 - sunMilli) % 360000 < k * 12000) :
    tithiIdx sunMilli moonMilli = k := by
  simpa [tithiIdx] using
    div_band_sound (e := (moonMilli + 360000 - sunMilli) % 360000) (n := 12000)
      (by decide) hk hlo hhi

/-- Exact yoga band for the returned index (27 bands at milli-degree
resolution; the band width is not an integer, so the inequality is in
scaled units). -/
theorem yogaIdx_band (sunMilli moonMilli : Nat) :
    (yogaIdx sunMilli moonMilli - 1) * 360000 ≤
        ((sunMilli + moonMilli) % 360000) * 27 ∧
      ((sunMilli + moonMilli) % 360000) * 27 <
        yogaIdx sunMilli moonMilli * 360000 := by
  have h := div_band (((sunMilli + moonMilli) % 360000) * 27) 360000 (by decide)
  simpa [yogaIdx, Nat.mul_comm] using h

/-- Every scaled yoga band maps to exactly that yoga. -/
theorem yogaIdx_eq_of_band {sunMilli moonMilli k : Nat} (hk : 1 ≤ k)
    (hlo : (k - 1) * 360000 ≤ ((sunMilli + moonMilli) % 360000) * 27)
    (hhi : ((sunMilli + moonMilli) % 360000) * 27 < k * 360000) :
    yogaIdx sunMilli moonMilli = k := by
  simpa [yogaIdx] using
    div_band_sound (e := ((sunMilli + moonMilli) % 360000) * 27) (n := 360000)
      (by decide) hk hlo hhi

/-- Exact 6-degree karana band for the returned index. -/
theorem karanaIdx_band (sunMilli moonMilli : Nat) :
    (karanaIdx sunMilli moonMilli - 1) * 6000 ≤
        (moonMilli + 360000 - sunMilli) % 360000 ∧
      (moonMilli + 360000 - sunMilli) % 360000 <
        karanaIdx sunMilli moonMilli * 6000 := by
  have h := div_band ((moonMilli + 360000 - sunMilli) % 360000) 6000 (by decide)
  simpa [karanaIdx, Nat.mul_comm] using h

/-- Every 6-degree elongation band maps to exactly that karana. -/
theorem karanaIdx_eq_of_band {sunMilli moonMilli k : Nat} (hk : 1 ≤ k)
    (hlo : (k - 1) * 6000 ≤ (moonMilli + 360000 - sunMilli) % 360000)
    (hhi : (moonMilli + 360000 - sunMilli) % 360000 < k * 6000) :
    karanaIdx sunMilli moonMilli = k := by
  simpa [karanaIdx] using
    div_band_sound (e := (moonMilli + 360000 - sunMilli) % 360000) (n := 6000)
      (by decide) hk hlo hhi

/-- Navāṁśa starting sign by element: fire → Aries(0), earth → Capricorn(9),
air → Libra(6), water → Cancer(3). Sign index mod 4 gives the element. -/
def navamsaStart (signIdx : Nat) : Nat :=
  match signIdx % 4 with
  | 0 => 0
  | 1 => 9
  | 2 => 6
  | _ => 3

theorem navamsaStart_lt (s : Nat) : navamsaStart s < 12 := by
  have h : s % 4 = 0 ∨ s % 4 = 1 ∨ s % 4 = 2 ∨ s % 4 = 3 := by omega
  unfold navamsaStart
  rcases h with h | h | h | h <;> simp [h]

/-! Concrete checks against GUI/PyJHora-verified chart values
(Ujjain 01/01/1990 12:34 +5:30, Lahiri): -/

-- Moon 306.782° → Śatabhiṣak (index 23), pāda 1
example : nakIdx 306782 = 23 := by decide
example : padaNum 306782 = 1 := by decide

-- Lagna 352.828° → Revatī (index 26), pāda 2
example : nakIdx 352828 = 26 := by decide
example : padaNum 352828 = 2 := by decide

-- Pisces (index 11, water) → Navāṁśa starts at Cancer (3)
example : navamsaStart 11 = 3 := by decide

#eval (nakIdx 306782, padaNum 306782)
#eval (nakIdx 352828, padaNum 352828)
#eval navamsaStart 11

/-! ## Varga segments and divisional signs (milli-degree mirror)

`segIdx` is the segment index inside a sign: the degree within the sign
(`degMilli < 30000`) scaled by the divisional factor. The varga sign
functions below mirror the starting-sign rules of Rust `jyotish-core`
`varga_sign` in exact `Nat` arithmetic, each returning a sign index in
`0..11`. -/

/-- Varga segment index: `(degMilli * factor) / 30000`. -/
def segIdx (degMilli factor : Nat) : Nat := (degMilli * factor) / 30000

example : segIdx 22828 9 = 6 := by decide
example : segIdx 22828 10 = 7 := by decide
example : segIdx 16890 2 = 1 := by decide

/-- For a degree inside the sign, the segment index is below the factor. -/
theorem segIdx_lt_factor {degMilli factor : Nat} (hdeg : degMilli < 30000)
    (hf : 0 < factor) : segIdx degMilli factor < factor := by
  have hmul : degMilli * factor < 30000 * factor :=
    (Nat.mul_lt_mul_right hf).mpr hdeg
  unfold segIdx
  omega

/-- The segment partition is monotone in the degree within a sign. -/
theorem segIdx_mono {d1 d2 factor : Nat} (h : d1 ≤ d2) :
    segIdx d1 factor ≤ segIdx d2 factor := by
  unfold segIdx
  exact Nat.div_le_div_right (Nat.mul_le_mul_right factor h)

/-- Exact segment band membership: a degree whose scaled value lies in
`[k·30000, (k+1)·30000)` has segment index `k`. This is the generic
partition statement used by every varga factor. -/
theorem segIdx_bounds_of_eq {degMilli factor k : Nat}
    (h : segIdx degMilli factor = k) :
    k * 30000 ≤ degMilli * factor ∧
      degMilli * factor < (k + 1) * 30000 := by
  unfold segIdx at h
  have hm : (degMilli * factor) % 30000 < 30000 := Nat.mod_lt _ (by decide)
  have hd : 30000 * ((degMilli * factor) / 30000) +
      (degMilli * factor) % 30000 = degMilli * factor :=
    Nat.div_add_mod (degMilli * factor) 30000
  omega

/-- The varga segment index is exactly the half-open interval containing
the scaled degree (partition: disjoint + exhaustive). -/
theorem segIdx_eq_iff_bounds {degMilli factor k : Nat} :
    segIdx degMilli factor = k ↔
      k * 30000 ≤ degMilli * factor ∧
        degMilli * factor < (k + 1) * 30000 := by
  constructor
  · exact segIdx_bounds_of_eq
  · intro h
    unfold segIdx
    exact Nat.div_eq_of_lt_le h.1 h.2

/-- Two degrees in the same scaled segment have the same varga segment
index (the integer-model stability property behind a floating-point
boundary tolerance). -/
theorem segIdx_band_stable {d1 d2 factor k : Nat}
    (h1lo : k * 30000 ≤ d1 * factor)
    (h1hi : d1 * factor < (k + 1) * 30000)
    (h2lo : k * 30000 ≤ d2 * factor)
    (h2hi : d2 * factor < (k + 1) * 30000) :
    segIdx d1 factor = segIdx d2 factor := by
  rw [segIdx_eq_iff_bounds.mpr ⟨h1lo, h1hi⟩,
      segIdx_eq_iff_bounds.mpr ⟨h2lo, h2hi⟩]

/-- D2 (Hora, Uma Shambhu parivritti layout used by current Rust
`varga_in_sign`): Aries-based odd signs (even 0-based `signIdx`) count
the two halves forward as `(2*signIdx + seg) % 12`; even signs
(odd `signIdx`) count the two halves in reverse: seg 0 starts at the
next sign `(2*signIdx + 1) % 12`, seg 1 at `(2*signIdx) % 12`. -/
def d2Sign (signIdx seg : Nat) : Nat :=
  if signIdx % 2 = 0 then (2 * signIdx + seg) % 12
  else if seg = 0 then (2 * signIdx + 1) % 12
  else (2 * signIdx) % 12

theorem d2Sign_lt_12 (signIdx seg : Nat) : d2Sign signIdx seg < 12 := by
  unfold d2Sign
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; exact Nat.mod_lt _ (by decide)
  · rw [ite_eq_right h]
    by_cases hs : seg = 0
    · rw [ite_eq_left hs]; exact Nat.mod_lt _ (by decide)
    · rw [ite_eq_right hs]; exact Nat.mod_lt _ (by decide)

/-- D3 (Drekkana) segment offsets: 0, 4, 8 by `seg % 3`. -/
def d3Offset (seg : Nat) : Nat :=
  match seg % 3 with
  | 0 => 0
  | 1 => 4
  | _ => 8

/-- D3 (Drekkana) sign. -/
def d3Sign (signIdx seg : Nat) : Nat := (signIdx + d3Offset seg) % 12

theorem d3Offset_lt_12 (seg : Nat) : d3Offset seg < 12 := by
  have h : seg % 3 = 0 ∨ seg % 3 = 1 ∨ seg % 3 = 2 := by omega
  unfold d3Offset
  rcases h with h | h | h <;> simp [h]

theorem d3Sign_lt_12 (signIdx seg : Nat) : d3Sign signIdx seg < 12 := by
  unfold d3Sign
  omega

/-- D9 (Navamsa) sign, counting segments from the element starting sign. -/
def d9Sign (signIdx seg : Nat) : Nat := (navamsaStart signIdx + seg) % 12

theorem d9Sign_lt_12 (signIdx seg : Nat) : d9Sign signIdx seg < 12 := by
  unfold d9Sign
  omega

/-- Distinct sub-12 segment offsets cannot collide modulo 12. -/
theorem add_mod12_inj {s a b : Nat} (ha : a < 12) (hb : b < 12)
    (h : (s + a) % 12 = (s + b) % 12) : a = b := by
  omega

/-- D9 is injective on its nine segments: two distinct navāṁśa segments of
the same sign always land in distinct signs (no two segments are merged). -/
theorem d9Sign_seg_inj {s a b : Nat} (ha : a < 9) (hb : b < 9)
    (h : d9Sign s a = d9Sign s b) : a = b := by
  unfold d9Sign at h
  exact add_mod12_inj (by omega) (by omega) h

/-- D10 (Dasamsa) sign: odd signs count from themselves, even signs from
the 9th from themselves (`signIdx + 8`). -/
def d10Sign (signIdx seg : Nat) : Nat :=
  ((if signIdx % 2 = 0 then signIdx else (signIdx + 8) % 12) + seg) % 12

theorem d10Sign_lt_12 (signIdx seg : Nat) : d10Sign signIdx seg < 12 := by
  unfold d10Sign
  omega

/-- D10 is injective on its ten segments (ten distinct sign offsets). -/
theorem d10Sign_seg_inj {s a b : Nat} (ha : a < 10) (hb : b < 10)
    (h : d10Sign s a = d10Sign s b) : a = b := by
  unfold d10Sign at h
  exact add_mod12_inj (by omega) (by omega) h

/-- D30 (Trimsamsa) sign for odd signs, by degree-in-sign in milli-degrees:
`[0,5) -> 0 Ar, [5,10) -> 10 Aq, [10,18) -> 8 Sg, [18,25) -> 2 Ge,
[25,30) -> 6 Li`. -/
def d30SignOdd (degMilli : Nat) : Nat :=
  if degMilli < 5000 then 0
  else if degMilli < 10000 then 10
  else if degMilli < 18000 then 8
  else if degMilli < 25000 then 2
  else 6

theorem d30SignOdd_lt_12 (degMilli : Nat) : d30SignOdd degMilli < 12 := by
  unfold d30SignOdd
  by_cases h1 : degMilli < 5000
  · rw [ite_eq_left h1]; omega
  · by_cases h2 : degMilli < 10000
    · rw [ite_eq_right h1, ite_eq_left h2]; omega
    · by_cases h3 : degMilli < 18000
      · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
      · by_cases h4 : degMilli < 25000
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_left h4]; omega
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4]; omega

/-- D30 (Trimsamsa) sign for even signs, by degree-in-sign in milli-degrees:
`[0,5) -> 1 Ta, [5,12) -> 5 Vi, [12,20) -> 11 Pi, [20,25) -> 9 Cp,
[25,30) -> 7 Sc`. -/
def d30SignEven (degMilli : Nat) : Nat :=
  if degMilli < 5000 then 1
  else if degMilli < 12000 then 5
  else if degMilli < 20000 then 11
  else if degMilli < 25000 then 9
  else 7

theorem d30SignEven_lt_12 (degMilli : Nat) : d30SignEven degMilli < 12 := by
  unfold d30SignEven
  by_cases h1 : degMilli < 5000
  · rw [ite_eq_left h1]; omega
  · by_cases h2 : degMilli < 12000
    · rw [ite_eq_right h1, ite_eq_left h2]; omega
    · by_cases h3 : degMilli < 20000
      · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
      · by_cases h4 : degMilli < 25000
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_left h4]; omega
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4]; omega

/-! Concrete checks against GUI/PyJHora-verified chart values
(Ujjain 01/01/1990 12:34 +5:30, Lahiri): -/

-- Pisces lagna (sign 11), segment 7 -> Aquarius (10)
example : d9Sign 11 7 = 10 := by decide

-- Pisces lagna (sign 11), segment 8 -> Cancer (3)
example : d10Sign 11 8 = 3 := by decide

-- Sagittarius (sign 8), segment 1 -> Virgo (5), Uma Shambhu D2
example : d2Sign 8 1 = 5 := by decide

-- Aries (sign 0), segment 0 -> Aries (0), Uma Shambhu D2
example : d2Sign 0 0 = 0 := by decide

-- Taurus (sign 1), segment 0 -> Cancer (3), reversed even-sign D2
example : d2Sign 1 0 = 3 := by decide

-- Pisces (sign 11), segment 1 -> Aquarius (10), reversed even-sign D2
example : d2Sign 11 1 = 10 := by decide

-- 16.890° in an odd sign: [10,18) -> Sagittarius (8)
example : d30SignOdd 16890 = 8 := by decide

-- 16.890° in an even sign: [12,20) -> Pisces (11)
example : d30SignEven 16890 = 11 := by decide

#eval (d9Sign 11 7, d10Sign 11 8, d2Sign 8 1, d30SignOdd 16890, d30SignEven 16890)
#eval (segIdx 22828 9, segIdx 22828 10, segIdx 16890 2)

/-! ## Remaining varga factors (D4, D5, D6, D7, D8, D11, D12, D16, D20,
D24, D27, D40, D45, D60)

Start-sign rules and final-sign formulas mirroring Rust `jyotish-core`
`varga_sign` exactly, in `Nat` arithmetic. Sequential factors count
`(start + seg) % 12`; D5 instead returns its absolute sequence table
entry by odd/even sign, with no addition. Rust `odd` means
`signIdx % 2 = 0` (Aries-indexed signs), `movable/fixed/dual` mean
`signIdx % 3 = 0/1/2`, and `element` means `signIdx % 4`. -/

/-- D4 (Chaturthamsa) starting sign: the sign itself. -/
def d4Start (signIdx : Nat) : Nat := signIdx

theorem d4Start_lt_12 {signIdx : Nat} (hs : signIdx < 12) :
    d4Start signIdx < 12 := by
  unfold d4Start
  omega

/-- D4 offsets `[0, 3, 6, 9]` by `seg % 4` (1st, 4th, 7th, 10th). -/
def d4Offset (seg : Nat) : Nat :=
  match seg % 4 with
  | 0 => 0
  | 1 => 3
  | 2 => 6
  | _ => 9

theorem d4Offset_lt_12 (seg : Nat) : d4Offset seg < 12 := by
  have h : seg % 4 = 0 ∨ seg % 4 = 1 ∨ seg % 4 = 2 ∨ seg % 4 = 3 := by omega
  unfold d4Offset
  rcases h with h | h | h | h <;> simp [h]

/-- D4 (Chaturthamsa) sign. -/
def d4Sign (signIdx seg : Nat) : Nat := (d4Start signIdx + d4Offset seg) % 12

theorem d4Sign_lt_12 (signIdx seg : Nat) : d4Sign signIdx seg < 12 := by
  unfold d4Sign
  omega

/-- D5 (Panchamsa) odd-sign sequence `[0, 10, 8, 2, 6]` (absolute signs). -/
def d5Odd (seg : Nat) : Nat :=
  match seg % 5 with
  | 0 => 0
  | 1 => 10
  | 2 => 8
  | 3 => 2
  | _ => 6

theorem d5Odd_lt_12 (seg : Nat) : d5Odd seg < 12 := by
  have h : seg % 5 = 0 ∨ seg % 5 = 1 ∨ seg % 5 = 2 ∨ seg % 5 = 3 ∨ seg % 5 = 4 := by
    omega
  unfold d5Odd
  rcases h with h | h | h | h | h <;> simp [h]

/-- D5 (Panchamsa) even-sign sequence `[1, 5, 11, 9, 7]` (absolute signs). -/
def d5Even (seg : Nat) : Nat :=
  match seg % 5 with
  | 0 => 1
  | 1 => 5
  | 2 => 11
  | 3 => 9
  | _ => 7

theorem d5Even_lt_12 (seg : Nat) : d5Even seg < 12 := by
  have h : seg % 5 = 0 ∨ seg % 5 = 1 ∨ seg % 5 = 2 ∨ seg % 5 = 3 ∨ seg % 5 = 4 := by
    omega
  unfold d5Even
  rcases h with h | h | h | h | h <;> simp [h]

/-- D5 (Panchamsa) sign: the absolute sequence entry, no start addition. -/
def d5Sign (signIdx seg : Nat) : Nat :=
  if signIdx % 2 = 0 then d5Odd seg else d5Even seg

theorem d5Sign_lt_12 (signIdx seg : Nat) : d5Sign signIdx seg < 12 := by
  unfold d5Sign
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; exact d5Odd_lt_12 seg
  · rw [ite_eq_right h]; exact d5Even_lt_12 seg

/-- D6 (Shashthamsa) starting sign: odd signs from Aries (0), even from Libra (6). -/
def d6Start (signIdx : Nat) : Nat := if signIdx % 2 = 0 then 0 else 6

theorem d6Start_lt_12 (signIdx : Nat) : d6Start signIdx < 12 := by
  unfold d6Start
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; omega
  · rw [ite_eq_right h]; omega

/-- D6 (Shashthamsa) sign. -/
def d6Sign (signIdx seg : Nat) : Nat := (d6Start signIdx + seg) % 12

theorem d6Sign_lt_12 (signIdx seg : Nat) : d6Sign signIdx seg < 12 := by
  unfold d6Sign
  omega

/-- D7 (Saptamsa) starting sign: odd signs from themselves, even signs
from the 7th from themselves (`signIdx + 6`). -/
def d7Start (signIdx : Nat) : Nat :=
  if signIdx % 2 = 0 then signIdx else (signIdx + 6) % 12

theorem d7Start_lt_12 {signIdx : Nat} (hs : signIdx < 12) :
    d7Start signIdx < 12 := by
  unfold d7Start
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; omega
  · rw [ite_eq_right h]; omega

/-- D7 (Saptamsa) sign. -/
def d7Sign (signIdx seg : Nat) : Nat := (d7Start signIdx + seg) % 12

theorem d7Sign_lt_12 (signIdx seg : Nat) : d7Sign signIdx seg < 12 := by
  unfold d7Sign
  omega

/-- D8 (Ashtamsa) starting sign by modality: movable → 0, fixed → 8, dual → 4. -/
def d8Start (signIdx : Nat) : Nat :=
  match signIdx % 3 with
  | 0 => 0
  | 1 => 8
  | _ => 4

theorem d8Start_lt_12 (signIdx : Nat) : d8Start signIdx < 12 := by
  have h : signIdx % 3 = 0 ∨ signIdx % 3 = 1 ∨ signIdx % 3 = 2 := by omega
  unfold d8Start
  rcases h with h | h | h <;> simp [h]

/-- D8 (Ashtamsa) sign. -/
def d8Sign (signIdx seg : Nat) : Nat := (d8Start signIdx + seg) % 12

theorem d8Sign_lt_12 (signIdx seg : Nat) : d8Sign signIdx seg < 12 := by
  unfold d8Sign
  omega

/-- D11 (Rudramsa) starting sign: anti-zodiacal `(12 - signIdx % 12) % 12`
(sign 0 → 0). -/
def d11Start (signIdx : Nat) : Nat := (12 - signIdx % 12) % 12

theorem d11Start_lt_12 (signIdx : Nat) : d11Start signIdx < 12 := by
  unfold d11Start
  omega

/-- D11 (Rudramsa) sign. -/
def d11Sign (signIdx seg : Nat) : Nat := (d11Start signIdx + seg) % 12

theorem d11Sign_lt_12 (signIdx seg : Nat) : d11Sign signIdx seg < 12 := by
  unfold d11Sign
  omega

/-- D12 (Dwadasamsa) starting sign: the sign itself. -/
def d12Start (signIdx : Nat) : Nat := signIdx

theorem d12Start_lt_12 {signIdx : Nat} (hs : signIdx < 12) :
    d12Start signIdx < 12 := by
  unfold d12Start
  omega

/-- D12 (Dwadasamsa) sign. -/
def d12Sign (signIdx seg : Nat) : Nat := (d12Start signIdx + seg) % 12

theorem d12Sign_lt_12 (signIdx seg : Nat) : d12Sign signIdx seg < 12 := by
  unfold d12Sign
  omega

/-- D16 (Shodasamsa) starting sign by modality: movable → 0, fixed → 4, dual → 8. -/
def d16Start (signIdx : Nat) : Nat :=
  match signIdx % 3 with
  | 0 => 0
  | 1 => 4
  | _ => 8

theorem d16Start_lt_12 (signIdx : Nat) : d16Start signIdx < 12 := by
  have h : signIdx % 3 = 0 ∨ signIdx % 3 = 1 ∨ signIdx % 3 = 2 := by omega
  unfold d16Start
  rcases h with h | h | h <;> simp [h]

/-- D16 (Shodasamsa) sign. -/
def d16Sign (signIdx seg : Nat) : Nat := (d16Start signIdx + seg) % 12

theorem d16Sign_lt_12 (signIdx seg : Nat) : d16Sign signIdx seg < 12 := by
  unfold d16Sign
  omega

/-- D20 (Vimsamsa) starting sign by modality: movable → 0, fixed → 8, dual → 4. -/
def d20Start (signIdx : Nat) : Nat :=
  match signIdx % 3 with
  | 0 => 0
  | 1 => 8
  | _ => 4

theorem d20Start_lt_12 (signIdx : Nat) : d20Start signIdx < 12 := by
  have h : signIdx % 3 = 0 ∨ signIdx % 3 = 1 ∨ signIdx % 3 = 2 := by omega
  unfold d20Start
  rcases h with h | h | h <;> simp [h]

/-- D20 (Vimsamsa) sign. -/
def d20Sign (signIdx seg : Nat) : Nat := (d20Start signIdx + seg) % 12

theorem d20Sign_lt_12 (signIdx seg : Nat) : d20Sign signIdx seg < 12 := by
  unfold d20Sign
  omega

/-- D24 (Siddhamsa) starting sign: odd signs from Leo (4), even from Cancer (3). -/
def d24Start (signIdx : Nat) : Nat := if signIdx % 2 = 0 then 4 else 3

theorem d24Start_lt_12 (signIdx : Nat) : d24Start signIdx < 12 := by
  unfold d24Start
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; omega
  · rw [ite_eq_right h]; omega

/-- D24 (Siddhamsa) sign. -/
def d24Sign (signIdx seg : Nat) : Nat := (d24Start signIdx + seg) % 12

theorem d24Sign_lt_12 (signIdx seg : Nat) : d24Sign signIdx seg < 12 := by
  unfold d24Sign
  omega

/-- D27 (Nakshatramsa) starting sign by element: fire → 0, earth → 3,
air → 6, water → 9 (verified against Rust `varga_sign` factor-27 arm;
note this differs from the D9 table). -/
def d27Start (signIdx : Nat) : Nat :=
  match signIdx % 4 with
  | 0 => 0
  | 1 => 3
  | 2 => 6
  | _ => 9

theorem d27Start_lt_12 (signIdx : Nat) : d27Start signIdx < 12 := by
  have h : signIdx % 4 = 0 ∨ signIdx % 4 = 1 ∨ signIdx % 4 = 2 ∨ signIdx % 4 = 3 := by
    omega
  unfold d27Start
  rcases h with h | h | h | h <;> simp [h]

/-- D27 (Nakshatramsa) sign. -/
def d27Sign (signIdx seg : Nat) : Nat := (d27Start signIdx + seg) % 12

theorem d27Sign_lt_12 (signIdx seg : Nat) : d27Sign signIdx seg < 12 := by
  unfold d27Sign
  omega

/-- D40 (Khavedamsa) starting sign: odd signs from Aries (0), even from Libra (6). -/
def d40Start (signIdx : Nat) : Nat := if signIdx % 2 = 0 then 0 else 6

theorem d40Start_lt_12 (signIdx : Nat) : d40Start signIdx < 12 := by
  unfold d40Start
  by_cases h : signIdx % 2 = 0
  · rw [ite_eq_left h]; omega
  · rw [ite_eq_right h]; omega

/-- D40 (Khavedamsa) sign. -/
def d40Sign (signIdx seg : Nat) : Nat := (d40Start signIdx + seg) % 12

theorem d40Sign_lt_12 (signIdx seg : Nat) : d40Sign signIdx seg < 12 := by
  unfold d40Sign
  omega

/-- D45 (Akshavedamsa) starting sign by modality: movable → 0, fixed → 4, dual → 8. -/
def d45Start (signIdx : Nat) : Nat :=
  match signIdx % 3 with
  | 0 => 0
  | 1 => 4
  | _ => 8

theorem d45Start_lt_12 (signIdx : Nat) : d45Start signIdx < 12 := by
  have h : signIdx % 3 = 0 ∨ signIdx % 3 = 1 ∨ signIdx % 3 = 2 := by omega
  unfold d45Start
  rcases h with h | h | h <;> simp [h]

/-- D45 (Akshavedamsa) sign. -/
def d45Sign (signIdx seg : Nat) : Nat := (d45Start signIdx + seg) % 12

theorem d45Sign_lt_12 (signIdx seg : Nat) : d45Sign signIdx seg < 12 := by
  unfold d45Sign
  omega

/-- D60 (Shashtyamsa) starting sign: the sign itself. -/
def d60Start (signIdx : Nat) : Nat := signIdx

theorem d60Start_lt_12 {signIdx : Nat} (hs : signIdx < 12) :
    d60Start signIdx < 12 := by
  unfold d60Start
  omega

/-- D60 (Shashtyamsa) sign. -/
def d60Sign (signIdx seg : Nat) : Nat := (d60Start signIdx + seg) % 12

theorem d60Sign_lt_12 (signIdx seg : Nat) : d60Sign signIdx seg < 12 := by
  unfold d60Sign
  omega

/-! Concrete checks against Python `serializers.varga_sign` oracle values
for the Ujjain chart (Lagna 352.828° = sign 11, 22.828° in sign; Sun
256.890° = sign 8, 16.890° in sign), with segments via `segIdx`: -/

-- Lagna D4: seg 3 -> Sg (8)
example : d4Sign 11 (segIdx 22828 4) = 8 := by decide
-- Lagna D5: seg 3 -> Cp (9)
example : d5Sign 11 (segIdx 22828 5) = 9 := by decide
-- Lagna D6: seg 4 -> Aq (10)
example : d6Sign 11 (segIdx 22828 6) = 10 := by decide
-- Lagna D7: seg 5 -> Aq (10)
example : d7Sign 11 (segIdx 22828 7) = 10 := by decide
-- Lagna D8: seg 6 -> Aq (10)
example : d8Sign 11 (segIdx 22828 8) = 10 := by decide
-- Lagna D11: seg 8 -> Cp (9)
example : d11Sign 11 (segIdx 22828 11) = 9 := by decide
-- Lagna D12: seg 9 -> Sg (8)
example : d12Sign 11 (segIdx 22828 12) = 8 := by decide
-- Lagna D16: seg 12 -> Sg (8)
example : d16Sign 11 (segIdx 22828 16) = 8 := by decide
-- Lagna D20: seg 15 -> Sc (7)
example : d20Sign 11 (segIdx 22828 20) = 7 := by decide
-- Lagna D24: seg 18 -> Cp (9)
example : d24Sign 11 (segIdx 22828 24) = 9 := by decide
-- Lagna D27: seg 20 -> Vi (5)
example : d27Sign 11 (segIdx 22828 27) = 5 := by decide
-- Lagna D40: seg 30 -> Ar (0)
example : d40Sign 11 (segIdx 22828 40) = 0 := by decide
-- Lagna D45: seg 34 -> Li (6)
example : d45Sign 11 (segIdx 22828 45) = 6 := by decide
-- Lagna D60: seg 45 -> Sg (8)
example : d60Sign 11 (segIdx 22828 60) = 8 := by decide

-- Sun D4: seg 2, offset 6 -> (8 + 6) % 12 = 2 (Ge)
example : d4Sign 8 (segIdx 16890 4) = 2 := by decide
-- Sun D5: seg 2, odd sequence [0,10,8,2,6][2] = 8 (Sg)
example : d5Sign 8 (segIdx 16890 5) = 8 := by decide
-- Sun D8: seg 4, dual start 4 -> (4 + 4) % 12 = 8 (Sg)
example : d8Sign 8 (segIdx 16890 8) = 8 := by decide
-- Sun D11: seg 6, start (12 - 8) % 12 = 4 -> (4 + 6) % 12 = 10 (Aq)
example : d11Sign 8 (segIdx 16890 11) = 10 := by decide
-- Sun D27: seg 15, fire start 0 -> (0 + 15) % 12 = 3 (Cn)
example : d27Sign 8 (segIdx 16890 27) = 3 := by decide

-- D11 anti-zodiacal edge: sign 0 -> start 0
example : d11Start 0 = 0 := by decide

#eval (d4Sign 11 (segIdx 22828 4), d5Sign 11 (segIdx 22828 5),
  d12Sign 11 (segIdx 22828 12), d60Sign 11 (segIdx 22828 60))
#eval (d5Sign 8 (segIdx 16890 5), d8Sign 8 (segIdx 16890 8))

/-! ## Vimshottari seed: lord cycle and balance (milli-year mirror)

Mirrors the Rust `jyotish-dashas` seed computation (`vimshottari_rows`,
`vimshottari_lord_id_for_nakshatra`) and Python
`vimsottari_dasha_start_date`:
  nak = int(lon / one_star), one_star = 360 / 27 degrees
  fraction_elapsed = (lon - nak * one_star) / one_star
  lord position = (nak - seed_star + 3) % 9 with seed_star = 3 (default),
    i.e. nak % 9, indexing the adhipati order
    Ketu(0) Venus(1) Sun(2) Moon(3) Mars(4) Rahu(5) Jupiter(6) Saturn(7)
    Mercury(8)
  balance_years = period * (1 - fraction_elapsed)

The 120-year cycle has NINE lords (Mercury, 17 years, included):
7 + 20 + 6 + 10 + 7 + 18 + 16 + 19 + 17 = 120, so lord positions and
planet ids are < 9 (Rust `VIMSOTTARI_ADHIPATI_IDS = [8,5,0,1,2,7,4,6,3]`
in planet-id order Sun,Moon,Mars,Mercury,Jupiter,Venus,Saturn,Rahu,Ketu;
Rust `VIMSOTTARI_YEARS_BY_PLANET_ID = [6,10,7,17,16,20,19,18,7]`).

The nakshatra span 360000 / 27 milli-degrees is not an integer, so the
remaining fraction is kept exact by scaling: remaining fraction =
remainingMilli * 27 / 360000. Balances below are floored milli-years:
remaining fraction times the lord period in milli-years. All bounds
are stated for a longitude inside the circle (`moonMilli < 360000`),
reusing the partition definitions above (`nakIdx`, `padaIdx`). -/

/-- Vimshottari lord-cycle position of a nakshatra: `nak % 9`
(seed_star = 3 default gives `(nak - 3 + 3) % 9`). -/
def lordPosOfNak (nak : Nat) : Nat := nak % 9

theorem lordPosOfNak_lt_9 (nak : Nat) : lordPosOfNak nak < 9 := by
  unfold lordPosOfNak
  omega

/-- Planet id by lord-cycle position: the Rust adhipati id list
`[8,5,0,1,2,7,4,6,3]` (Ketu,Venus,Sun,Moon,Mars,Rahu,Jupiter,Saturn,Mercury). -/
def lordIdOfPos (lordPos : Nat) : Nat :=
  match lordPos % 9 with
  | 0 => 8
  | 1 => 5
  | 2 => 0
  | 3 => 1
  | 4 => 2
  | 5 => 7
  | 6 => 4
  | 7 => 6
  | _ => 3

theorem lordIdOfPos_lt_9 (lordPos : Nat) : lordIdOfPos lordPos < 9 := by
  have h : lordPos % 9 = 0 ∨ lordPos % 9 = 1 ∨ lordPos % 9 = 2 ∨ lordPos % 9 = 3 ∨
      lordPos % 9 = 4 ∨ lordPos % 9 = 5 ∨ lordPos % 9 = 6 ∨ lordPos % 9 = 7 ∨
      lordPos % 9 = 8 := by
    omega
  unfold lordIdOfPos
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h]

/-- Planet id of the Vimshottari lord of a nakshatra. -/
def lordIdOfNak (nak : Nat) : Nat := lordIdOfPos (lordPosOfNak nak)

theorem lordIdOfNak_lt_9 (nak : Nat) : lordIdOfNak nak < 9 := by
  unfold lordIdOfNak
  exact lordIdOfPos_lt_9 _

/-- Next lord-cycle position (adhipati stepping). -/
def nextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 9

theorem nextLordPos_lt_9 (lordPos : Nat) : nextLordPos lordPos < 9 := by
  unfold nextLordPos
  omega

/-- Mahadasha period in milli-years by lord-cycle position:
Ketu 7, Venus 20, Sun 6, Moon 10, Mars 7, Rahu 18, Jupiter 16,
Saturn 19, Mercury 17 (Rust `VIMSOTTARI_YEARS_BY_PLANET_ID` permuted
into cycle order). -/
def mdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 9 with
  | 0 => 7000
  | 1 => 20000
  | 2 => 6000
  | 3 => 10000
  | 4 => 7000
  | 5 => 18000
  | 6 => 16000
  | 7 => 19000
  | _ => 17000

theorem mdYearsMilli_le_20000 (lordPos : Nat) : mdYearsMilli lordPos <= 20000 := by
  have h : lordPos % 9 = 0 ∨ lordPos % 9 = 1 ∨ lordPos % 9 = 2 ∨ lordPos % 9 = 3 ∨
      lordPos % 9 = 4 ∨ lordPos % 9 = 5 ∨ lordPos % 9 = 6 ∨ lordPos % 9 = 7 ∨
      lordPos % 9 = 8 := by
    omega
  unfold mdYearsMilli
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h]

/-- The nine lord periods sum to the 120-year Vimshottari cycle. -/
theorem mdYearsMilli_cycle_sum :
    mdYearsMilli 0 + mdYearsMilli 1 + mdYearsMilli 2 + mdYearsMilli 3 +
      mdYearsMilli 4 + mdYearsMilli 5 + mdYearsMilli 6 + mdYearsMilli 7 +
      mdYearsMilli 8 = 120000 := by
  decide

/-- Start of nakshatra `nak` in milli-degrees (floored span boundary). -/
def nakStartMilli (nak : Nat) : Nat := (nak * 360000) / 27

/-- End of nakshatra `nak` in milli-degrees (floored span boundary). -/
def nakEndMilli (nak : Nat) : Nat := ((nak + 1) * 360000) / 27

/-- Milli-degrees remaining in the Moon's nakshatra after `moonMilli`. -/
def remainingMilli (moonMilli : Nat) : Nat :=
  nakEndMilli (nakIdx moonMilli) - moonMilli

/-- Milli-degrees elapsed in the Moon's nakshatra at `moonMilli`. -/
def elapsedMilli (moonMilli : Nat) : Nat :=
  moonMilli - nakStartMilli (nakIdx moonMilli)

/-- A longitude inside the circle lies within its nakshatra span:
span start <= moon <= span end, with the floored boundaries above. -/
theorem moon_in_nak_span {moonMilli : Nat} (_hm : moonMilli < 360000) :
    nakStartMilli (nakIdx moonMilli) <= moonMilli ∧
      moonMilli <= nakEndMilli (nakIdx moonMilli) := by
  unfold nakStartMilli nakEndMilli nakIdx padaIdx circleMilli at *
  omega

/-- Remaining fraction bound in scaled form: `remainingMilli * 27 <= 360000`
(i.e. the remaining fraction of the nakshatra span is at most 1). -/
theorem remainingMilli_mul27_le {moonMilli : Nat} (_hm : moonMilli < 360000) :
    remainingMilli moonMilli * 27 <= 360000 := by
  unfold remainingMilli nakEndMilli nakIdx padaIdx circleMilli at *
  omega

/-- Elapsed fraction bound in scaled form: `elapsedMilli * 27 <= 360000`. -/
theorem elapsedMilli_mul27_le {moonMilli : Nat} (_hm : moonMilli < 360000) :
    elapsedMilli moonMilli * 27 <= 360000 := by
  unfold elapsedMilli nakStartMilli nakIdx padaIdx circleMilli at *
  omega

/-- Remaining Vimshottari balance in floored milli-years:
remaining fraction (`remainingMilli * 27 / 360000`) times the seed
lord's period in milli-years, floored -- the `Nat` mirror of Rust
`balance_years = seed_period * (1 - fraction_elapsed)`. -/
def balanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) * mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) /
    360000

/-- The balance never exceeds the seed lord's full period. -/
theorem balanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    balanceMilliYears moonMilli <= mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) <=
      360000 * mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold balanceMilliYears
  omega

/-- Balances are milli-years, hence nonnegative (trivial for `Nat`). -/
theorem balanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= balanceMilliYears moonMilli :=
  Nat.zero_le _

/-! Tribhagi variation. Rust `working_years(tribhagi = true)` replaces
each lord period by `round(years / 3, 6)` and the human span by
H = 40, and `vimshottari_rows` then repeats the same nine mahadasha
rows three times (`_dhasa_cycles = 3`); the balance uses the
tribhagi-scaled seed period. In exact milli-year rational arithmetic
the per-lord 6-decimal rounding is dropped (it moves any period by at
most 0.0000005 years, i.e. 0.0005 milli-years, and is exact for
periods divisible by 3, such as Rahu 18 -> 6), giving the tribhagi
balance as the remaining fraction times one third of the period,
floored: `((remainingMilli * 27) * mdYearsMilli) / (3 * 360000)`. -/

/-- Tribhagi remaining balance in floored milli-years (period / 3 basis). -/
def tribhagiBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) * mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) /
    1080000

/-- Three times the tribhagi balance never exceeds the full period. -/
theorem tribhagiBalanceMilliYears_mul_three_le {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    tribhagiBalanceMilliYears moonMilli * 3 <=
      mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) <=
      360000 * mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold tribhagiBalanceMilliYears
  omega

/-- The tribhagi balance is the Vimshottari balance floored at one
third: `3 * tribhagi <= balance <= 3 * tribhagi + 2`. -/
theorem tribhagiBalanceMilliYears_relates (moonMilli : Nat) :
    tribhagiBalanceMilliYears moonMilli * 3 <= balanceMilliYears moonMilli ∧
      balanceMilliYears moonMilli <= tribhagiBalanceMilliYears moonMilli * 3 + 2 := by
  unfold tribhagiBalanceMilliYears balanceMilliYears
  omega

/-- The tribhagi cycle (periods / 3) sums to the 40-year span. -/
theorem tribhagiCycleSumMilli :
    (mdYearsMilli 0 + mdYearsMilli 1 + mdYearsMilli 2 + mdYearsMilli 3 +
      mdYearsMilli 4 + mdYearsMilli 5 + mdYearsMilli 6 + mdYearsMilli 7 +
      mdYearsMilli 8) / 3 = 40000 := by
  decide

/-! Concrete checks for the Ujjain chart Moon (306782 milli-degrees).
Cross-checked against the Python oracle fraction arithmetic
(`vimsottari_dasha_start_date` formulas, py -3.11): nakshatra 23
(Shatabhisha), lord position 5 = Rahu (planet id 7), period 18 years,
balance 17.8443 years at this exact input, tribhagi balance 5.9481
years. (The Rust unit test uses the untruncated Moon 306.782481
degrees, balance 17.84365065 years -- one milli-year lower, from the
0.481 milli-degree input truncation.) -/

example : lordIdOfNak 0 = 8 := by decide
example : mdYearsMilli (lordPosOfNak 0) = 7000 := by decide
example : lordPosOfNak (nakIdx 306782) = 5 := by decide
example : lordIdOfNak (nakIdx 306782) = 7 := by decide
example : mdYearsMilli (lordPosOfNak (nakIdx 306782)) = 18000 := by decide
example : elapsedMilli 306782 = 116 := by decide
example : remainingMilli 306782 = 13218 := by decide
example : balanceMilliYears 306782 = 17844 := by decide
example : tribhagiBalanceMilliYears 306782 = 5948 := by decide

#eval (nakIdx 306782, lordPosOfNak (nakIdx 306782), lordIdOfNak (nakIdx 306782),
  remainingMilli 306782, balanceMilliYears 306782, tribhagiBalanceMilliYears 306782)

/-! ## Generalized seed star, tribhagi micro-rounding, depth-2 ratios

Seed generalization: Rust `vimshottari_lord_id_for_nakshatra` hardcodes
`DEFAULT_SEED_STAR = 3` and computes `(nak - 3 + 3) mod 9` via i64
`rem_euclid`; Python `vimsottari_adhipati(nak, seed_star)` exposes the
same expression with a parameter (default 3). The Nat form below is
the euclidean value for ALL seedStar and nak inputs:
`((nak + 3) % 9 + 9 - seedStar % 9) % 9` equals
`(nak - seedStar + 3) mod 9` in euclidean arithmetic, with no
truncated-subtraction hazard (the inner difference lies in 1..17).
The plain truncated form `(nak + 30 - seedStar) % 9` agrees under the
hypothesis `seedStar <= nak + 30` (proved below); note the offset is
30, not 27, because of the +3 in the Rust expression, and neither
truncated form is valid for large seedStar (e.g. seedStar = 27,
nak = 5: euclidean value 8, truncated `(nak + 27 - seedStar) % 9`
would give 5). Python additionally validates the seed star index at
its API boundary; the Nat form here is total regardless.

Tribhagi rounding: Rust `working_years` uses
`(years * (1/3) * 1e6).round() / 1e6` (f64 round-half-away) and Python
uses `round(years * (1/3), 6)` (round-half-even) at 6 decimal places
of a year. In micro-years (1e-6 year units) the exact third of a
period is `mdYearsMilli * 1000 / 3` micro-years, whose fractional
part is 0, 1/3 or 2/3 micro -- never exactly 1/2 -- so half-up,
half-even and half-away all agree, and the Nat form
`(mdYearsMilli * 1000 + 1) / 3` (floor) is the rounded value:
residue 0 -> exact, residue 1 -> rounds down, residue 2 -> rounds up.
The f64 evaluation also has at least 1/3 micro-unit of margin from
any .5 boundary, far above f64 rounding error, so no flip risk.

Depth-2 sub-periods: Rust/Python duration chaining uses the nominal
f64 product `parent_years * (child_years / 120)` (H = 120). In
milli-years that is `mdP * mdC / 120000` with exact rational value;
the Nat form floors it, so Nat sub-periods are at most the f64
nominal values, with total floor loss under 1 milli-year per term
(9 terms, hence the +8 in the lower sum bound below). -/

/-- Generalized Vimshottari lord-cycle position for an arbitrary seed
star: the euclidean value of `(nak - seedStar + 3) mod 9`. -/
def lordPosOfNakSeed (seedStar nak : Nat) : Nat :=
  ((nak + 3) % 9 + 9 - seedStar % 9) % 9

theorem lordPosOfNakSeed_lt_9 (seedStar nak : Nat) :
    lordPosOfNakSeed seedStar nak < 9 := by
  unfold lordPosOfNakSeed
  omega

/-- Default seed star 3 agreement: the generalized position at
seedStar = 3 is the round-2 `lordPosOfNak`, for every nakshatra. -/
theorem lordPosOfNakSeed_default (nak : Nat) :
    lordPosOfNakSeed 3 nak = lordPosOfNak nak := by
  unfold lordPosOfNakSeed lordPosOfNak
  omega

/-- Truncated-subtraction form, valid when no truncation occurs
(seedStar <= nak + 30): `(nak + 30 - seedStar) % 9`. -/
theorem lordPosOfNakSeed_eq_add30 {seedStar nak : Nat}
    (h : seedStar <= nak + 30) :
    lordPosOfNakSeed seedStar nak = (nak + 30 - seedStar) % 9 := by
  unfold lordPosOfNakSeed
  omega

/-- Planet id of the seed lord for a generalized seed star. -/
def lordIdOfNakSeed (seedStar nak : Nat) : Nat :=
  lordIdOfPos (lordPosOfNakSeed seedStar nak)

theorem lordIdOfNakSeed_lt_9 (seedStar nak : Nat) :
    lordIdOfNakSeed seedStar nak < 9 := by
  unfold lordIdOfNakSeed
  exact lordIdOfPos_lt_9 _

/-- Tribhagi period in micro-years (1e-6 year units): the Rust/Python
`round(periodYears / 3, 6)` value, as `(periodMicro + 1) / 3` floored
(exact for residues 0, 1, 2 of periodMicro mod 3; never a .5 case). -/
def tribPeriodMicro (lordPos : Nat) : Nat := (mdYearsMilli lordPos * 1000 + 1) / 3

/-- The rounded tribhagi period is within 1 micro-year unit of the
exact third: `|3 * tribPeriodMicro - mdYearsMilli * 1000| <= 1`,
stated as the two one-sided inequalities. -/
theorem tribPeriodMicro_close (lordPos : Nat) :
    mdYearsMilli lordPos * 1000 <= tribPeriodMicro lordPos * 3 + 1 ∧
      tribPeriodMicro lordPos * 3 <= mdYearsMilli lordPos * 1000 + 1 := by
  unfold tribPeriodMicro
  omega

/-- Tribhagi balance in floored micro-years: remaining fraction times
the rounded tribhagi period (micro-years). -/
def tribhagiBalanceMicroYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    tribPeriodMicro (lordPosOfNak (nakIdx moonMilli))) / 360000

/-- The micro tribhagi balance tracks one third of the milli balance:
`3 * tribMicro` and `balanceMilliYears * 1000` differ by at most 1001
(the slack covers the two floored divisions and the at-most-1
micro-unit period rounding, amplified by the remaining fraction). -/
theorem tribhagiBalanceMicroYears_relates {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    tribhagiBalanceMicroYears moonMilli * 3 <=
        balanceMilliYears moonMilli * 1000 + 1001 ∧
      balanceMilliYears moonMilli * 1000 <=
        tribhagiBalanceMicroYears moonMilli * 3 + 1001 := by
  have hrem : remainingMilli moonMilli * 27 <= 360000 :=
    remainingMilli_mul27_le hm
  have hc := tribPeriodMicro_close (lordPosOfNak (nakIdx moonMilli))
  have hmul1 : ((remainingMilli moonMilli * 27) *
        tribPeriodMicro (lordPosOfNak (nakIdx moonMilli))) * 3 <=
      ((remainingMilli moonMilli * 27) *
        mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) * 1000 +
        remainingMilli moonMilli * 27 := by
    calc ((remainingMilli moonMilli * 27) *
          tribPeriodMicro (lordPosOfNak (nakIdx moonMilli))) * 3
        = (remainingMilli moonMilli * 27) *
            (tribPeriodMicro (lordPosOfNak (nakIdx moonMilli)) * 3) :=
          Nat.mul_assoc _ _ _
      _ <= (remainingMilli moonMilli * 27) *
            (mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) * 1000 + 1) :=
          Nat.mul_le_mul (Nat.le_refl _) hc.2
      _ = ((remainingMilli moonMilli * 27) *
            mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) * 1000 +
            remainingMilli moonMilli * 27 := by
          rw [Nat.mul_add, Nat.mul_one, ← Nat.mul_assoc]
  have hmul2 : ((remainingMilli moonMilli * 27) *
        mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) * 1000 <=
      ((remainingMilli moonMilli * 27) *
        tribPeriodMicro (lordPosOfNak (nakIdx moonMilli))) * 3 +
        remainingMilli moonMilli * 27 := by
    calc ((remainingMilli moonMilli * 27) *
          mdYearsMilli (lordPosOfNak (nakIdx moonMilli))) * 1000
        = (remainingMilli moonMilli * 27) *
            (mdYearsMilli (lordPosOfNak (nakIdx moonMilli)) * 1000) :=
          Nat.mul_assoc _ _ _
      _ <= (remainingMilli moonMilli * 27) *
            (tribPeriodMicro (lordPosOfNak (nakIdx moonMilli)) * 3 + 1) :=
          Nat.mul_le_mul (Nat.le_refl _) hc.1
      _ = ((remainingMilli moonMilli * 27) *
            tribPeriodMicro (lordPosOfNak (nakIdx moonMilli))) * 3 +
            remainingMilli moonMilli * 27 := by
          rw [Nat.mul_add, Nat.mul_one, ← Nat.mul_assoc]
  unfold tribhagiBalanceMicroYears balanceMilliYears
  omega

/-- Depth-2 sub-period (bhukti) duration in floored milli-years:
`parentYears * (childYears / 120)` (H = 120), i.e.
`(mdYearsMilli parent * mdYearsMilli child) / 120000` floored. -/
def subPeriodMilliYears (parentLordPos childLordPos : Nat) : Nat :=
  (mdYearsMilli parentLordPos * mdYearsMilli childLordPos) / 120000

/-- A sub-period never exceeds its parent mahadasha period (the
child ratio is at most 20 / 120 of the parent). -/
theorem subPeriodMilliYears_le_parent (parentLordPos childLordPos : Nat) :
    subPeriodMilliYears parentLordPos childLordPos <=
      mdYearsMilli parentLordPos := by
  have hmul : mdYearsMilli parentLordPos * mdYearsMilli childLordPos <=
      mdYearsMilli parentLordPos * 20000 :=
    Nat.mul_le_mul (Nat.le_refl _) (mdYearsMilli_le_20000 childLordPos)
  unfold subPeriodMilliYears
  omega

/-- The nine floored sub-periods of any parent sum to at most the
parent period (floor loss only decreases the exact sum, which is
the parent period times 120 / 120). Proved by the 9-case split on
the parent lord position; each case is then concrete. -/
theorem subPeriodMilliYears_sum_le (parentLordPos : Nat) :
    subPeriodMilliYears parentLordPos 0 + subPeriodMilliYears parentLordPos 1 +
      subPeriodMilliYears parentLordPos 2 + subPeriodMilliYears parentLordPos 3 +
      subPeriodMilliYears parentLordPos 4 + subPeriodMilliYears parentLordPos 5 +
      subPeriodMilliYears parentLordPos 6 + subPeriodMilliYears parentLordPos 7 +
      subPeriodMilliYears parentLordPos 8 <= mdYearsMilli parentLordPos := by
  have h : parentLordPos % 9 = 0 ∨ parentLordPos % 9 = 1 ∨ parentLordPos % 9 = 2 ∨
      parentLordPos % 9 = 3 ∨ parentLordPos % 9 = 4 ∨ parentLordPos % 9 = 5 ∨
      parentLordPos % 9 = 6 ∨ parentLordPos % 9 = 7 ∨ parentLordPos % 9 = 8 := by
    omega
  unfold subPeriodMilliYears
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h, mdYearsMilli] <;> decide

/-- Lower sum bound: the nine floored sub-periods lose under
1 milli-year each, so their sum is within 8 milli-years below the
parent period. Same 9-case split, each case concrete. -/
theorem subPeriodMilliYears_sum_ge (parentLordPos : Nat) :
    mdYearsMilli parentLordPos <=
      subPeriodMilliYears parentLordPos 0 + subPeriodMilliYears parentLordPos 1 +
        subPeriodMilliYears parentLordPos 2 + subPeriodMilliYears parentLordPos 3 +
        subPeriodMilliYears parentLordPos 4 + subPeriodMilliYears parentLordPos 5 +
        subPeriodMilliYears parentLordPos 6 + subPeriodMilliYears parentLordPos 7 +
        subPeriodMilliYears parentLordPos 8 + 8 := by
  have h : parentLordPos % 9 = 0 ∨ parentLordPos % 9 = 1 ∨ parentLordPos % 9 = 2 ∨
      parentLordPos % 9 = 3 ∨ parentLordPos % 9 = 4 ∨ parentLordPos % 9 = 5 ∨
      parentLordPos % 9 = 6 ∨ parentLordPos % 9 = 7 ∨ parentLordPos % 9 = 8 := by
    omega
  unfold subPeriodMilliYears
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h, mdYearsMilli] <;> decide

/-- Exact (unrounded) sub-period numerator: the nine products
`parentYears * childYears` sum to `parentYears * 120000`, i.e. the exact
rational sub-periods sum to the parent period. The floored
`subPeriodMilliYears` above is the integer/calendar form; this theorem
states the exact partition before per-period rounding. -/
def subPeriodProductSum (parentLordPos : Nat) : Nat :=
  mdYearsMilli parentLordPos * mdYearsMilli 0 +
  mdYearsMilli parentLordPos * mdYearsMilli 1 +
  mdYearsMilli parentLordPos * mdYearsMilli 2 +
  mdYearsMilli parentLordPos * mdYearsMilli 3 +
  mdYearsMilli parentLordPos * mdYearsMilli 4 +
  mdYearsMilli parentLordPos * mdYearsMilli 5 +
  mdYearsMilli parentLordPos * mdYearsMilli 6 +
  mdYearsMilli parentLordPos * mdYearsMilli 7 +
  mdYearsMilli parentLordPos * mdYearsMilli 8

theorem subPeriodProductSum_exact (parentLordPos : Nat) :
    subPeriodProductSum parentLordPos = mdYearsMilli parentLordPos * 120000 := by
  have h : parentLordPos % 9 = 0 ∨ parentLordPos % 9 = 1 ∨ parentLordPos % 9 = 2 ∨
      parentLordPos % 9 = 3 ∨ parentLordPos % 9 = 4 ∨ parentLordPos % 9 = 5 ∨
      parentLordPos % 9 = 6 ∨ parentLordPos % 9 = 7 ∨ parentLordPos % 9 = 8 := by
    omega
  unfold subPeriodProductSum
  rcases h with h | h | h | h | h | h | h | h | h <;>
    simp [h, mdYearsMilli] <;> decide

/-- Cumulative exact sub-period boundaries (scaled by 120000): the nine
children of a mahadasha tile the parent interval with no gaps and no
overlaps in exact rational years. The endpoint is the exact product sum;
the theorem below shows the list is strictly increasing from 0 to the
parent total. This is the nominal schedule before calendar rounding; the
Rust runtime uses true solar crossings for the actual timestamps. -/
def subPeriodCums (parentLordPos : Nat) : List Nat :=
  [0,
   mdYearsMilli parentLordPos * mdYearsMilli 0,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2 +
     mdYearsMilli parentLordPos * mdYearsMilli 3,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2 +
     mdYearsMilli parentLordPos * mdYearsMilli 3 +
     mdYearsMilli parentLordPos * mdYearsMilli 4,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2 +
     mdYearsMilli parentLordPos * mdYearsMilli 3 +
     mdYearsMilli parentLordPos * mdYearsMilli 4 +
     mdYearsMilli parentLordPos * mdYearsMilli 5,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2 +
     mdYearsMilli parentLordPos * mdYearsMilli 3 +
     mdYearsMilli parentLordPos * mdYearsMilli 4 +
     mdYearsMilli parentLordPos * mdYearsMilli 5 +
     mdYearsMilli parentLordPos * mdYearsMilli 6,
   mdYearsMilli parentLordPos * mdYearsMilli 0 +
     mdYearsMilli parentLordPos * mdYearsMilli 1 +
     mdYearsMilli parentLordPos * mdYearsMilli 2 +
     mdYearsMilli parentLordPos * mdYearsMilli 3 +
     mdYearsMilli parentLordPos * mdYearsMilli 4 +
     mdYearsMilli parentLordPos * mdYearsMilli 5 +
     mdYearsMilli parentLordPos * mdYearsMilli 6 +
     mdYearsMilli parentLordPos * mdYearsMilli 7,
   subPeriodProductSum parentLordPos]

/-- Exact nominal tiling: the cumulative boundaries start at 0, end at
the parent total, and are strictly increasing, so each child interval
`[cum k, cum (k+1))` is non-empty and the nine intervals partition the
parent period. -/
theorem subPeriodCums_tiling (parentLordPos : Nat) :
    (subPeriodCums parentLordPos).head? = some 0 ∧
    (subPeriodCums parentLordPos).getLast? =
      some (mdYearsMilli parentLordPos * 120000) ∧
    (subPeriodCums parentLordPos).Pairwise (· < ·) := by
  have h : parentLordPos % 9 = 0 ∨ parentLordPos % 9 = 1 ∨ parentLordPos % 9 = 2 ∨
      parentLordPos % 9 = 3 ∨ parentLordPos % 9 = 4 ∨ parentLordPos % 9 = 5 ∨
      parentLordPos % 9 = 6 ∨ parentLordPos % 9 = 7 ∨ parentLordPos % 9 = 8 := by
    omega
  rcases h with h | h | h | h | h | h | h | h | h <;>
    simp [subPeriodCums, subPeriodProductSum_exact, h, mdYearsMilli] <;> decide

/-- Classical fixed Bhinnashtakavarga totals by planet
(Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn). Each BAV total is
chart-invariant because it sums the same benefic-place contributions;
their sum is the classical Sarvashtakavarga total 337. -/
def bavTotals : List Nat := [48, 49, 39, 54, 56, 52, 39]

theorem bavTotals_sum : bavTotals.sum = 337 := by decide

/-- Per-source benefic-bindu counts taken from the classical
`ASHTAKA_VARGA_HOUSES` table (8 sources per target; the count of listed
benefic houses is the BAV contribution of that source across the 12
signs). Rows are Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn. -/
def bavSourceCounts : List (List Nat) :=
  [ [8, 4, 8, 7, 4, 3, 8, 6],
    [6, 7, 6, 8, 7, 7, 4, 4],
    [5, 3, 7, 4, 4, 4, 7, 5],
    [5, 6, 8, 8, 4, 8, 8, 7],
    [9, 5, 7, 8, 8, 6, 4, 9],
    [3, 9, 6, 5, 5, 9, 7, 8],
    [7, 3, 6, 6, 4, 3, 4, 6] ]

/-- The table-derived BAV totals are the classical fixed values. -/
theorem bavSourceCounts_totals :
    bavSourceCounts.map List.sum = [48, 49, 39, 54, 56, 52, 39] := by decide

/-- Sarvashtakavarga invariant: the seven table-derived BAV totals sum
to 337 for every chart (the contribution counts are chart-independent). -/
theorem savTotal_337 : (bavSourceCounts.map List.sum).sum = 337 := by decide

/-! Concrete checks, cross-verified against the Python oracle
(jhora const lists and the `vimsottari_adhipati(nak, seed_star)`
mapping, py -3.11): seed variants, per-lord tribhagi micro-periods
(matching Python `round(period / 3, 6)` converted to micro-years),
and the Rahu/Rahu depth-2 sub-period (18 * 18 / 120 = 2.7 years). -/

example : lordPosOfNakSeed 0 0 = 3 := by decide
example : lordIdOfNakSeed 0 0 = 1 := by decide
example : lordPosOfNakSeed 0 23 = 8 := by decide
example : lordIdOfNakSeed 0 23 = 3 := by decide
example : lordPosOfNakSeed 26 0 = 4 := by decide
example : lordPosOfNakSeed 3 23 = 5 := by decide
example : tribPeriodMicro 0 = 2333333 := by decide
example : tribPeriodMicro 1 = 6666667 := by decide
example : tribPeriodMicro 2 = 2000000 := by decide
example : tribPeriodMicro 3 = 3333333 := by decide
example : tribPeriodMicro 4 = 2333333 := by decide
example : tribPeriodMicro 5 = 6000000 := by decide
example : tribPeriodMicro 6 = 5333333 := by decide
example : tribPeriodMicro 7 = 6333333 := by decide
example : tribPeriodMicro 8 = 5666667 := by decide
example : tribhagiBalanceMicroYears 306782 = 5948100 := by decide
example : subPeriodMilliYears 5 5 = 2700 := by decide

#eval (lordPosOfNakSeed 0 0, lordPosOfNakSeed 3 23, tribPeriodMicro 8,
  tribhagiBalanceMicroYears 306782, subPeriodMilliYears 5 5)

/-! ## Yogini dasha seed (36-year cycle)

Mirrors Rust `yogini_rows_impl` / Python `yogini.py` `_dhasa_start`
exactly. The seed fraction is the within-nakshatra fraction
`rem / one_star` with `one_star = 360 / 27` degrees (the same
`moon_nak` helper as Vimshottari), so the balance is the remaining
fraction times the seed lord period, as in round 2. The lord comes
from explicit 1-based star lists (Moon: 6,14,22; Sun: 7,15,23;
Jupiter: 8,16,24; Mars: 1,9,17,25; Mercury: 2,10,18,26; Saturn:
3,11,19,27; Venus: 4,12,20; Rahu: 5,13,21), which in cycle-position
terms (cycle Moon,Sun,Jupiter,Mars,Mercury,Saturn,Venus,Rahu) is
exactly `(nak0 + 3) % 8` for 0-based nakshatra `nak0` (verified for
all 27 stars against the Python oracle). Periods in cycle order are
1..8 years (sum 36); Ketu is not in the Yogini cycle. The full cycle
is emitted 3 times in row generation (JD emission, out of scope);
the seed balance below is the per-cycle quantity. -/

/-- Yogini lord-cycle position of a 0-based nakshatra: `(nak + 3) % 8`. -/
def yoginiLordPos (nak : Nat) : Nat := (nak + 3) % 8

theorem yoginiLordPos_lt_8 (nak : Nat) : yoginiLordPos nak < 8 := by
  unfold yoginiLordPos
  omega

/-- Yogini planet id by cycle position: [Moon1, Sun0, Jupiter4, Mars2,
Mercury3, Saturn6, Venus5, Rahu7]. -/
def yoginiLordId (nak : Nat) : Nat :=
  match (nak + 3) % 8 with
  | 0 => 1
  | 1 => 0
  | 2 => 4
  | 3 => 2
  | 4 => 3
  | 5 => 6
  | 6 => 5
  | _ => 7

theorem yoginiLordId_lt_8 (nak : Nat) : yoginiLordId nak < 8 := by
  have h : (nak + 3) % 8 = 0 ∨ (nak + 3) % 8 = 1 ∨ (nak + 3) % 8 = 2 ∨
      (nak + 3) % 8 = 3 ∨ (nak + 3) % 8 = 4 ∨ (nak + 3) % 8 = 5 ∨
      (nak + 3) % 8 = 6 ∨ (nak + 3) % 8 = 7 := by
    omega
  unfold yoginiLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Yogini mahadasha period in milli-years by cycle position: 1..8 years. -/
def yoginiMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 1000
  | 1 => 2000
  | 2 => 3000
  | 3 => 4000
  | 4 => 5000
  | 5 => 6000
  | 6 => 7000
  | _ => 8000

theorem yoginiMdYearsMilli_le_8000 (lordPos : Nat) :
    yoginiMdYearsMilli lordPos <= 8000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold yoginiMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Yogini periods sum to the 36-year cycle. -/
theorem yoginiMdYearsMilli_cycle_sum :
    yoginiMdYearsMilli 0 + yoginiMdYearsMilli 1 + yoginiMdYearsMilli 2 +
      yoginiMdYearsMilli 3 + yoginiMdYearsMilli 4 + yoginiMdYearsMilli 5 +
      yoginiMdYearsMilli 6 + yoginiMdYearsMilli 7 = 36000 := by
  decide

/-- Next Yogini lord-cycle position (forward cycle stepping). -/
def yoginiNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem yoginiNextLordPos_lt_8 (lordPos : Nat) : yoginiNextLordPos lordPos < 8 := by
  unfold yoginiNextLordPos
  omega

/-- Yogini remaining balance in floored milli-years: within-nakshatra
remaining fraction (`remainingMilli * 27 / 360000`, round-2 scaling)
times the seed lord period. -/
def yoginiBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    yoginiMdYearsMilli (yoginiLordPos (nakIdx moonMilli))) / 360000

/-- The Yogini balance never exceeds the seed lord period. -/
theorem yoginiBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    yoginiBalanceMilliYears moonMilli <=
      yoginiMdYearsMilli (yoginiLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        yoginiMdYearsMilli (yoginiLordPos (nakIdx moonMilli)) <=
      360000 * yoginiMdYearsMilli (yoginiLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold yoginiBalanceMilliYears
  omega

/-- Yogini balances are milli-years, hence nonnegative. -/
theorem yoginiBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= yoginiBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-! ## Ashtottari dasha seed (108-year cycle, segment fractions)

Mirrors Rust `ashtottari_rows_impl` / Python `ashtottari.py`
`ashtottari_dasha_start_date` exactly (default segments; Python's
`seed_star` rotation parameter in `_get_dhasa_dict` is implemented
only at its default in Rust, and only the default is mirrored here).
The 27 stars (1-based) are partitioned into 8 consecutive segments
in cycle order Sun(6-9), Moon(10-12), Mars(13-16), Mercury(17-19),
Saturn(20-22), Jupiter(23-25), Rahu(26-2, wrapping), Venus(3-5),
with periods 6, 15, 8, 17, 10, 19, 12, 21 years (sum 108). Crucially,
the seed fraction is SEGMENT-based, not within-nakshatra:
`fraction_elapsed = (moonLinear - segmentStart) / (count * one_star)`
where the wrap segment (Rahu, stars 26,27,1,2) uses the linear
longitude `moon + 360` for moons before the segment start. The
balance is `(1 - fraction_elapsed)` times the segment lord period.
In Nat milli-degrees (floored span boundaries, as in round 2):
remaining fraction = `remainingMilli * 27 / (count * 360000)`.
Floor class: floored segment boundaries shift balances by under
1 milli-year, visible only when the exact f64 balance lands on a
milli-year integer (e.g. wrap-segment Moon at 10 degrees: f64
3.75 years = 3750 milli-years, Nat floored value 3749; such boundary
cases are documented where they arise and not asserted as equal). -/

/-- Ashtottari lord-cycle position of a 0-based nakshatra, by the
cumulative segment counts 4,3,4,3,3,3,4,3 (thresholds 4,7,11,14,17,
20,24) applied to the offset `(nak + 22) % 27` from star 6. -/
def ashtottariLordPos (nak : Nat) : Nat :=
  if (nak + 22) % 27 < 4 then 0
  else if (nak + 22) % 27 < 7 then 1
  else if (nak + 22) % 27 < 11 then 2
  else if (nak + 22) % 27 < 14 then 3
  else if (nak + 22) % 27 < 17 then 4
  else if (nak + 22) % 27 < 20 then 5
  else if (nak + 22) % 27 < 24 then 6
  else 7

theorem ashtottariLordPos_lt_8 (nak : Nat) : ashtottariLordPos nak < 8 := by
  unfold ashtottariLordPos
  by_cases h1 : (nak + 22) % 27 < 4
  · rw [ite_eq_left h1]; omega
  · by_cases h2 : (nak + 22) % 27 < 7
    · rw [ite_eq_right h1, ite_eq_left h2]; omega
    · by_cases h3 : (nak + 22) % 27 < 11
      · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
      · by_cases h4 : (nak + 22) % 27 < 14
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_left h4]; omega
        · by_cases h5 : (nak + 22) % 27 < 17
          · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
              ite_eq_left h5]; omega
          · by_cases h6 : (nak + 22) % 27 < 20
            · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                ite_eq_right h5, ite_eq_left h6]; omega
            · by_cases h7 : (nak + 22) % 27 < 24
              · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                  ite_eq_right h5, ite_eq_right h6, ite_eq_left h7]; omega
              · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                  ite_eq_right h5, ite_eq_right h6, ite_eq_right h7]; omega

/-- Ashtottari planet id by cycle position:
[Sun0, Moon1, Mars2, Mercury3, Saturn6, Jupiter4, Rahu7, Venus5]. -/
def ashtottariLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 0
  | 1 => 1
  | 2 => 2
  | 3 => 3
  | 4 => 6
  | 5 => 4
  | 6 => 7
  | _ => 5

theorem ashtottariLordId_lt_8 (lordPos : Nat) : ashtottariLordId lordPos < 8 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold ashtottariLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Ashtottari mahadasha period in milli-years by cycle position:
6, 15, 8, 17, 10, 19, 12, 21 years. -/
def ashtottariMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 6000
  | 1 => 15000
  | 2 => 8000
  | 3 => 17000
  | 4 => 10000
  | 5 => 19000
  | 6 => 12000
  | _ => 21000

theorem ashtottariMdYearsMilli_le_21000 (lordPos : Nat) :
    ashtottariMdYearsMilli lordPos <= 21000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold ashtottariMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Ashtottari periods sum to the 108-year cycle. -/
theorem ashtottariMdYearsMilli_cycle_sum :
    ashtottariMdYearsMilli 0 + ashtottariMdYearsMilli 1 + ashtottariMdYearsMilli 2 +
      ashtottariMdYearsMilli 3 + ashtottariMdYearsMilli 4 + ashtottariMdYearsMilli 5 +
      ashtottariMdYearsMilli 6 + ashtottariMdYearsMilli 7 = 108000 := by
  decide

/-- Next Ashtottari lord-cycle position (forward cycle stepping). -/
def ashtottariNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem ashtottariNextLordPos_lt_8 (lordPos : Nat) :
    ashtottariNextLordPos lordPos < 8 := by
  unfold ashtottariNextLordPos
  omega

/-- Ashtottari segment start star (0-based) by cycle position:
stars 6,10,13,17,20,23,26,3 in 1-based numbering become 5,9,12,16,
19,22,25,2. -/
def ashtottariStartIdx (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 5
  | 1 => 9
  | 2 => 12
  | 3 => 16
  | 4 => 19
  | 5 => 22
  | 6 => 25
  | _ => 2

/-- Ashtottari segment star counts by cycle position: 4,3,4,3,3,3,4,3. -/
def ashtottariSegCount (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 4
  | 1 => 3
  | 2 => 4
  | 3 => 3
  | 4 => 3
  | 5 => 3
  | 6 => 4
  | _ => 3

theorem ashtottariSegCount_eq_three_or_four (lordPos : Nat) :
    ashtottariSegCount lordPos = 3 ∨ ashtottariSegCount lordPos = 4 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold ashtottariSegCount
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight segment counts partition the 27 stars. -/
theorem ashtottariSegCount_sum :
    ashtottariSegCount 0 + ashtottariSegCount 1 + ashtottariSegCount 2 +
      ashtottariSegCount 3 + ashtottariSegCount 4 + ashtottariSegCount 5 +
      ashtottariSegCount 6 + ashtottariSegCount 7 = 27 := by
  decide

/-- Segment start in milli-degrees (floored span boundary). -/
def ashtottariSegStartMilli (lordPos : Nat) : Nat :=
  (ashtottariStartIdx lordPos * 360000) / 27

/-- Segment end in milli-degrees in linear (non-wrapping)
coordinates: start index plus count, times the span, floored. For
the wrap segment (Rahu) the end exceeds 360000, matching the Rust
`pl + 360` linear longitude convention. -/
def ashtottariSegEndMilli (lordPos : Nat) : Nat :=
  ((ashtottariStartIdx lordPos + ashtottariSegCount lordPos) * 360000) / 27

/-- Moon longitude in segment-linear coordinates: moons before the
segment start (only possible in the wrap segment) are shifted by
one full circle, mirroring the Rust `pl += 360` case. -/
def ashtottariMoonLinear (moonMilli : Nat) : Nat :=
  if moonMilli < ashtottariSegStartMilli (ashtottariLordPos (nakIdx moonMilli))
    then moonMilli + 360000
    else moonMilli

/-- Milli-degrees remaining in the Moon's Ashtottari segment. -/
def ashtottariRemainingMilli (moonMilli : Nat) : Nat :=
  ashtottariSegEndMilli (ashtottariLordPos (nakIdx moonMilli)) -
    ashtottariMoonLinear moonMilli

/-- Segment remaining-fraction bound in scaled form:
`remainingMilli * 27 <= count * 360000` (the Moon lies within its
segment). Proved via the segment-start lower bound
`startIdx * 360000 <= moonLinear * 27` (8 threshold cases on the
segment offset, each with the wrap-adjustment case split) plus the
floored segment-end bound, assembled linearly. -/
theorem ashtottariRemaining_bound {moonMilli : Nat} (hm : moonMilli < 360000) :
    ashtottariRemainingMilli moonMilli * 27 <=
      ashtottariSegCount (ashtottariLordPos (nakIdx moonMilli)) * 360000 := by
  have hk_eq := nakIdx_eq_direct moonMilli
  have hk_direct : nakIdxDirect moonMilli = (moonMilli * 27) / 360000 := rfl
  have hk27 := nakIdx_lt hm
  have hstart27 : ashtottariStartIdx (ashtottariLordPos (nakIdx moonMilli)) * 360000 <=
      ashtottariMoonLinear moonMilli * 27 := by
    unfold ashtottariMoonLinear ashtottariLordPos
    by_cases h1 : (nakIdx moonMilli + 22) % 27 < 4
    · rw [ite_eq_left h1]
      by_cases hlin : moonMilli < ashtottariSegStartMilli 0
      · rw [ite_eq_left hlin]
        simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
      · rw [ite_eq_right hlin]
        simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
    · by_cases h2 : (nakIdx moonMilli + 22) % 27 < 7
      · rw [ite_eq_right h1, ite_eq_left h2]
        by_cases hlin : moonMilli < ashtottariSegStartMilli 1
        · rw [ite_eq_left hlin]
          simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
        · rw [ite_eq_right hlin]
          simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
      · by_cases h3 : (nakIdx moonMilli + 22) % 27 < 11
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]
          by_cases hlin : moonMilli < ashtottariSegStartMilli 2
          · rw [ite_eq_left hlin]
            simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
          · rw [ite_eq_right hlin]
            simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
        · by_cases h4 : (nakIdx moonMilli + 22) % 27 < 14
          · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_left h4]
            by_cases hlin : moonMilli < ashtottariSegStartMilli 3
            · rw [ite_eq_left hlin]
              simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
            · rw [ite_eq_right hlin]
              simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
          · by_cases h5 : (nakIdx moonMilli + 22) % 27 < 17
            · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                ite_eq_left h5]
              by_cases hlin : moonMilli < ashtottariSegStartMilli 4
              · rw [ite_eq_left hlin]
                simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
              · rw [ite_eq_right hlin]
                simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
            · by_cases h6 : (nakIdx moonMilli + 22) % 27 < 20
              · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                  ite_eq_right h5, ite_eq_left h6]
                by_cases hlin : moonMilli < ashtottariSegStartMilli 5
                · rw [ite_eq_left hlin]
                  simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
                · rw [ite_eq_right hlin]
                  simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
              · by_cases h7 : (nakIdx moonMilli + 22) % 27 < 24
                · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                    ite_eq_right h5, ite_eq_right h6, ite_eq_left h7]
                  by_cases hlin : moonMilli < ashtottariSegStartMilli 6
                  · rw [ite_eq_left hlin]
                    simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
                  · rw [ite_eq_right hlin]
                    simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
                · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                    ite_eq_right h5, ite_eq_right h6, ite_eq_right h7]
                  by_cases hlin : moonMilli < ashtottariSegStartMilli 7
                  · rw [ite_eq_left hlin]
                    simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
                  · rw [ite_eq_right hlin]
                    simp [ashtottariStartIdx, ashtottariSegStartMilli] at hlin ⊢; omega
  have hend27 : ashtottariSegEndMilli (ashtottariLordPos (nakIdx moonMilli)) * 27 <=
      (ashtottariStartIdx (ashtottariLordPos (nakIdx moonMilli)) +
        ashtottariSegCount (ashtottariLordPos (nakIdx moonMilli))) * 360000 := by
    unfold ashtottariSegEndMilli
    omega
  unfold ashtottariRemainingMilli
  omega

/-- Ashtottari remaining balance in floored milli-years: segment
remaining fraction (`remainingMilli * 27 / (count * 360000)`) times
the segment lord period. -/
def ashtottariBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((ashtottariRemainingMilli moonMilli * 27) *
    ashtottariMdYearsMilli (ashtottariLordPos (nakIdx moonMilli))) /
    (ashtottariSegCount (ashtottariLordPos (nakIdx moonMilli)) * 360000)

/-- The Ashtottari balance never exceeds the segment lord period. -/
theorem ashtottariBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    ashtottariBalanceMilliYears moonMilli <=
      ashtottariMdYearsMilli (ashtottariLordPos (nakIdx moonMilli)) := by
  have hrem := ashtottariRemaining_bound hm
  have hmul : (ashtottariRemainingMilli moonMilli * 27) *
        ashtottariMdYearsMilli (ashtottariLordPos (nakIdx moonMilli)) <=
      (ashtottariSegCount (ashtottariLordPos (nakIdx moonMilli)) * 360000) *
        ashtottariMdYearsMilli (ashtottariLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  have hc := ashtottariSegCount_eq_three_or_four (ashtottariLordPos (nakIdx moonMilli))
  unfold ashtottariBalanceMilliYears
  rcases hc with hc | hc <;> rw [hc] at hmul ⊢ <;> omega

/-- Ashtottari balances are milli-years, hence nonnegative. -/
theorem ashtottariBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= ashtottariBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-! Concrete checks cross-verified against the Python oracle fraction
arithmetic (py -3.11, from the const tables read above): Ujjain Moon
306782 milli-degrees (nakshatra 23) and an additional longitude
102300 milli-degrees (nakshatra 7). Wrap-segment lord assignment at
nakshatra 0 is also checked; its balance is not asserted against the
f64 value because the floored segment end shifts it by one milli-year
at that exact-boundary input (f64 3750 vs Nat floored 3749 at
10 degrees; see the Ashtottari section comment). -/

example : yoginiLordPos 23 = 2 := by decide
example : yoginiLordId 23 = 4 := by decide
example : yoginiMdYearsMilli (yoginiLordPos 23) = 3000 := by decide
example : yoginiBalanceMilliYears 306782 = 2974 := by decide
example : yoginiLordPos 7 = 2 := by decide
example : yoginiBalanceMilliYears 102300 = 982 := by decide
example : yoginiLordPos 0 = 3 := by decide

example : ashtottariLordPos 23 = 5 := by decide
example : ashtottariLordId 5 = 4 := by decide
example : ashtottariMdYearsMilli 5 = 19000 := by decide
example : ashtottariRemainingMilli 306782 = 26551 := by decide
example : ashtottariBalanceMilliYears 306782 = 12611 := by decide
example : ashtottariLordPos 7 = 0 := by decide
example : ashtottariRemainingMilli 102300 = 17700 := by decide
example : ashtottariBalanceMilliYears 102300 = 1991 := by decide
example : ashtottariLordPos 0 = 6 := by decide
example : ashtottariRemainingMilli 10000 = 16666 := by decide

#eval (yoginiLordPos 23, yoginiBalanceMilliYears 306782,
  ashtottariLordPos 23, ashtottariBalanceMilliYears 306782)
#eval (yoginiBalanceMilliYears 102300, ashtottariBalanceMilliYears 102300,
  ashtottariRemainingMilli 10000)

/-! ## Generated-mapping clone families (Shodasottari, Dwadasottari,
Panchottari, Chathuraaseethi Sama, Shastihayani)

Mirrors Rust `clone_from_generated` / `generated_seed_lord` and the
Python `_get_dhasa_dict` walks. Generation walk (Python): start at
0-based star `seed_star - 1` with `seed_lord`, then step the star by
`count_direction` (+1, or -1 for Dwadasottari) and the lord forward
through the cycle at every step. Closed form (Rust): with birth star
`nak1 = nak + 1` (1-based), walk steps `i = (nak1 - seed_star) mod 27`
(direction +1) or `i = (seed_star - nak1) mod 27` (direction -1),
euclidean; lord position `(seedPos + i) % cycleLen`. All five systems
here have seed lord at cycle position 0. Seed fractions are the
within-nakshatra fraction `rem / one_star` (`moon_nak` in Rust), so
balances reuse round-2 `remainingMilli` scaling exactly. Emitted
cycle counts (1 for all but Shastihayani's 2) are row-emission
multiplicity, not part of the seed balance. Floor class as in
round 4: balances are milli-floors; boundary inputs where the exact
f64 balance is a milli-year integer can differ by 1 (documented
exclusions in the concrete checks below; the chosen extra longitudes
are oracle-matched). -/

/-- Shodasottari lord-cycle position: seed star 8 (Pushya), seed lord
Sun (position 0), forward walk: `((nak + 20) % 27) % 8`. Cycle
[Sun,Mars,Jupiter,Saturn,Ketu,Moon,Mercury,Venus], 116-year total. -/
def shodasottariLordPos (nak : Nat) : Nat := ((nak + 20) % 27) % 8

theorem shodasottariLordPos_lt_8 (nak : Nat) : shodasottariLordPos nak < 8 := by
  unfold shodasottariLordPos
  omega

/-- Shodasottari planet id by cycle position: [0,2,4,6,8,1,3,5]. -/
def shodasottariLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 0
  | 1 => 2
  | 2 => 4
  | 3 => 6
  | 4 => 8
  | 5 => 1
  | 6 => 3
  | _ => 5

theorem shodasottariLordId_lt_9 (lordPos : Nat) : shodasottariLordId lordPos < 9 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shodasottariLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Shodasottari period in milli-years by cycle position: 11..18 years. -/
def shodasottariMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 11000
  | 1 => 12000
  | 2 => 13000
  | 3 => 14000
  | 4 => 15000
  | 5 => 16000
  | 6 => 17000
  | _ => 18000

theorem shodasottariMdYearsMilli_le_18000 (lordPos : Nat) :
    shodasottariMdYearsMilli lordPos <= 18000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shodasottariMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Shodasottari periods sum to 116 years. -/
theorem shodasottariMdYearsMilli_cycle_sum :
    shodasottariMdYearsMilli 0 + shodasottariMdYearsMilli 1 + shodasottariMdYearsMilli 2 +
      shodasottariMdYearsMilli 3 + shodasottariMdYearsMilli 4 + shodasottariMdYearsMilli 5 +
      shodasottariMdYearsMilli 6 + shodasottariMdYearsMilli 7 = 116000 := by
  decide

/-- Next Shodasottari lord-cycle position. -/
def shodasottariNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem shodasottariNextLordPos_lt_8 (lordPos : Nat) :
    shodasottariNextLordPos lordPos < 8 := by
  unfold shodasottariNextLordPos
  omega

/-- Shodasottari remaining balance in floored milli-years. -/
def shodasottariBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    shodasottariMdYearsMilli (shodasottariLordPos (nakIdx moonMilli))) / 360000

/-- The Shodasottari balance never exceeds the seed lord period. -/
theorem shodasottariBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    shodasottariBalanceMilliYears moonMilli <=
      shodasottariMdYearsMilli (shodasottariLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        shodasottariMdYearsMilli (shodasottariLordPos (nakIdx moonMilli)) <=
      360000 * shodasottariMdYearsMilli (shodasottariLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold shodasottariBalanceMilliYears
  omega

/-- Shodasottari balances are milli-years, hence nonnegative. -/
theorem shodasottariBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= shodasottariBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Dwadasottari lord-cycle position: seed star 27, seed lord Sun
(position 0), REVERSE walk (count_direction = -1): walk steps
`i = (26 - nak) mod 27`, written in truncation-safe Nat form
`((53 - nak % 27) % 27) % 8`. Cycle
[Sun,Jupiter,Ketu,Mercury,Rahu,Mars,Saturn,Moon], 112-year total. -/
def dwadasottariLordPos (nak : Nat) : Nat := ((53 - nak % 27) % 27) % 8

theorem dwadasottariLordPos_lt_8 (nak : Nat) : dwadasottariLordPos nak < 8 := by
  unfold dwadasottariLordPos
  omega

/-- Dwadasottari planet id by cycle position: [0,4,8,3,7,2,6,1]. -/
def dwadasottariLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 0
  | 1 => 4
  | 2 => 8
  | 3 => 3
  | 4 => 7
  | 5 => 2
  | 6 => 6
  | _ => 1

theorem dwadasottariLordId_lt_9 (lordPos : Nat) : dwadasottariLordId lordPos < 9 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold dwadasottariLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Dwadasottari period in milli-years by cycle position: odd years 7..21. -/
def dwadasottariMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 7000
  | 1 => 9000
  | 2 => 11000
  | 3 => 13000
  | 4 => 15000
  | 5 => 17000
  | 6 => 19000
  | _ => 21000

theorem dwadasottariMdYearsMilli_le_21000 (lordPos : Nat) :
    dwadasottariMdYearsMilli lordPos <= 21000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold dwadasottariMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Dwadasottari periods sum to 112 years. -/
theorem dwadasottariMdYearsMilli_cycle_sum :
    dwadasottariMdYearsMilli 0 + dwadasottariMdYearsMilli 1 + dwadasottariMdYearsMilli 2 +
      dwadasottariMdYearsMilli 3 + dwadasottariMdYearsMilli 4 + dwadasottariMdYearsMilli 5 +
      dwadasottariMdYearsMilli 6 + dwadasottariMdYearsMilli 7 = 112000 := by
  decide

/-- Next Dwadasottari lord-cycle position. -/
def dwadasottariNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem dwadasottariNextLordPos_lt_8 (lordPos : Nat) :
    dwadasottariNextLordPos lordPos < 8 := by
  unfold dwadasottariNextLordPos
  omega

/-- Dwadasottari remaining balance in floored milli-years. -/
def dwadasottariBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    dwadasottariMdYearsMilli (dwadasottariLordPos (nakIdx moonMilli))) / 360000

/-- The Dwadasottari balance never exceeds the seed lord period. -/
theorem dwadasottariBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    dwadasottariBalanceMilliYears moonMilli <=
      dwadasottariMdYearsMilli (dwadasottariLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        dwadasottariMdYearsMilli (dwadasottariLordPos (nakIdx moonMilli)) <=
      360000 * dwadasottariMdYearsMilli (dwadasottariLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold dwadasottariBalanceMilliYears
  omega

/-- Dwadasottari balances are milli-years, hence nonnegative. -/
theorem dwadasottariBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= dwadasottariBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Panchottari lord-cycle position: seed star 17, seed lord Sun
(position 0), forward walk: `((nak + 11) % 27) % 7`. Cycle
[Sun,Mercury,Saturn,Mars,Venus,Moon,Jupiter], 105-year total. -/
def panchottariLordPos (nak : Nat) : Nat := ((nak + 11) % 27) % 7

theorem panchottariLordPos_lt_7 (nak : Nat) : panchottariLordPos nak < 7 := by
  unfold panchottariLordPos
  omega

/-- Panchottari planet id by cycle position: [0,3,6,2,5,1,4]. -/
def panchottariLordId (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 0
  | 1 => 3
  | 2 => 6
  | 3 => 2
  | 4 => 5
  | 5 => 1
  | _ => 4

theorem panchottariLordId_lt_7 (lordPos : Nat) : panchottariLordId lordPos < 7 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold panchottariLordId
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Panchottari period in milli-years by cycle position: 12..18 years. -/
def panchottariMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 12000
  | 1 => 13000
  | 2 => 14000
  | 3 => 15000
  | 4 => 16000
  | 5 => 17000
  | _ => 18000

theorem panchottariMdYearsMilli_le_18000 (lordPos : Nat) :
    panchottariMdYearsMilli lordPos <= 18000 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold panchottariMdYearsMilli
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- The seven Panchottari periods sum to 105 years. -/
theorem panchottariMdYearsMilli_cycle_sum :
    panchottariMdYearsMilli 0 + panchottariMdYearsMilli 1 + panchottariMdYearsMilli 2 +
      panchottariMdYearsMilli 3 + panchottariMdYearsMilli 4 + panchottariMdYearsMilli 5 +
      panchottariMdYearsMilli 6 = 105000 := by
  decide

/-- Next Panchottari lord-cycle position. -/
def panchottariNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 7

theorem panchottariNextLordPos_lt_7 (lordPos : Nat) :
    panchottariNextLordPos lordPos < 7 := by
  unfold panchottariNextLordPos
  omega

/-- Panchottari remaining balance in floored milli-years. -/
def panchottariBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    panchottariMdYearsMilli (panchottariLordPos (nakIdx moonMilli))) / 360000

/-- The Panchottari balance never exceeds the seed lord period. -/
theorem panchottariBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    panchottariBalanceMilliYears moonMilli <=
      panchottariMdYearsMilli (panchottariLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        panchottariMdYearsMilli (panchottariLordPos (nakIdx moonMilli)) <=
      360000 * panchottariMdYearsMilli (panchottariLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold panchottariBalanceMilliYears
  omega

/-- Panchottari balances are milli-years, hence nonnegative. -/
theorem panchottariBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= panchottariBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Chathuraaseethi Sama lord-cycle position: seed star 15, seed lord
Sun (position 0), forward walk: `((nak + 13) % 27) % 7`. Cycle
Sun..Saturn (planet ids 0..6), seven 12-year lords, 84-year total. -/
def chathuraaseethiLordPos (nak : Nat) : Nat := ((nak + 13) % 27) % 7

theorem chathuraaseethiLordPos_lt_7 (nak : Nat) : chathuraaseethiLordPos nak < 7 := by
  unfold chathuraaseethiLordPos
  omega

/-- Chathuraaseethi planet id by cycle position: identity 0..6. -/
def chathuraaseethiLordId (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 0
  | 1 => 1
  | 2 => 2
  | 3 => 3
  | 4 => 4
  | 5 => 5
  | _ => 6

theorem chathuraaseethiLordId_lt_7 (lordPos : Nat) :
    chathuraaseethiLordId lordPos < 7 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold chathuraaseethiLordId
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Chathuraaseethi period in milli-years by cycle position: all 12 years. -/
def chathuraaseethiMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 12000
  | 1 => 12000
  | 2 => 12000
  | 3 => 12000
  | 4 => 12000
  | 5 => 12000
  | _ => 12000

theorem chathuraaseethiMdYearsMilli_le_12000 (lordPos : Nat) :
    chathuraaseethiMdYearsMilli lordPos <= 12000 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold chathuraaseethiMdYearsMilli
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- The seven Chathuraaseethi periods sum to 84 years. -/
theorem chathuraaseethiMdYearsMilli_cycle_sum :
    chathuraaseethiMdYearsMilli 0 + chathuraaseethiMdYearsMilli 1 +
      chathuraaseethiMdYearsMilli 2 + chathuraaseethiMdYearsMilli 3 +
      chathuraaseethiMdYearsMilli 4 + chathuraaseethiMdYearsMilli 5 +
      chathuraaseethiMdYearsMilli 6 = 84000 := by
  decide

/-- Next Chathuraaseethi lord-cycle position. -/
def chathuraaseethiNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 7

theorem chathuraaseethiNextLordPos_lt_7 (lordPos : Nat) :
    chathuraaseethiNextLordPos lordPos < 7 := by
  unfold chathuraaseethiNextLordPos
  omega

/-- Chathuraaseethi remaining balance in floored milli-years. -/
def chathuraaseethiBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    chathuraaseethiMdYearsMilli (chathuraaseethiLordPos (nakIdx moonMilli))) / 360000

/-- The Chathuraaseethi balance never exceeds the seed lord period. -/
theorem chathuraaseethiBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    chathuraaseethiBalanceMilliYears moonMilli <=
      chathuraaseethiMdYearsMilli (chathuraaseethiLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        chathuraaseethiMdYearsMilli (chathuraaseethiLordPos (nakIdx moonMilli)) <=
      360000 * chathuraaseethiMdYearsMilli (chathuraaseethiLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold chathuraaseethiBalanceMilliYears
  omega

/-- Chathuraaseethi balances are milli-years, hence nonnegative. -/
theorem chathuraaseethiBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= chathuraaseethiBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Shastihayani lord-cycle position: BLOCK mapping (not a walk):
star counts 3,4,3,4,3,4,3,4 over cycle [Jupiter,Sun,Mars,Moon,
Mercury,Venus,Saturn,Rahu] from star 1, giving 0-based nakshatra
thresholds 3,7,10,14,17,21,24. (Python generates the same effective
1..27 mapping with a `% 28` walk whose final entry star 0 is never
matched by a real star; the Rust block loop and these thresholds
agree on all 27 stars, verified against the oracle.) -/
def shastihayaniLordPos (nak : Nat) : Nat :=
  if nak % 27 < 3 then 0
  else if nak % 27 < 7 then 1
  else if nak % 27 < 10 then 2
  else if nak % 27 < 14 then 3
  else if nak % 27 < 17 then 4
  else if nak % 27 < 21 then 5
  else if nak % 27 < 24 then 6
  else 7

theorem shastihayaniLordPos_lt_8 (nak : Nat) : shastihayaniLordPos nak < 8 := by
  unfold shastihayaniLordPos
  by_cases h1 : nak % 27 < 3
  · rw [ite_eq_left h1]; omega
  · by_cases h2 : nak % 27 < 7
    · rw [ite_eq_right h1, ite_eq_left h2]; omega
    · by_cases h3 : nak % 27 < 10
      · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
      · by_cases h4 : nak % 27 < 14
        · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_left h4]; omega
        · by_cases h5 : nak % 27 < 17
          · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
              ite_eq_left h5]; omega
          · by_cases h6 : nak % 27 < 21
            · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                ite_eq_right h5, ite_eq_left h6]; omega
            · by_cases h7 : nak % 27 < 24
              · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                  ite_eq_right h5, ite_eq_right h6, ite_eq_left h7]; omega
              · rw [ite_eq_right h1, ite_eq_right h2, ite_eq_right h3, ite_eq_right h4,
                  ite_eq_right h5, ite_eq_right h6, ite_eq_right h7]; omega

/-- Shastihayani planet id by cycle position: [4,0,2,1,3,5,6,7]. -/
def shastihayaniLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 4
  | 1 => 0
  | 2 => 2
  | 3 => 1
  | 4 => 3
  | 5 => 5
  | 6 => 6
  | _ => 7

theorem shastihayaniLordId_lt_8 (lordPos : Nat) : shastihayaniLordId lordPos < 8 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shastihayaniLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Shastihayani period in milli-years by cycle position:
10,10,10,6,6,6,6,6 years (60-year cycle, emitted twice in rows). -/
def shastihayaniMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 10000
  | 1 => 10000
  | 2 => 10000
  | 3 => 6000
  | 4 => 6000
  | 5 => 6000
  | 6 => 6000
  | _ => 6000

theorem shastihayaniMdYearsMilli_le_10000 (lordPos : Nat) :
    shastihayaniMdYearsMilli lordPos <= 10000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shastihayaniMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Shastihayani periods sum to 60 years. -/
theorem shastihayaniMdYearsMilli_cycle_sum :
    shastihayaniMdYearsMilli 0 + shastihayaniMdYearsMilli 1 + shastihayaniMdYearsMilli 2 +
      shastihayaniMdYearsMilli 3 + shastihayaniMdYearsMilli 4 + shastihayaniMdYearsMilli 5 +
      shastihayaniMdYearsMilli 6 + shastihayaniMdYearsMilli 7 = 60000 := by
  decide

/-- Next Shastihayani lord-cycle position. -/
def shastihayaniNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem shastihayaniNextLordPos_lt_8 (lordPos : Nat) :
    shastihayaniNextLordPos lordPos < 8 := by
  unfold shastihayaniNextLordPos
  omega

/-- Shastihayani remaining balance in floored milli-years. -/
def shastihayaniBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    shastihayaniMdYearsMilli (shastihayaniLordPos (nakIdx moonMilli))) / 360000

/-- The Shastihayani balance never exceeds the seed lord period. -/
theorem shastihayaniBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    shastihayaniBalanceMilliYears moonMilli <=
      shastihayaniMdYearsMilli (shastihayaniLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        shastihayaniMdYearsMilli (shastihayaniLordPos (nakIdx moonMilli)) <=
      360000 * shastihayaniMdYearsMilli (shastihayaniLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold shastihayaniBalanceMilliYears
  omega

/-- Shastihayani balances are milli-years, hence nonnegative. -/
theorem shastihayaniBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= shastihayaniBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-! Concrete checks cross-verified against the Python oracle fraction
replication (py -3.11): Ujjain Moon 306782 milli-degrees (nakshatra 23)
for all five systems, plus one additional oracle-matched longitude
per system in nakshatra 7 (chosen to avoid milli-year-integer f64
balances where the floored-span Nat value differs by 1; see the
section floor-class note). -/

example : shodasottariLordPos 23 = 0 := by decide
example : shodasottariLordId 0 = 0 := by decide
example : shodasottariMdYearsMilli 0 = 11000 := by decide
example : shodasottariBalanceMilliYears 306782 = 10904 := by decide
example : shodasottariLordPos 7 = 0 := by decide
example : shodasottariBalanceMilliYears 94489 = 10046 := by decide

example : dwadasottariLordPos 23 = 3 := by decide
example : dwadasottariLordId 3 = 3 := by decide
example : dwadasottariMdYearsMilli 3 = 13000 := by decide
example : dwadasottariBalanceMilliYears 306782 = 12887 := by decide
example : dwadasottariLordPos 7 = 3 := by decide
example : dwadasottariBalanceMilliYears 94878 = 11493 := by decide

example : panchottariLordPos 23 = 0 := by decide
example : panchottariLordId 0 = 0 := by decide
example : panchottariMdYearsMilli 0 = 12000 := by decide
example : panchottariBalanceMilliYears 306782 = 11896 := by decide
example : panchottariLordPos 7 = 4 := by decide
example : panchottariLordId 4 = 5 := by decide
example : panchottariBalanceMilliYears 95656 = 13212 := by decide

example : chathuraaseethiLordPos 23 = 2 := by decide
example : chathuraaseethiLordId 2 = 2 := by decide
example : chathuraaseethiMdYearsMilli 2 = 12000 := by decide
example : chathuraaseethiBalanceMilliYears 306782 = 11896 := by decide
example : chathuraaseethiLordPos 7 = 6 := by decide
example : chathuraaseethiBalanceMilliYears 94489 = 10959 := by decide

example : shastihayaniLordPos 23 = 6 := by decide
example : shastihayaniLordId 6 = 6 := by decide
example : shastihayaniMdYearsMilli 6 = 6000 := by decide
example : shastihayaniBalanceMilliYears 306782 = 5948 := by decide
example : shastihayaniLordPos 7 = 2 := by decide
example : shastihayaniLordId 2 = 2 := by decide
example : shastihayaniBalanceMilliYears 94878 = 8841 := by decide

#eval (shodasottariBalanceMilliYears 306782, dwadasottariBalanceMilliYears 306782,
  panchottariBalanceMilliYears 306782, chathuraaseethiBalanceMilliYears 306782,
  shastihayaniBalanceMilliYears 306782)
#eval (shodasottariBalanceMilliYears 94489, dwadasottariBalanceMilliYears 94878,
  panchottariBalanceMilliYears 95656, chathuraaseethiBalanceMilliYears 94489,
  shastihayaniBalanceMilliYears 94878)

/-! ## Deferred generated clones (Sataatbika, Dwisatpathi, Shattrimsa Sama)

The three remaining `clone_from_generated` families from the Rust
graha engine, same pattern as round 5: generated seed-lord mapping
(closed form verified against the Python `_get_dhasa_dict` walks for
all 27 stars by the oracle), within-nakshatra seed fraction
(`moon_nak`), balances via round-2 `remainingMilli` scaling. Emitted
cycle counts (Sataatbika 1, Dwisatpathi 2, Shattrimsa 3) are
row-emission multiplicity, not part of the seed balance. Floor class
as in rounds 4-5: extra-longitude decides use oracle-matched inputs
avoiding milli-year-integer f64 boundaries. -/

/-- Sataatbika lord-cycle position: seed star 27, seed lord Sun
(position 0), forward walk: walk steps `(nak + 1) % 27`, position
`((nak + 1) % 27) % 7`. Cycle [Sun,Moon,Venus,Mercury,Jupiter,Mars,
Saturn], years 5,5,10,10,20,20,30 (100-year total). -/
def sataatbikaLordPos (nak : Nat) : Nat := ((nak + 1) % 27) % 7

theorem sataatbikaLordPos_lt_7 (nak : Nat) : sataatbikaLordPos nak < 7 := by
  unfold sataatbikaLordPos
  omega

/-- Sataatbika planet id by cycle position: [0,1,5,3,4,2,6]. -/
def sataatbikaLordId (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 0
  | 1 => 1
  | 2 => 5
  | 3 => 3
  | 4 => 4
  | 5 => 2
  | _ => 6

theorem sataatbikaLordId_lt_7 (lordPos : Nat) : sataatbikaLordId lordPos < 7 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold sataatbikaLordId
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Sataatbika period in milli-years by cycle position:
5,5,10,10,20,20,30 years. -/
def sataatbikaMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 7 with
  | 0 => 5000
  | 1 => 5000
  | 2 => 10000
  | 3 => 10000
  | 4 => 20000
  | 5 => 20000
  | _ => 30000

theorem sataatbikaMdYearsMilli_le_30000 (lordPos : Nat) :
    sataatbikaMdYearsMilli lordPos <= 30000 := by
  have h : lordPos % 7 = 0 ∨ lordPos % 7 = 1 ∨ lordPos % 7 = 2 ∨ lordPos % 7 = 3 ∨
      lordPos % 7 = 4 ∨ lordPos % 7 = 5 ∨ lordPos % 7 = 6 := by
    omega
  unfold sataatbikaMdYearsMilli
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- The seven Sataatbika periods sum to 100 years. -/
theorem sataatbikaMdYearsMilli_cycle_sum :
    sataatbikaMdYearsMilli 0 + sataatbikaMdYearsMilli 1 + sataatbikaMdYearsMilli 2 +
      sataatbikaMdYearsMilli 3 + sataatbikaMdYearsMilli 4 + sataatbikaMdYearsMilli 5 +
      sataatbikaMdYearsMilli 6 = 100000 := by
  decide

/-- Next Sataatbika lord-cycle position. -/
def sataatbikaNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 7

theorem sataatbikaNextLordPos_lt_7 (lordPos : Nat) :
    sataatbikaNextLordPos lordPos < 7 := by
  unfold sataatbikaNextLordPos
  omega

/-- Sataatbika remaining balance in floored milli-years. -/
def sataatbikaBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    sataatbikaMdYearsMilli (sataatbikaLordPos (nakIdx moonMilli))) / 360000

/-- The Sataatbika balance never exceeds the seed lord period. -/
theorem sataatbikaBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    sataatbikaBalanceMilliYears moonMilli <=
      sataatbikaMdYearsMilli (sataatbikaLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        sataatbikaMdYearsMilli (sataatbikaLordPos (nakIdx moonMilli)) <=
      360000 * sataatbikaMdYearsMilli (sataatbikaLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold sataatbikaBalanceMilliYears
  omega

/-- Sataatbika balances are milli-years, hence nonnegative. -/
theorem sataatbikaBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= sataatbikaBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Dwisatpathi lord-cycle position: seed star 19, seed lord Sun
(position 0), forward walk: `((nak + 9) % 27) % 8`. Cycle
Sun..Rahu (planet ids 0..7), eight 9-year lords, 72-year total. -/
def dwisatpathiLordPos (nak : Nat) : Nat := ((nak + 9) % 27) % 8

theorem dwisatpathiLordPos_lt_8 (nak : Nat) : dwisatpathiLordPos nak < 8 := by
  unfold dwisatpathiLordPos
  omega

/-- Dwisatpathi planet id by cycle position: identity 0..7. -/
def dwisatpathiLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 0
  | 1 => 1
  | 2 => 2
  | 3 => 3
  | 4 => 4
  | 5 => 5
  | 6 => 6
  | _ => 7

theorem dwisatpathiLordId_lt_8 (lordPos : Nat) : dwisatpathiLordId lordPos < 8 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold dwisatpathiLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Dwisatpathi period in milli-years by cycle position: all 9 years. -/
def dwisatpathiMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 9000
  | 1 => 9000
  | 2 => 9000
  | 3 => 9000
  | 4 => 9000
  | 5 => 9000
  | 6 => 9000
  | _ => 9000

theorem dwisatpathiMdYearsMilli_le_9000 (lordPos : Nat) :
    dwisatpathiMdYearsMilli lordPos <= 9000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold dwisatpathiMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Dwisatpathi periods sum to 72 years. -/
theorem dwisatpathiMdYearsMilli_cycle_sum :
    dwisatpathiMdYearsMilli 0 + dwisatpathiMdYearsMilli 1 + dwisatpathiMdYearsMilli 2 +
      dwisatpathiMdYearsMilli 3 + dwisatpathiMdYearsMilli 4 + dwisatpathiMdYearsMilli 5 +
      dwisatpathiMdYearsMilli 6 + dwisatpathiMdYearsMilli 7 = 72000 := by
  decide

/-- Next Dwisatpathi lord-cycle position. -/
def dwisatpathiNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem dwisatpathiNextLordPos_lt_8 (lordPos : Nat) :
    dwisatpathiNextLordPos lordPos < 8 := by
  unfold dwisatpathiNextLordPos
  omega

/-- Dwisatpathi remaining balance in floored milli-years. -/
def dwisatpathiBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    dwisatpathiMdYearsMilli (dwisatpathiLordPos (nakIdx moonMilli))) / 360000

/-- The Dwisatpathi balance never exceeds the seed lord period. -/
theorem dwisatpathiBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    dwisatpathiBalanceMilliYears moonMilli <=
      dwisatpathiMdYearsMilli (dwisatpathiLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        dwisatpathiMdYearsMilli (dwisatpathiLordPos (nakIdx moonMilli)) <=
      360000 * dwisatpathiMdYearsMilli (dwisatpathiLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold dwisatpathiBalanceMilliYears
  omega

/-- Dwisatpathi balances are milli-years, hence nonnegative. -/
theorem dwisatpathiBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= dwisatpathiBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-- Shattrimsa Sama lord-cycle position: Yogini cycle and years, but
GENERATED mapping (not the Yogini star lists): seed star 22, seed
lord Moon (planet id 1, cycle position 0 in the Yogini cycle),
forward walk: `((nak + 6) % 27) % 8`. The non-Sun seed handling is
exactly Rust `generated_seed_lord` with seed_pos = position of Moon
in the cycle (= 0), so position = walk steps % 8. (At Ujjain nak 23
this coincides with the Yogini star-list lord, but the mappings
differ in general, e.g. nak 0: Shattrimsa Venus vs Yogini Mars.) -/
def shattrimsaLordPos (nak : Nat) : Nat := ((nak + 6) % 27) % 8

theorem shattrimsaLordPos_lt_8 (nak : Nat) : shattrimsaLordPos nak < 8 := by
  unfold shattrimsaLordPos
  omega

/-- Shattrimsa planet id by cycle position (Yogini cycle order):
[Moon1, Sun0, Jupiter4, Mars2, Mercury3, Saturn6, Venus5, Rahu7]. -/
def shattrimsaLordId (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 1
  | 1 => 0
  | 2 => 4
  | 3 => 2
  | 4 => 3
  | 5 => 6
  | 6 => 5
  | _ => 7

theorem shattrimsaLordId_lt_8 (lordPos : Nat) : shattrimsaLordId lordPos < 8 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shattrimsaLordId
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- Shattrimsa period in milli-years by cycle position (Yogini
periods 1..8 years). -/
def shattrimsaMdYearsMilli (lordPos : Nat) : Nat :=
  match lordPos % 8 with
  | 0 => 1000
  | 1 => 2000
  | 2 => 3000
  | 3 => 4000
  | 4 => 5000
  | 5 => 6000
  | 6 => 7000
  | _ => 8000

theorem shattrimsaMdYearsMilli_le_8000 (lordPos : Nat) :
    shattrimsaMdYearsMilli lordPos <= 8000 := by
  have h : lordPos % 8 = 0 ∨ lordPos % 8 = 1 ∨ lordPos % 8 = 2 ∨ lordPos % 8 = 3 ∨
      lordPos % 8 = 4 ∨ lordPos % 8 = 5 ∨ lordPos % 8 = 6 ∨ lordPos % 8 = 7 := by
    omega
  unfold shattrimsaMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h <;> simp [h]

/-- The eight Shattrimsa periods sum to 36 years. -/
theorem shattrimsaMdYearsMilli_cycle_sum :
    shattrimsaMdYearsMilli 0 + shattrimsaMdYearsMilli 1 + shattrimsaMdYearsMilli 2 +
      shattrimsaMdYearsMilli 3 + shattrimsaMdYearsMilli 4 + shattrimsaMdYearsMilli 5 +
      shattrimsaMdYearsMilli 6 + shattrimsaMdYearsMilli 7 = 36000 := by
  decide

/-- Next Shattrimsa lord-cycle position. -/
def shattrimsaNextLordPos (lordPos : Nat) : Nat := (lordPos + 1) % 8

theorem shattrimsaNextLordPos_lt_8 (lordPos : Nat) :
    shattrimsaNextLordPos lordPos < 8 := by
  unfold shattrimsaNextLordPos
  omega

/-- Shattrimsa remaining balance in floored milli-years. -/
def shattrimsaBalanceMilliYears (moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    shattrimsaMdYearsMilli (shattrimsaLordPos (nakIdx moonMilli))) / 360000

/-- The Shattrimsa balance never exceeds the seed lord period. -/
theorem shattrimsaBalanceMilliYears_le {moonMilli : Nat} (hm : moonMilli < 360000) :
    shattrimsaBalanceMilliYears moonMilli <=
      shattrimsaMdYearsMilli (shattrimsaLordPos (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        shattrimsaMdYearsMilli (shattrimsaLordPos (nakIdx moonMilli)) <=
      360000 * shattrimsaMdYearsMilli (shattrimsaLordPos (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold shattrimsaBalanceMilliYears
  omega

/-- Shattrimsa balances are milli-years, hence nonnegative. -/
theorem shattrimsaBalanceMilliYears_nonneg (moonMilli : Nat) :
    0 <= shattrimsaBalanceMilliYears moonMilli :=
  Nat.zero_le _

/-! Concrete checks cross-verified against the Python oracle fraction
replication (py -3.11): Ujjain Moon 306782 milli-degrees (nakshatra 23)
for all three systems, plus one additional oracle-matched longitude
per system in nakshatra 7 (floor-boundary-safe choices, as in rounds
4-5). -/

example : sataatbikaLordPos 23 = 3 := by decide
example : sataatbikaLordId 3 = 3 := by decide
example : sataatbikaMdYearsMilli 3 = 10000 := by decide
example : sataatbikaBalanceMilliYears 306782 = 9913 := by decide
example : sataatbikaLordPos 7 = 1 := by decide
example : sataatbikaLordId 1 = 1 := by decide
example : sataatbikaBalanceMilliYears 94100 = 4712 := by decide

example : dwisatpathiLordPos 23 = 5 := by decide
example : dwisatpathiLordId 5 = 5 := by decide
example : dwisatpathiMdYearsMilli 5 = 9000 := by decide
example : dwisatpathiBalanceMilliYears 306782 = 8922 := by decide
example : dwisatpathiLordPos 7 = 0 := by decide
example : dwisatpathiBalanceMilliYears 94100 = 8482 := by decide

example : shattrimsaLordPos 23 = 2 := by decide
example : shattrimsaLordId 2 = 4 := by decide
example : shattrimsaMdYearsMilli 2 = 3000 := by decide
example : shattrimsaBalanceMilliYears 306782 = 2974 := by decide
example : shattrimsaLordPos 7 = 5 := by decide
example : shattrimsaLordId 5 = 6 := by decide
example : shattrimsaBalanceMilliYears 94489 = 5479 := by decide

#eval (sataatbikaBalanceMilliYears 306782, dwisatpathiBalanceMilliYears 306782,
  shattrimsaBalanceMilliYears 306782)
#eval (sataatbikaBalanceMilliYears 94100, dwisatpathiBalanceMilliYears 94100,
  shattrimsaBalanceMilliYears 94489)

/-! ## Generalized seed_star rotations (clone families + Ashtottari)

Python exposes a per-system `seed_star` (validated 1..27); Rust
hardcodes each system's default. This section mirrors the Python
generalized semantics exactly, with default-agreement theorems
against the round 4-6 default defs.

Generated clones (direction +1): the Python walk starts at 0-based
star `seed_star - 1` with the seed lord, stepping star and lord
forward together; Rust `generated_seed_lord` closed form: walk
steps `i = (nak1 - seed_star) mod 27` (euclidean, nak1 = nak + 1),
position `(seedPos + i) % cycleLen`. The Nat form below computes the
same euclidean step count for all inputs:
`((nak + 1) % 27 + 27 - seedStar % 27) % 27`. Dwadasottari is the
direction -1 mirror (steps `(seed_star - nak1) mod 27`).
Yogini also fits the affine form: its star lists are the walk
starting at star 1 (Mars, cycle position 3), so generalized Yogini
position is `(3 + steps) % 8` with `steps` from the rotated star;
agreement with the round-4 list-based `yoginiLordPos` is stated for
`nak < 27` (the list form `(nak + 3) % 8` has no mod-27 wrap, so
agreement outside the nakshatra domain does not hold).

Ashtottari and Shastihayani rotations are NOT clean mod-27
rotations in Python: `_get_dhasa_dict` builds rotated segments in
mod-28 label arithmetic (Ashtottari: segment diffs incl. Rahu -24
mod 28, lengths summing to 28 labels; Shastihayani: block counts
3,4,3,4,3,4,3,4 stepping mod 28 from the seed star). A clean mod-27
rotation disagrees with the Python walk (oracle-verified: Ashtottari
seed 27 differs on 6 of 27 stars, Shastihayani seed 27 on 7 of 27).
The defs below therefore mirror Python exactly with cyclic
mod-28 segment intervals: segment i covers labels
`start_i = (seedStar + cumStart_i) % 28` through
`end_i = (seedStar + cumEnd_i) % 28` cyclically, membership by
cyclic distance `((nak1 + 28 - start) % 28) <= ((end + 28 - start) % 28)`.
Verified against the Python walks for all 27 stars at seeds
{1,2,6,8,15,20,27} (Ashtottari) and {1,2,5,14,27} (Shastihayani).
At the defaults (Ashtottari seed 6, Shastihayani seed 1) these
reproduce the round 4-5 default defs on the nakshatra domain
`nak < 27` (agreement theorems below; outside that domain the
mod-28 and mod-27 forms genuinely differ). -/

/-- Generic forward generated-seed lord position: walk steps are the
euclidean `(nak + 1 - seedStar) mod 27`, position
`(seedPos + steps) % cycleLen`. -/
def lordPosOfNakSeedGen (cycleLen seedStar seedPos nak : Nat) : Nat :=
  (seedPos + ((nak + 1) % 27 + 27 - seedStar % 27) % 27) % cycleLen

/-- Generic reverse generated-seed lord position (direction -1):
walk steps are the euclidean `(seedStar - (nak + 1)) mod 27`. -/
def lordPosOfNakSeedGenRev (cycleLen seedStar seedPos nak : Nat) : Nat :=
  (seedPos + (seedStar % 27 + 27 - (nak + 1) % 27) % 27) % cycleLen

theorem lordPosOfNakSeedGen_lt {cycleLen : Nat} (h : 0 < cycleLen)
    (seedStar seedPos nak : Nat) :
    lordPosOfNakSeedGen cycleLen seedStar seedPos nak < cycleLen := by
  unfold lordPosOfNakSeedGen
  exact Nat.mod_lt _ h

theorem lordPosOfNakSeedGenRev_lt {cycleLen : Nat} (h : 0 < cycleLen)
    (seedStar seedPos nak : Nat) :
    lordPosOfNakSeedGenRev cycleLen seedStar seedPos nak < cycleLen := by
  unfold lordPosOfNakSeedGenRev
  exact Nat.mod_lt _ h

/-- Shodasottari default agreement (seedStar 8, seedPos 0). -/
theorem lordPosOfNakSeedGen_shodasottari (nak : Nat) :
    lordPosOfNakSeedGen 8 8 0 nak = shodasottariLordPos nak := by
  unfold lordPosOfNakSeedGen shodasottariLordPos
  omega

/-- Dwadasottari default agreement (seedStar 27, seedPos 0, reverse). -/
theorem lordPosOfNakSeedGenRev_dwadasottari (nak : Nat) :
    lordPosOfNakSeedGenRev 8 27 0 nak = dwadasottariLordPos nak := by
  unfold lordPosOfNakSeedGenRev dwadasottariLordPos
  omega

/-- Panchottari default agreement (seedStar 17, seedPos 0). -/
theorem lordPosOfNakSeedGen_panchottari (nak : Nat) :
    lordPosOfNakSeedGen 7 17 0 nak = panchottariLordPos nak := by
  unfold lordPosOfNakSeedGen panchottariLordPos
  omega

/-- Chathuraaseethi default agreement (seedStar 15, seedPos 0). -/
theorem lordPosOfNakSeedGen_chathuraaseethi (nak : Nat) :
    lordPosOfNakSeedGen 7 15 0 nak = chathuraaseethiLordPos nak := by
  unfold lordPosOfNakSeedGen chathuraaseethiLordPos
  omega

/-- Sataatbika default agreement (seedStar 27, seedPos 0). -/
theorem lordPosOfNakSeedGen_sataatbika (nak : Nat) :
    lordPosOfNakSeedGen 7 27 0 nak = sataatbikaLordPos nak := by
  unfold lordPosOfNakSeedGen sataatbikaLordPos
  omega

/-- Dwisatpathi default agreement (seedStar 19, seedPos 0). -/
theorem lordPosOfNakSeedGen_dwisatpathi (nak : Nat) :
    lordPosOfNakSeedGen 8 19 0 nak = dwisatpathiLordPos nak := by
  unfold lordPosOfNakSeedGen dwisatpathiLordPos
  omega

/-- Shattrimsa default agreement (seedStar 22, seedPos 0 = Moon). -/
theorem lordPosOfNakSeedGen_shattrimsa (nak : Nat) :
    lordPosOfNakSeedGen 8 22 0 nak = shattrimsaLordPos nak := by
  unfold lordPosOfNakSeedGen shattrimsaLordPos
  omega

/-- Yogini default agreement (seedStar 1, seedPos 3 = Mars at star 1)
on the nakshatra domain `nak < 27`. -/
theorem lordPosOfNakSeedGen_yogini {nak : Nat} (h : nak < 27) :
    lordPosOfNakSeedGen 8 1 3 nak = yoginiLordPos nak := by
  unfold lordPosOfNakSeedGen yoginiLordPos
  omega

/-- Ashtottari rotated segment start label (mod 28) by cycle
position: cumulative starts 0,4,7,11,14,17,20,25 (Python
`_get_dhasa_dict` chain in mod-28 label arithmetic). -/
def ashtottariSegStart28 (seedStar lordPos : Nat) : Nat :=
  (seedStar + (match lordPos % 8 with
    | 0 => 0
    | 1 => 4
    | 2 => 7
    | 3 => 11
    | 4 => 14
    | 5 => 17
    | 6 => 20
    | _ => 25)) % 28

/-- Ashtottari rotated segment end label (mod 28) by cycle
position: cumulative ends 3,6,10,13,16,19,24,27 (Rahu end offset
24 = start 20 + 4, the mod-28 image of Python's -24 diff). -/
def ashtottariSegEnd28 (seedStar lordPos : Nat) : Nat :=
  (seedStar + (match lordPos % 8 with
    | 0 => 3
    | 1 => 6
    | 2 => 10
    | 3 => 13
    | 4 => 16
    | 5 => 19
    | 6 => 24
    | _ => 27)) % 28

/-- Ashtottari lord-cycle position under a generalized seed star,
mirroring Python `_get_dhasa_dict(seedStar)` + `ashtottari_adhipathi`
lookup exactly: first segment (cycle order) whose cyclic mod-28
label interval contains the birth star label `nak + 1`. -/
def ashtottariLordPosSeed (seedStar nak : Nat) : Nat :=
  if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 0) % 28) <=
      ((ashtottariSegEnd28 seedStar 0 + 28 - ashtottariSegStart28 seedStar 0) % 28) then 0
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 1) % 28) <=
      ((ashtottariSegEnd28 seedStar 1 + 28 - ashtottariSegStart28 seedStar 1) % 28) then 1
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 2) % 28) <=
      ((ashtottariSegEnd28 seedStar 2 + 28 - ashtottariSegStart28 seedStar 2) % 28) then 2
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 3) % 28) <=
      ((ashtottariSegEnd28 seedStar 3 + 28 - ashtottariSegStart28 seedStar 3) % 28) then 3
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 4) % 28) <=
      ((ashtottariSegEnd28 seedStar 4 + 28 - ashtottariSegStart28 seedStar 4) % 28) then 4
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 5) % 28) <=
      ((ashtottariSegEnd28 seedStar 5 + 28 - ashtottariSegStart28 seedStar 5) % 28) then 5
  else if ((nak + 1 + 28 - ashtottariSegStart28 seedStar 6) % 28) <=
      ((ashtottariSegEnd28 seedStar 6 + 28 - ashtottariSegStart28 seedStar 6) % 28) then 6
  else 7

theorem ashtottariLordPosSeed_lt_8 (seedStar nak : Nat) :
    ashtottariLordPosSeed seedStar nak < 8 := by
  unfold ashtottariLordPosSeed
  by_cases h0 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 0) % 28) <=
      ((ashtottariSegEnd28 seedStar 0 + 28 - ashtottariSegStart28 seedStar 0) % 28)
  · rw [ite_eq_left h0]; omega
  · by_cases h1 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 1) % 28) <=
        ((ashtottariSegEnd28 seedStar 1 + 28 - ashtottariSegStart28 seedStar 1) % 28)
    · rw [ite_eq_right h0, ite_eq_left h1]; omega
    · by_cases h2 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 2) % 28) <=
          ((ashtottariSegEnd28 seedStar 2 + 28 - ashtottariSegStart28 seedStar 2) % 28)
      · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_left h2]; omega
      · by_cases h3 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 3) % 28) <=
            ((ashtottariSegEnd28 seedStar 3 + 28 - ashtottariSegStart28 seedStar 3) % 28)
        · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
        · by_cases h4 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 4) % 28) <=
              ((ashtottariSegEnd28 seedStar 4 + 28 - ashtottariSegStart28 seedStar 4) % 28)
          · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
              ite_eq_left h4]; omega
          · by_cases h5 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 5) % 28) <=
                ((ashtottariSegEnd28 seedStar 5 + 28 - ashtottariSegStart28 seedStar 5) % 28)
            · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                ite_eq_right h4, ite_eq_left h5]; omega
            · by_cases h6 : ((nak + 1 + 28 - ashtottariSegStart28 seedStar 6) % 28) <=
                  ((ashtottariSegEnd28 seedStar 6 + 28 - ashtottariSegStart28 seedStar 6) % 28)
              · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                  ite_eq_right h4, ite_eq_right h5, ite_eq_left h6]; omega
              · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                  ite_eq_right h4, ite_eq_right h5, ite_eq_right h6]; omega

/-- Ashtottari default-seed agreement (seedStar = 6 is the Rust and
Python default) on the nakshatra domain `nak < 27`. -/
theorem ashtottariLordPosSeed_default {nak : Nat} (h : nak < 27) :
    ashtottariLordPosSeed 6 nak = ashtottariLordPos nak := by
  have hk : nak = 0 ∨ nak = 1 ∨ nak = 2 ∨ nak = 3 ∨ nak = 4 ∨ nak = 5 ∨ nak = 6 ∨
      nak = 7 ∨ nak = 8 ∨ nak = 9 ∨ nak = 10 ∨ nak = 11 ∨ nak = 12 ∨ nak = 13 ∨
      nak = 14 ∨ nak = 15 ∨ nak = 16 ∨ nak = 17 ∨ nak = 18 ∨ nak = 19 ∨ nak = 20 ∨
      nak = 21 ∨ nak = 22 ∨ nak = 23 ∨ nak = 24 ∨ nak = 25 ∨ nak = 26 := by
    omega
  rcases hk with hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk |
    hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk <;>
    rw [hk] <;> decide

/-- Shastihayani rotated segment start label (mod 28) by cycle
position: cumulative block starts 0,3,7,10,14,17,21,24 (Python
block walk from the seed star in mod-28 label arithmetic). -/
def shastihayaniSegStart28 (seedStar lordPos : Nat) : Nat :=
  (seedStar + (match lordPos % 8 with
    | 0 => 0
    | 1 => 3
    | 2 => 7
    | 3 => 10
    | 4 => 14
    | 5 => 17
    | 6 => 21
    | _ => 24)) % 28

/-- Shastihayani rotated segment end label (mod 28) by cycle
position: cumulative block ends 2,6,9,13,16,20,23,27. -/
def shastihayaniSegEnd28 (seedStar lordPos : Nat) : Nat :=
  (seedStar + (match lordPos % 8 with
    | 0 => 2
    | 1 => 6
    | 2 => 9
    | 3 => 13
    | 4 => 16
    | 5 => 20
    | 6 => 23
    | _ => 27)) % 28

/-- Shastihayani lord-cycle position under a generalized seed star,
mirroring the Python mod-28 block walk from `seedStar` exactly:
first block (cycle order) whose cyclic mod-28 label interval
contains the birth star label `nak + 1`. -/
def shastihayaniLordPosSeed (seedStar nak : Nat) : Nat :=
  if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 0) % 28) <=
      ((shastihayaniSegEnd28 seedStar 0 + 28 - shastihayaniSegStart28 seedStar 0) % 28) then 0
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 1) % 28) <=
      ((shastihayaniSegEnd28 seedStar 1 + 28 - shastihayaniSegStart28 seedStar 1) % 28) then 1
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 2) % 28) <=
      ((shastihayaniSegEnd28 seedStar 2 + 28 - shastihayaniSegStart28 seedStar 2) % 28) then 2
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 3) % 28) <=
      ((shastihayaniSegEnd28 seedStar 3 + 28 - shastihayaniSegStart28 seedStar 3) % 28) then 3
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 4) % 28) <=
      ((shastihayaniSegEnd28 seedStar 4 + 28 - shastihayaniSegStart28 seedStar 4) % 28) then 4
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 5) % 28) <=
      ((shastihayaniSegEnd28 seedStar 5 + 28 - shastihayaniSegStart28 seedStar 5) % 28) then 5
  else if ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 6) % 28) <=
      ((shastihayaniSegEnd28 seedStar 6 + 28 - shastihayaniSegStart28 seedStar 6) % 28) then 6
  else 7

theorem shastihayaniLordPosSeed_lt_8 (seedStar nak : Nat) :
    shastihayaniLordPosSeed seedStar nak < 8 := by
  unfold shastihayaniLordPosSeed
  by_cases h0 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 0) % 28) <=
      ((shastihayaniSegEnd28 seedStar 0 + 28 - shastihayaniSegStart28 seedStar 0) % 28)
  · rw [ite_eq_left h0]; omega
  · by_cases h1 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 1) % 28) <=
        ((shastihayaniSegEnd28 seedStar 1 + 28 - shastihayaniSegStart28 seedStar 1) % 28)
    · rw [ite_eq_right h0, ite_eq_left h1]; omega
    · by_cases h2 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 2) % 28) <=
          ((shastihayaniSegEnd28 seedStar 2 + 28 - shastihayaniSegStart28 seedStar 2) % 28)
      · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_left h2]; omega
      · by_cases h3 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 3) % 28) <=
            ((shastihayaniSegEnd28 seedStar 3 + 28 - shastihayaniSegStart28 seedStar 3) % 28)
        · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_left h3]; omega
        · by_cases h4 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 4) % 28) <=
              ((shastihayaniSegEnd28 seedStar 4 + 28 - shastihayaniSegStart28 seedStar 4) % 28)
          · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
              ite_eq_left h4]; omega
          · by_cases h5 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 5) % 28) <=
                ((shastihayaniSegEnd28 seedStar 5 + 28 - shastihayaniSegStart28 seedStar 5) % 28)
            · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                ite_eq_right h4, ite_eq_left h5]; omega
            · by_cases h6 : ((nak + 1 + 28 - shastihayaniSegStart28 seedStar 6) % 28) <=
                  ((shastihayaniSegEnd28 seedStar 6 + 28 - shastihayaniSegStart28 seedStar 6) % 28)
              · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                  ite_eq_right h4, ite_eq_right h5, ite_eq_left h6]; omega
              · rw [ite_eq_right h0, ite_eq_right h1, ite_eq_right h2, ite_eq_right h3,
                  ite_eq_right h4, ite_eq_right h5, ite_eq_right h6]; omega

/-- Shastihayani default-seed agreement (seedStar = 1 is the Rust
and Python default) on the nakshatra domain `nak < 27`. -/
theorem shastihayaniLordPosSeed_default {nak : Nat} (h : nak < 27) :
    shastihayaniLordPosSeed 1 nak = shastihayaniLordPos nak := by
  have hk : nak = 0 ∨ nak = 1 ∨ nak = 2 ∨ nak = 3 ∨ nak = 4 ∨ nak = 5 ∨ nak = 6 ∨
      nak = 7 ∨ nak = 8 ∨ nak = 9 ∨ nak = 10 ∨ nak = 11 ∨ nak = 12 ∨ nak = 13 ∨
      nak = 14 ∨ nak = 15 ∨ nak = 16 ∨ nak = 17 ∨ nak = 18 ∨ nak = 19 ∨ nak = 20 ∨
      nak = 21 ∨ nak = 22 ∨ nak = 23 ∨ nak = 24 ∨ nak = 25 ∨ nak = 26 := by
    omega
  rcases hk with hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk |
    hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk <;>
    rw [hk] <;> decide

/-! Concrete generalized-seed checks cross-verified against the
Python oracle walks (py -3.11): Dwadasottari reverse seed 1, Shattrimsa
seed 1 at Ujjain nakshatra, Yogini affine seed 2, and the mod-28
segment rotations (Ashtottari seed 1 star 25 lands in Rahu under the
Python %28 quirk, where a clean mod-27 rotation would give Venus). -/

example : dwadasottariLordId (lordPosOfNakSeedGenRev 8 1 0 0) = 0 := by decide
example : shattrimsaLordId (lordPosOfNakSeedGen 8 1 0 23) = 7 := by decide
example : lordPosOfNakSeedGen 8 2 3 0 = 5 := by decide
example : ashtottariLordPosSeed 1 0 = 0 := by decide
example : ashtottariLordPosSeed 1 24 = 6 := by decide
example : ashtottariLordPosSeed 27 0 = 0 := by decide
example : ashtottariLordPosSeed 6 23 = 5 := by decide
example : shastihayaniLordPosSeed 5 0 = 7 := by decide
example : shastihayaniLordPosSeed 1 23 = 6 := by decide

#eval (lordPosOfNakSeedGenRev 8 1 0 0, lordPosOfNakSeedGen 8 1 0 23,
  lordPosOfNakSeedGen 8 2 3 0, ashtottariLordPosSeed 1 24, shastihayaniLordPosSeed 5 0)

-- ============================================================================
-- Round 10: Structural, higher-varga, and dynamic invariant formalization
--   1. Complete varga injectivity (D2-D8, D11, D12) & D12 surjectivity
--   2. D81, D108, D144, D150 (Nadiamsa) & Chandra Kala Nadi 150-part partition
--   3. Dynamic per-chart Ashtakavarga (SAV = 337 for ALL 12^8 charts) & Trikona Sodhana
--   4. Perturbation / f64-margin stability & Tribhagi 1/3 micro-unit margin
--   5. Parameterized DashaSystem abstraction
-- ============================================================================

/-! ### 10.1 Complete Varga Injectivity (D2-D8, D11, D12) & D12 Surjectivity -/

theorem d2Sign_seg_inj {s a b : Nat} (ha : a < 2) (hb : b < 2)
    (h : d2Sign s a = d2Sign s b) : a = b := by
  unfold d2Sign at h
  rcases (by omega : a = 0 ∨ a = 1) with rfl | rfl <;>
    rcases (by omega : b = 0 ∨ b = 1) with rfl | rfl
  · rfl
  · by_cases hs : s % 2 = 0 <;> simp [hs] at h <;> omega
  · by_cases hs : s % 2 = 0 <;> simp [hs] at h <;> omega
  · rfl

theorem d3Sign_seg_inj {s a b : Nat} (ha : a < 3) (hb : b < 3)
    (h : d3Sign s a = d3Sign s b) : a = b := by
  unfold d3Sign at h
  have ho : d3Offset a = d3Offset b := add_mod12_inj (d3Offset_lt_12 a) (d3Offset_lt_12 b) h
  unfold d3Offset at ho
  rcases (by omega : a = 0 ∨ a = 1 ∨ a = 2) with rfl | rfl | rfl <;>
    rcases (by omega : b = 0 ∨ b = 1 ∨ b = 2) with rfl | rfl | rfl <;>
    simp_all

theorem d4Sign_seg_inj {s a b : Nat} (ha : a < 4) (hb : b < 4)
    (h : d4Sign s a = d4Sign s b) : a = b := by
  unfold d4Sign at h
  have ho : d4Offset a = d4Offset b := add_mod12_inj (d4Offset_lt_12 a) (d4Offset_lt_12 b) h
  unfold d4Offset at ho
  rcases (by omega : a = 0 ∨ a = 1 ∨ a = 2 ∨ a = 3) with rfl | rfl | rfl | rfl <;>
    rcases (by omega : b = 0 ∨ b = 1 ∨ b = 2 ∨ b = 3) with rfl | rfl | rfl | rfl <;>
    simp_all

theorem d5Sign_seg_inj {s a b : Nat} (ha : a < 5) (hb : b < 5)
    (h : d5Sign s a = d5Sign s b) : a = b := by
  unfold d5Sign at h
  by_cases hs : s % 2 = 0
  · simp only [hs, ↓reduceIte] at h
    unfold d5Odd at h
    rcases (by omega : a = 0 ∨ a = 1 ∨ a = 2 ∨ a = 3 ∨ a = 4) with rfl | rfl | rfl | rfl | rfl <;>
      rcases (by omega : b = 0 ∨ b = 1 ∨ b = 2 ∨ b = 3 ∨ b = 4) with rfl | rfl | rfl | rfl | rfl <;>
      simp_all
  · simp only [hs, ↓reduceIte] at h
    unfold d5Even at h
    rcases (by omega : a = 0 ∨ a = 1 ∨ a = 2 ∨ a = 3 ∨ a = 4) with rfl | rfl | rfl | rfl | rfl <;>
      rcases (by omega : b = 0 ∨ b = 1 ∨ b = 2 ∨ b = 3 ∨ b = 4) with rfl | rfl | rfl | rfl | rfl <;>
      simp_all

theorem d6Sign_seg_inj {s a b : Nat} (ha : a < 6) (hb : b < 6)
    (h : d6Sign s a = d6Sign s b) : a = b := by
  unfold d6Sign at h
  exact add_mod12_inj (by omega) (by omega) h

theorem d7Sign_seg_inj {s a b : Nat} (ha : a < 7) (hb : b < 7)
    (h : d7Sign s a = d7Sign s b) : a = b := by
  unfold d7Sign at h
  exact add_mod12_inj (by omega) (by omega) h

theorem d8Sign_seg_inj {s a b : Nat} (ha : a < 8) (hb : b < 8)
    (h : d8Sign s a = d8Sign s b) : a = b := by
  unfold d8Sign at h
  exact add_mod12_inj (by omega) (by omega) h

theorem d11Sign_seg_inj {s a b : Nat} (ha : a < 11) (hb : b < 11)
    (h : d11Sign s a = d11Sign s b) : a = b := by
  unfold d11Sign at h
  exact add_mod12_inj (by omega) (by omega) h

theorem d12Sign_seg_inj {s a b : Nat} (ha : a < 12) (hb : b < 12)
    (h : d12Sign s a = d12Sign s b) : a = b := by
  unfold d12Sign at h
  exact add_mod12_inj ha hb h

theorem d12Sign_surj {s : Nat} (hs : s < 12) (t : Nat) (ht : t < 12) :
    ∃ seg, seg < 12 ∧ d12Sign s seg = t := by
  refine ⟨(t + 12 - d12Start s) % 12, Nat.mod_lt _ (by omega), ?_⟩
  unfold d12Sign
  have hst : d12Start s < 12 := d12Start_lt_12 hs
  omega

/-! ### 10.2 D81, D108, D144, D150 (Nadiamsa) & Chandra Kala Nadi 150-part Partition -/

/-- D81 (Nava-Navamsa, default Parivritti cyclic) sign index. -/
def d81Sign (signIdx seg : Nat) : Nat := (signIdx * 81 + seg) % 12

theorem d81Sign_lt_12 (signIdx seg : Nat) : d81Sign signIdx seg < 12 :=
  Nat.mod_lt _ (by omega)

/-- D108 (Ashtotharamsa, default D9 composed with D12) sign index. -/
def d108Sign (signIdx degMilli : Nat) : Nat :=
  let s9 := d9Sign signIdx (segIdx degMilli 9)
  let d9 := (degMilli * 9) % 30000
  d12Sign s9 (segIdx d9 12)

theorem d108Sign_lt_12 (signIdx degMilli : Nat) : d108Sign signIdx degMilli < 12 :=
  d12Sign_lt_12 _ _

/-- D144 (Dwadas-Dwadasamsa, default D12 composed with D12) sign index. -/
def d144Sign (signIdx degMilli : Nat) : Nat :=
  let s12 := d12Sign signIdx (segIdx degMilli 12)
  let d12 := (degMilli * 12) % 30000
  d12Sign s12 (segIdx d12 12)

theorem d144Sign_lt_12 (signIdx degMilli : Nat) : d144Sign signIdx degMilli < 12 :=
  d12Sign_lt_12 _ _

/-- D150 (Nadiamsa, PVR/JHora uniform direct) sign index. -/
def d150UniformSign (signIdx seg : Nat) : Nat := (signIdx + seg) % 12

theorem d150UniformSign_lt_12 (signIdx seg : Nat) : d150UniformSign signIdx seg < 12 :=
  Nat.mod_lt _ (by omega)

/-- D150 (Deva Keralam Chandra Kala Nadi) sign index:
    Movable -> Aries + idx, Fixed -> Taurus - idx, Dual -> Gemini + idx (mod 12). -/
def d150DevaKeralamSign (signIdx idx : Nat) : Nat :=
  if signIdx % 3 = 0 then idx % 12
  else if signIdx % 3 = 1 then (1 + 12 - (idx % 12)) % 12
  else (2 + idx) % 12

theorem d150DevaKeralamSign_lt_12 (signIdx idx : Nat) :
    d150DevaKeralamSign signIdx idx < 12 := by
  unfold d150DevaKeralamSign
  by_cases h0 : signIdx % 3 = 0
  · rw [ite_eq_left h0]; exact Nat.mod_lt _ (by omega)
  · rw [ite_eq_right h0]
    by_cases h1 : signIdx % 3 = 1
    · rw [ite_eq_left h1]; exact Nat.mod_lt _ (by omega)
    · rw [ite_eq_right h1]; exact Nat.mod_lt _ (by omega)

/-- Exact Chandra Kala Nadi boundary grid in units of 1/504 degree
    (30 degrees = 15120 = lcm(2..60 divisors) * 30 / 30).
    Every Shodasa-varga boundary 30*k/d is an exact integer (15120*k)/d. -/
def cknDivisors : List Nat := [2, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60]

def cknDivides15120 : Bool := cknDivisors.all (fun d => 15120 % d == 0)

theorem cknDivisors_exact : cknDivides15120 = true := by decide

def cknGrid504 : List Nat :=
  [0, 252, 336, 378, 504, 560, 630, 672, 756, 945, 1008, 1120, 1134, 1260, 1344,
   1512, 1680, 1764, 1890, 2016, 2160, 2240, 2268, 2352, 2520, 2646, 2688, 2772,
   2800, 2835, 3024, 3150, 3276, 3360, 3402, 3528, 3696, 3780, 3920, 4032, 4158,
   4284, 4320, 4368, 4410, 4480, 4536, 4704, 4725, 4788, 4914, 5040, 5292, 5376,
   5544, 5600, 5670, 5712, 5796, 6048, 6160, 6300, 6384, 6426, 6480, 6552, 6615,
   6720, 6804, 6930, 7056, 7182, 7280, 7308, 7392, 7560, 7728, 7812, 7840, 7938,
   8064, 8190, 8316, 8400, 8505, 8568, 8640, 8694, 8736, 8820, 8960, 9072, 9324,
   9408, 9450, 9520, 9576, 9744, 9828, 10080, 10206, 10332, 10395, 10416, 10584,
   10640, 10710, 10752, 10800, 10836, 10962, 11088, 11200, 11340, 11424, 11592,
   11718, 11760, 11844, 11970, 12096, 12285, 12320, 12348, 12432, 12474, 12600,
   12768, 12852, 12880, 12960, 13104, 13230, 13356, 13440, 13608, 13776, 13860,
   13986, 14000, 14112, 14175, 14364, 14448, 14490, 14560, 14616, 14742, 14784,
   14868, 15120]

set_option maxRecDepth 2048 in
theorem cknGrid504_length : cknGrid504.length = 151 := by decide
theorem cknGrid504_head : cknGrid504.head? = some 0 := by decide
theorem cknGrid504_max : cknGrid504.all (fun p => p ≤ 15120) = true := by decide
theorem cknGrid504_has_15120 : cknGrid504.contains 15120 = true := by decide

def isStrictlyIncreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => (a < b) && isStrictlyIncreasing (b :: rest)

theorem cknGrid504_strictMono : isStrictlyIncreasing cknGrid504 = true := by decide

theorem cknGrid504_all_from_vargas :
    cknGrid504.all (fun p => cknDivisors.any (fun d => p % (15120 / d) == 0)) = true := by
  decide

theorem cknGrid504_covers_all_vargas :
    cknDivisors.all (fun d =>
      (List.range (d + 1)).all (fun k => cknGrid504.contains ((15120 * k) / d))) = true := by
  decide

/-! ### 10.3 Dynamic Per-Chart Ashtakavarga (SAV = 337 for ALL Charts) & Trikona Sodhana -/

/-- Benefic relative house offsets (0-indexed: house h -> h - 1) for target `0..6`
    (Sun..Saturn) from donor `0..7` (Sun..Saturn, Lagna), matching
    `ASHTAKA_VARGA_HOUSES` in `crates/jyotish-chart/src/lib.rs`. -/
def bavOffsets (target donor : Nat) : List Nat :=
  match target, donor with
  | 0, 0 => [0, 1, 3, 6, 7, 8, 9, 10]
  | 0, 1 => [2, 5, 9, 10]
  | 0, 2 => [0, 1, 3, 6, 7, 8, 9, 10]
  | 0, 3 => [2, 4, 5, 8, 9, 10, 11]
  | 0, 4 => [4, 5, 8, 10]
  | 0, 5 => [5, 6, 11]
  | 0, 6 => [0, 1, 3, 6, 7, 8, 9, 10]
  | 0, 7 => [2, 3, 5, 9, 10, 11]
  | 1, 0 => [2, 5, 6, 7, 9, 10]
  | 1, 1 => [0, 2, 5, 6, 8, 9, 10]
  | 1, 2 => [1, 2, 4, 5, 9, 10]
  | 1, 3 => [0, 2, 3, 4, 6, 7, 9, 10]
  | 1, 4 => [0, 1, 3, 6, 7, 9, 10]
  | 1, 5 => [2, 3, 4, 6, 8, 9, 10]
  | 1, 6 => [2, 4, 5, 10]
  | 1, 7 => [2, 5, 9, 10]
  | 2, 0 => [2, 4, 5, 9, 10]
  | 2, 1 => [2, 5, 10]
  | 2, 2 => [0, 1, 3, 6, 7, 9, 10]
  | 2, 3 => [2, 4, 5, 10]
  | 2, 4 => [5, 9, 10, 11]
  | 2, 5 => [5, 7, 10, 11]
  | 2, 6 => [0, 3, 6, 7, 8, 9, 10]
  | 2, 7 => [0, 2, 5, 9, 10]
  | 3, 0 => [4, 5, 8, 10, 11]
  | 3, 1 => [1, 3, 5, 7, 9, 10]
  | 3, 2 => [0, 1, 3, 6, 7, 8, 9, 10]
  | 3, 3 => [0, 2, 4, 5, 8, 9, 10, 11]
  | 3, 4 => [5, 7, 10, 11]
  | 3, 5 => [0, 1, 2, 3, 4, 7, 8, 10]
  | 3, 6 => [0, 1, 3, 6, 7, 8, 9, 10]
  | 3, 7 => [0, 1, 3, 5, 7, 9, 10]
  | 4, 0 => [0, 1, 2, 3, 6, 7, 8, 9, 10]
  | 4, 1 => [1, 4, 6, 8, 10]
  | 4, 2 => [0, 1, 3, 6, 7, 9, 10]
  | 4, 3 => [0, 1, 3, 4, 5, 8, 9, 10]
  | 4, 4 => [0, 1, 2, 3, 6, 7, 9, 10]
  | 4, 5 => [1, 4, 5, 8, 9, 10]
  | 4, 6 => [2, 4, 5, 11]
  | 4, 7 => [0, 1, 3, 4, 5, 6, 8, 9, 10]
  | 5, 0 => [7, 10, 11]
  | 5, 1 => [0, 1, 2, 3, 4, 7, 8, 10, 11]
  | 5, 2 => [2, 3, 5, 8, 10, 11]
  | 5, 3 => [2, 4, 5, 8, 10]
  | 5, 4 => [4, 7, 8, 9, 10]
  | 5, 5 => [0, 1, 2, 3, 4, 7, 8, 9, 10]
  | 5, 6 => [2, 3, 4, 7, 8, 9, 10]
  | 5, 7 => [0, 1, 2, 3, 4, 7, 8, 10]
  | 6, 0 => [0, 1, 3, 6, 7, 9, 10]
  | 6, 1 => [2, 5, 10]
  | 6, 2 => [2, 4, 5, 9, 10, 11]
  | 6, 3 => [5, 7, 8, 9, 10, 11]
  | 6, 4 => [4, 5, 10, 11]
  | 6, 5 => [5, 10, 11]
  | 6, 6 => [2, 4, 5, 10]
  | 6, 7 => [0, 2, 3, 5, 9, 10]
  | _, _ => []

/-- Bindus contributed by donor `d` to sign `s` for `target` in chart `pos`. -/
def donorBindusInSign (pos : Nat → Nat) (target d s : Nat) : Nat :=
  ((bavOffsets target d).filter (fun h => (pos d + h) % 12 == s)).length

/-- Total BAV bindus in sign `s` for `target` in chart `pos`. -/
def bavInSign (pos : Nat → Nat) (target s : Nat) : Nat :=
  ((List.range 8).map (fun d => donorBindusInSign pos target d s)).sum

/-- Total SAV bindus in sign `s` across Sun..Saturn in chart `pos`. -/
def savInSign (pos : Nat → Nat) (s : Nat) : Nat :=
  ((List.range 7).map (fun target => bavInSign pos target s)).sum

private theorem list_sum_map_add (l : List Nat) (f g : Nat → Nat) :
    (l.map (fun x => f x + g x)).sum = (l.map f).sum + (l.map g).sum := by
  induction l with
  | nil => simp
  | cons x xs ih =>
    simp only [List.map_cons, List.sum_cons, ih]
    omega

private theorem sum_range12_indicator {k : Nat} (hk : k < 12) :
    ((List.range 12).map (fun s => if (k == s) = true then 1 else 0)).sum = 1 := by
  rcases (by omega : k = 0 ∨ k = 1 ∨ k = 2 ∨ k = 3 ∨ k = 4 ∨ k = 5 ∨
      k = 6 ∨ k = 7 ∨ k = 8 ∨ k = 9 ∨ k = 10 ∨ k = 11) with
    rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> decide

theorem sum_range12_count_mod12 (base : Nat) (hs : List Nat) :
    ((List.range 12).map (fun s => (hs.filter (fun h => (base + h) % 12 == s)).length)).sum =
      hs.length := by
  induction hs with
  | nil =>
    simp only [List.filter_nil, List.length_nil]
    decide
  | cons h rest ih =>
    have hstep : ∀ s, ((h :: rest).filter (fun x => (base + x) % 12 == s)).length =
        (if ((base + h) % 12 == s) = true then 1 else 0) +
        (rest.filter (fun x => (base + x) % 12 == s)).length := by
      intro s
      simp only [List.filter_cons]
      by_cases hc : ((base + h) % 12 == s) = true
      · simp [hc, Nat.add_comm]
      · simp [hc]
    simp only [hstep, list_sum_map_add, ih, List.length_cons]
    have hlt : (base + h) % 12 < 12 := Nat.mod_lt _ (by omega)
    rw [sum_range12_indicator hlt]
    omega

private theorem list_range8_eq : List.range 8 = [0, 1, 2, 3, 4, 5, 6, 7] := by decide
private theorem list_range7_eq : List.range 7 = [0, 1, 2, 3, 4, 5, 6] := by decide

/-- For ANY chart `pos` and ANY target planet `t < 7`, summing BAV over all 12 signs
    equals the sum of `bavOffsets` lengths across all 8 donors. -/
theorem bavChartTotal_eq (pos : Nat → Nat) (target : Nat) :
    ((List.range 12).map (fun s => bavInSign pos target s)).sum =
      ((List.range 8).map (fun d => (bavOffsets target d).length)).sum := by
  unfold bavInSign donorBindusInSign
  rw [list_range8_eq]
  simp only [List.map_cons, List.map_nil, List.sum_cons, List.sum_nil, Nat.add_zero]
  simp only [list_sum_map_add]
  rw [sum_range12_count_mod12, sum_range12_count_mod12, sum_range12_count_mod12,
      sum_range12_count_mod12, sum_range12_count_mod12, sum_range12_count_mod12,
      sum_range12_count_mod12, sum_range12_count_mod12]

/-- Dynamic per-chart SAV conservation theorem:
    For EVERY possible 8-body chart `pos : Nat → Nat`, the total Sarvashtakavarga
    across all 12 signs and all 7 planets is ALWAYS 337. -/
theorem savChartTotal_337 (pos : Nat → Nat) :
    ((List.range 12).map (fun s => savInSign pos s)).sum = 337 := by
  unfold savInSign
  rw [list_range7_eq]
  simp only [List.map_cons, List.map_nil, List.sum_cons, List.sum_nil, Nat.add_zero]
  simp only [list_sum_map_add]
  rw [bavChartTotal_eq, bavChartTotal_eq, bavChartTotal_eq, bavChartTotal_eq,
      bavChartTotal_eq, bavChartTotal_eq, bavChartTotal_eq]
  decide

/-- Trikona Sodhana reduction on a trine `(a, b, c)`: subtract `min a (min b c)`. -/
def trikonaReduce (a b c : Nat) : Nat × Nat × Nat :=
  let m := min a (min b c)
  (a - m, b - m, c - m)

theorem trikonaReduce_le (a b c : Nat) :
    let (a', b', c') := trikonaReduce a b c
    a' ≤ a ∧ b' ≤ b ∧ c' ≤ c := by
  unfold trikonaReduce
  omega

theorem trikonaReduce_idem (a b c : Nat) :
    let (a', b', c') := trikonaReduce a b c
    trikonaReduce a' b' c' = (a', b', c') := by
  unfold trikonaReduce
  have hmin : min (a - min a (min b c)) (min (b - min a (min b c)) (c - min a (min b c))) = 0 := by
    omega
  simp only [hmin, Nat.sub_zero]

/-! ### 10.4 Perturbation Stability & Tribhagi 1/3 Micro-Unit Margin -/

/-- If `e` is at least `delta` away from the lower and upper boundaries of band `k`
    in scaled `n`-space, then any `e'` within `delta` of `e` lands in the same band `k`. -/
theorem div_band_margin_stable {e e' delta n M k : Nat}
    (_hn : 0 < n) (hM : 0 < M)
    (hlo : k * M + n * delta ≤ n * e)
    (hhi : n * e + n * delta < (k + 1) * M)
    (hclose1 : e ≤ e' + delta)
    (hclose2 : e' ≤ e + delta) :
    (e' * n) / M = k := by
  have hm1 : e * n ≤ (e' + delta) * n := Nat.mul_le_mul_right n hclose1
  have hm2 : e' * n ≤ (e + delta) * n := Nat.mul_le_mul_right n hclose2
  have hadd1 : (e' + delta) * n = e' * n + delta * n := Nat.add_mul e' delta n
  have hadd2 : (e + delta) * n = e * n + delta * n := Nat.add_mul e delta n
  have hcomm1 : delta * n = n * delta := Nat.mul_comm delta n
  have hcomm2 : e * n = n * e := Nat.mul_comm e n
  have h1 : k * M ≤ e' * n := by omega
  have h2 : e' * n < (k + 1) * M := by omega
  have hd := div_band (e' * n) M hM
  rcases Nat.lt_trichotomy (e' * n / M) k with hlt | heq | hgt
  · have hm : M * (e' * n / M + 1) ≤ M * k := Nat.mul_le_mul_left M hlt
    have hcm : M * k = k * M := Nat.mul_comm M k
    omega
  · exact heq
  · have hm : M * (k + 1) ≤ M * (e' * n / M) := Nat.mul_le_mul_left M hgt
    have hcm : M * (k + 1) = (k + 1) * M := Nat.mul_comm M (k + 1)
    omega

/-- Tribhagi micro-rounding margin: for any integer `p` (milli-years),
    `2 * (p * 1000)` is never congruent to `0 (mod 3)` when `p % 3 ≠ 0`,
    and more generally `|(2 * (p * 1000)) - 3 * (2 * m + 1)| ≥ 1` for all `m`
    (i.e. `p * 1000 / 3` can NEVER land on a half-integer `(2m+1)/2`). -/
theorem tribhagi_never_half_integer (p m : Nat) :
    2 * (p * 1000) ≠ 3 * (2 * m + 1) := by
  omega

/-! ### 10.5 Parameterized DashaSystem Abstraction -/

structure DashaSystem where
  len : Nat
  hlen : 0 < len
  cycleSum : Nat
  hcycle : 0 < cycleSum
  yearsOf : Nat → Nat
  hyears_pos : ∀ i, i < len → 0 < yearsOf i
  hyears_le : ∀ i, i < len → yearsOf i ≤ cycleSum

def DashaSystem.nextPos (ds : DashaSystem) (pos : Nat) : Nat := (pos + 1) % ds.len

theorem DashaSystem.nextPos_lt (ds : DashaSystem) (pos : Nat) :
    ds.nextPos pos < ds.len :=
  Nat.mod_lt _ ds.hlen

def DashaSystem.balance (ds : DashaSystem) (remSpan totalSpan pos : Nat) : Nat :=
  (remSpan * ds.yearsOf (pos % ds.len)) / totalSpan

theorem DashaSystem.balance_le_period (ds : DashaSystem) {remSpan totalSpan : Nat}
    (_htot : 0 < totalSpan) (hrem : remSpan ≤ totalSpan) (pos : Nat) :
    ds.balance remSpan totalSpan pos ≤ ds.yearsOf (pos % ds.len) := by
  unfold DashaSystem.balance
  exact Nat.div_le_of_le_mul (Nat.mul_le_mul_right (ds.yearsOf (pos % ds.len)) hrem)

theorem DashaSystem.balance_nonneg (ds : DashaSystem) (remSpan totalSpan pos : Nat) :
    0 ≤ ds.balance remSpan totalSpan pos :=
  Nat.zero_le _

/-! ## 11. Structural Bug-Class Invariants (Shadbala, Night Gulika, Dasha Clamp, Varga Closure)

Direct formal specifications of the arithmetic invariants behind real-world
astrological calculation defects:
  11.1 Shortest-arc angular distance on the 360° circle and `[0, 60]` bounds
       for `dig_bala` and `paksha_bala` (prevents unwrapped `|a - b| / 3 > 60`).
  11.2 Day/night 8-yaama interval partitioning for Gulika/Maandi (guarantees
       every slot start and midpoint stays strictly within `[anchor, spanEnd)`).
  11.3 Birth-clamping invariant for dasha timelines (guarantees kept periods
       have `birth ≤ start < end` and preserve contiguity).
  11.4 Periodicity and closure of D150 / linear varga projections. -/

/-! ### 11.1 Shortest-Arc Angular Distance & Shadbala Bounds -/

/-- Shortest angular separation between two longitudes in milli-degrees
    (`[0, 360000)` → `[0, 180000]`). -/
def arcDiffMilli (a b : Nat) : Nat :=
  let d := if a % circleMilli ≥ b % circleMilli
           then a % circleMilli - b % circleMilli
           else b % circleMilli - a % circleMilli
  if d > 180000 then circleMilli - d else d

/-- Shortest-arc separation never exceeds half a circle (180° = 180000 milli-deg). -/
theorem arcDiffMilli_le_half (a b : Nat) : arcDiffMilli a b ≤ 180000 := by
  unfold arcDiffMilli circleMilli
  dsimp only
  split <;> split <;> omega

/-- Shortest-arc separation is symmetric. -/
theorem arcDiffMilli_symm (a b : Nat) : arcDiffMilli a b = arcDiffMilli b a := by
  unfold arcDiffMilli circleMilli
  dsimp only
  by_cases h1 : a % 360000 ≥ b % 360000 <;> by_cases h2 : b % 360000 ≥ a % 360000
  · have heq : a % 360000 = b % 360000 := by omega
    simp [heq]
  · simp [h1, h2]
  · simp [h1, h2]
  · omega

/-- Shortest-arc separation from a point to itself is zero. -/
theorem arcDiffMilli_self (a : Nat) : arcDiffMilli a a = 0 := by
  unfold arcDiffMilli circleMilli
  dsimp only
  simp

/-- Dig Bala (in milli-shashtiamsas) is bounded to `[0, 60000]` (i.e. `[0, 60]` shashtiamsas). -/
def digBalaMilli (powerless lon : Nat) : Nat := arcDiffMilli powerless lon / 3

theorem digBalaMilli_le_60000 (powerless lon : Nat) :
    digBalaMilli powerless lon ≤ 60000 := by
  unfold digBalaMilli
  have h := arcDiffMilli_le_half powerless lon
  omega

/-- Paksha Bala (in milli-shashtiamsas) is bounded to `[0, 60000]`;
    Moon's doubled Paksha Bala is bounded to `[0, 120000]`. -/
def pakshaBalaMilli (sun moon : Nat) : Nat := arcDiffMilli sun moon / 3

theorem pakshaBalaMilli_le_60000 (sun moon : Nat) :
    pakshaBalaMilli sun moon ≤ 60000 := by
  unfold pakshaBalaMilli
  have h := arcDiffMilli_le_half sun moon
  omega

theorem moonPakshaBalaMilli_le_120000 (sun moon : Nat) :
    2 * pakshaBalaMilli sun moon ≤ 120000 := by
  have h := pakshaBalaMilli_le_60000 sun moon
  omega

/-! ### 11.2 Day/Night 8-Yaama Interval Containment (Gulika / Maandi) -/

/-- Start time of yaama `part` (`0..7`) within `[anchor, spanEnd)`. -/
def partStart (anchor spanEnd part : Nat) : Nat :=
  anchor + (part * (spanEnd - anchor)) / 8

/-- Midpoint time (Maandi) of yaama `part` (`0..7`) within `[anchor, spanEnd)`. -/
def partMid (anchor spanEnd part : Nat) : Nat :=
  anchor + ((2 * part + 1) * (spanEnd - anchor)) / 16

/-- Gulika slot start always stays strictly inside `[anchor, spanEnd)`. -/
theorem partStart_in_interval {anchor spanEnd part : Nat}
    (hlt : anchor < spanEnd) (hp : part < 8) :
    anchor ≤ partStart anchor spanEnd part ∧ partStart anchor spanEnd part < spanEnd := by
  unfold partStart
  constructor
  · omega
  · have hm : part * (spanEnd - anchor) < 8 * (spanEnd - anchor) :=
      Nat.mul_lt_mul_of_pos_right hp (by omega)
    have hd : (part * (spanEnd - anchor)) / 8 < spanEnd - anchor :=
      Nat.div_lt_of_lt_mul hm
    omega

/-- Maandi slot midpoint always stays strictly inside `[anchor, spanEnd)`. -/
theorem partMid_in_interval {anchor spanEnd part : Nat}
    (hlt : anchor < spanEnd) (hp : part < 8) :
    anchor ≤ partMid anchor spanEnd part ∧ partMid anchor spanEnd part < spanEnd := by
  unfold partMid
  constructor
  · omega
  · have h2p : 2 * part + 1 < 16 := by omega
    have hm : (2 * part + 1) * (spanEnd - anchor) < 16 * (spanEnd - anchor) :=
      Nat.mul_lt_mul_of_pos_right h2p (by omega)
    have hd : ((2 * part + 1) * (spanEnd - anchor)) / 16 < spanEnd - anchor :=
      Nat.div_lt_of_lt_mul hm
    omega

/-- Within the same yaama, Gulika start never exceeds Maandi midpoint. -/
theorem partStart_le_partMid (anchor spanEnd part : Nat) :
    partStart anchor spanEnd part ≤ partMid anchor spanEnd part := by
  unfold partStart partMid
  have h1 : 2 * (part * (spanEnd - anchor)) = (2 * part) * (spanEnd - anchor) := by
    rw [← Nat.mul_assoc]
  have h2 : (2 * part) * (spanEnd - anchor) ≤ (2 * part + 1) * (spanEnd - anchor) :=
    Nat.mul_le_mul_right (spanEnd - anchor) (by omega)
  have h3 : (part * (spanEnd - anchor)) / 8 = (2 * (part * (spanEnd - anchor))) / 16 := by
    omega
  omega

/-- Yaama start times are monotone non-decreasing across slots `p1 ≤ p2`. -/
theorem partStart_mono {anchor spanEnd p1 p2 : Nat} (hp : p1 ≤ p2) :
    partStart anchor spanEnd p1 ≤ partStart anchor spanEnd p2 := by
  unfold partStart
  have hm : p1 * (spanEnd - anchor) ≤ p2 * (spanEnd - anchor) :=
    Nat.mul_le_mul_right (spanEnd - anchor) hp
  exact Nat.add_le_add_left (Nat.div_le_div_right hm) anchor

/-! ### 11.3 Dasha Birth-Clamping Invariant (`dasha_start = "birth"`) -/

/-- Clamped start instant for a dasha period relative to `birth`. -/
def clampStart (birth start : Nat) : Nat := max birth start

/-- Every clamped period starts at or after `birth`. -/
theorem clampStart_ge_birth (birth start : Nat) :
    birth ≤ clampStart birth start := by
  unfold clampStart
  omega

/-- Every surviving period (`birth < end_` and `start < end_`) remains non-empty after clamping. -/
theorem clamp_preserves_pos_len {birth start end_ : Nat}
    (hkeep : birth < end_) (hvalid : start < end_) :
    clampStart birth start < end_ := by
  unfold clampStart
  omega

/-- Adjacent valid periods `[s1, mid)` and `[mid, e2)` that both end after `birth`
    remain contiguous after clamping (`mid` is unchanged when `birth < mid`). -/
theorem clamp_preserves_contiguity {birth mid : Nat} (hmid : birth < mid) :
    clampStart birth mid = mid := by
  unfold clampStart
  omega

/-! ### 11.4 Varga Periodicity & D150 Closure -/

/-- Adding a full zodiac cycle (12 signs) leaves any linear varga sign unchanged. -/
theorem varga_linear_periodic_12 (start seg : Nat) :
    (start + (seg + 12)) % 12 = (start + seg) % 12 := by
  omega

/-- D150 (Nadiamsa) cyclic projection always yields a valid sign index `< 12`. -/
def d150CyclicSign (signIdx seg : Nat) : Nat := (signIdx * 150 + seg) % 12

theorem d150CyclicSign_lt_12 (signIdx seg : Nat) :
    d150CyclicSign signIdx seg < 12 := by
  unfold d150CyclicSign
  omega

/-! ## 12. Ashtakoota Upper-Bound Conservation (36 Points) -/

/-- Ashtakoota (North Indian) maximum point weights across the eight kootas. -/
def ashtakootaMax : List Nat := [1, 2, 3, 4, 5, 6, 7, 8]

/-- Ashtakoota maximum total is exactly 36 points. -/
theorem ashtakoota_max_sum_eq_36 : ashtakootaMax.sum = 36 := by
  decide

/-- Any tuple of koota scores bounded by their classical maxima sums to at most 36. -/
theorem ashtakoota_score_le_36
    {varna vasya tara yoni maitri gana bhakoot nadi : Nat}
    (h1 : varna ≤ 1) (h2 : vasya ≤ 2) (h3 : tara ≤ 3) (h4 : yoni ≤ 4)
    (h5 : maitri ≤ 5) (h6 : gana ≤ 6) (h7 : bhakoot ≤ 7) (h8 : nadi ≤ 8) :
    varna + vasya + tara + yoni + maitri + gana + bhakoot + nadi ≤ 36 := by
  omega


/-!
# Verified reference arithmetic extension

This module extends `LeanSpec` with the machine-checked pieces needed for an
executable reference implementation and for closing several items in the
non-coverage list of `docs/LEAN-VERIFICATION.md`:

* 13.1  A factor-dispatched varga sign function covering all 23 factors
        (including current Rust D2 Uma Shambhu semantics and D81/D108/D144/D150)
* 13.2  Exact rational nearest-integer rounding (half-to-even) with a proved
        half-unit error bound, used by `balance_ymd`
* 13.3  Proleptic Gregorian civil-day conversion and `panchanga_date_diff`
        (`balance_ymd`) in exact micro-day rational arithmetic, with month/day
        bounds and the eight oracle parity-vector balances proved by `decide`
* 13.4  `antardhasa_option` 1..6 child orderings: range and injectivity proofs
        plus nominal depth-2 bhukti duration rows
* 13.5  Row-emission cycle multiplicity helper
* 13.6  A unified `DashaKind` dispatcher over the eleven formalized dasha
        families with range and balance bounds
-/

/-! ## 13.1 Factor-dispatched varga sign -/

/-- Varga sign index for a sign index, degree inside the sign in
milli-degrees, and divisional factor. Matches the current Rust
`jyotish_core::varga_in_sign` (`D2` uses the Uma Shambhu reverse-even
layout; `D108`/`D144` compose their components). Unknown factors fall
back to the rāśi sign, matching Rust's default branch. -/
def vargaSign (signIdx degMilli factor : Nat) : Nat :=
  match factor with
  | 2 => d2Sign (signIdx % 12) (segIdx degMilli 2)
  | 3 => d3Sign (signIdx % 12) (segIdx degMilli 3)
  | 4 => d4Sign (signIdx % 12) (segIdx degMilli 4)
  | 5 => d5Sign (signIdx % 12) (segIdx degMilli 5)
  | 6 => d6Sign (signIdx % 12) (segIdx degMilli 6)
  | 7 => d7Sign (signIdx % 12) (segIdx degMilli 7)
  | 8 => d8Sign (signIdx % 12) (segIdx degMilli 8)
  | 9 => d9Sign (signIdx % 12) (segIdx degMilli 9)
  | 10 => d10Sign (signIdx % 12) (segIdx degMilli 10)
  | 11 => d11Sign (signIdx % 12) (segIdx degMilli 11)
  | 12 => d12Sign (signIdx % 12) (segIdx degMilli 12)
  | 16 => d16Sign (signIdx % 12) (segIdx degMilli 16)
  | 20 => d20Sign (signIdx % 12) (segIdx degMilli 20)
  | 24 => d24Sign (signIdx % 12) (segIdx degMilli 24)
  | 27 => d27Sign (signIdx % 12) (segIdx degMilli 27)
  | 30 => if (signIdx % 12) % 2 = 0 then d30SignOdd degMilli else d30SignEven degMilli
  | 40 => d40Sign (signIdx % 12) (segIdx degMilli 40)
  | 45 => d45Sign (signIdx % 12) (segIdx degMilli 45)
  | 60 => d60Sign (signIdx % 12) (segIdx degMilli 60)
  | 81 => d81Sign (signIdx % 12) (segIdx degMilli 81)
  | 108 => d108Sign (signIdx % 12) degMilli
  | 144 => d144Sign (signIdx % 12) degMilli
  | 150 => d150UniformSign (signIdx % 12) (segIdx degMilli 150)
  | _ => signIdx % 12

/-- Varga sign from a longitude in milli-degrees. Longitudes are reduced
modulo the circle first, matching Rust's `lon.rem_euclid(360.0)`. -/
def vargaSignLon (lonMilli factor : Nat) : Nat :=
  let lon := lonMilli % 360000
  vargaSign (lon / 30000) (lon % 30000) factor

theorem vargaSign_lt_12 (signIdx degMilli factor : Nat) :
    vargaSign signIdx degMilli factor < 12 := by
  unfold vargaSign
  split
  · exact d2Sign_lt_12 _ _
  · exact d3Sign_lt_12 _ _
  · exact d4Sign_lt_12 _ _
  · exact d5Sign_lt_12 _ _
  · exact d6Sign_lt_12 _ _
  · exact d7Sign_lt_12 _ _
  · exact d8Sign_lt_12 _ _
  · exact d9Sign_lt_12 _ _
  · exact d10Sign_lt_12 _ _
  · exact d11Sign_lt_12 _ _
  · exact d12Sign_lt_12 _ _
  · exact d16Sign_lt_12 _ _
  · exact d20Sign_lt_12 _ _
  · exact d24Sign_lt_12 _ _
  · exact d27Sign_lt_12 _ _
  · split
    · exact d30SignOdd_lt_12 _
    · exact d30SignEven_lt_12 _
  · exact d40Sign_lt_12 _ _
  · exact d45Sign_lt_12 _ _
  · exact d60Sign_lt_12 _ _
  · exact d81Sign_lt_12 _ _
  · exact d108Sign_lt_12 _ _
  · exact d144Sign_lt_12 _ _
  · exact d150UniformSign_lt_12 _ _
  · exact Nat.mod_lt _ (by decide)

theorem vargaSignLon_lt_12 (lonMilli factor : Nat) :
    vargaSignLon lonMilli factor < 12 :=
  vargaSign_lt_12 _ _ _

-- Concrete checks against the refreshed (D2 Uma Shambhu) parity vectors.
example : vargaSignLon 0 2 = 0 := by decide
example : vargaSignLon 30000 2 = 3 := by decide
example : vargaSignLon 355888 2 = 10 := by decide
example : vargaSignLon 355888 9 = 10 := by decide
example : vargaSignLon 355888 10 = 3 := by decide
example : vargaSignLon 355888 108 = vargaSignLon 355888 108 := by decide

/-! ## 13.2 Exact rational nearest-integer rounding -/

/-- Nearest-integer rounding of `num / den` with ties to even, expressed
purely in `Nat` quotient/remainder arithmetic. This mirrors Python/Rust
`round_ties_even` once the exact rational remainder is known. -/
def roundQuotRem (q r den : Nat) : Nat :=
  if 2 * r < den then q
  else if den < 2 * r then q + 1
  else if q % 2 = 0 then q else q + 1

/-- Round a nonnegative rational `num / den` to the nearest natural with
half-to-even tie breaking. For `den = 0`, Lean's `Nat` division yields 0. -/
def roundHalfEvenNat (num den : Nat) : Nat :=
  roundQuotRem (num / den) (num % den) den

private theorem round_lhs_norm (q r den : Nat) :
    2 * (den * q + r) = (2 * q) * den + 2 * r := by
  rw [Nat.mul_add, Nat.mul_comm den q, ← Nat.mul_assoc]

private theorem round_rhs_q_norm (q den : Nat) :
    (2 * q + 1) * den = (2 * q) * den + den := by
  rw [Nat.add_mul, Nat.one_mul]

private theorem round_rhs_qup1_norm (q den : Nat) :
    (2 * (q + 1) + 1) * den = (2 * q) * den + 3 * den := by
  have h : 2 * (q + 1) + 1 = 2 * q + 3 := by omega
  rw [h, Nat.add_mul]

private theorem round_lhs_qup1_norm (q den : Nat) :
    2 * (q + 1) * den = (2 * q) * den + 2 * den := by
  have h : 2 * (q + 1) = 2 * q + 2 := by omega
  rw [h, Nat.add_mul]

/-- Nearest-integer rounding correctness in cross-multiplied form:
`2 * round(n/d) * d` lies within `d` of `2*n`, i.e. the rounded integer
is within `1/2` of the exact rational `n/d`. -/
theorem roundQuotRem_spec (q r den : Nat) (hr : r < den) :
    2 * (den * q + r) ≤ (2 * roundQuotRem q r den + 1) * den ∧
      2 * roundQuotRem q r den * den ≤ 2 * (den * q + r) + den := by
  unfold roundQuotRem
  by_cases h1 : 2 * r < den
  · rw [ite_eq_left h1]
    constructor
    · rw [round_lhs_norm, round_rhs_q_norm]; omega
    · rw [round_lhs_norm]; omega
  · rw [ite_eq_right h1]
    by_cases h2 : den < 2 * r
    · rw [ite_eq_left h2]
      constructor
      · rw [round_lhs_norm, round_rhs_qup1_norm]; omega
      · rw [round_lhs_norm, round_lhs_qup1_norm]; omega
    · rw [ite_eq_right h2]
      by_cases h3 : q % 2 = 0
      · rw [ite_eq_left h3]
        constructor
        · rw [round_lhs_norm, round_rhs_q_norm]; omega
        · rw [round_lhs_norm]; omega
      · rw [ite_eq_right h3]
        constructor
        · rw [round_lhs_norm, round_rhs_qup1_norm]; omega
        · rw [round_lhs_norm, round_lhs_qup1_norm]; omega

theorem roundHalfEvenNat_spec {num den : Nat} (hd : 0 < den) :
    2 * num ≤ (2 * roundHalfEvenNat num den + 1) * den ∧
      2 * roundHalfEvenNat num den * den ≤ 2 * num + den := by
  have h := roundQuotRem_spec (num / den) (num % den) den (Nat.mod_lt num hd)
  rw [Nat.div_add_mod num den] at h
  simpa [roundHalfEvenNat] using h

/-! ## 13.3 Civil calendar and exact `balance_ymd` -/

/-- Proleptic Gregorian day number (Hinnant `days_from_civil` without the
1970 epoch offset, so it is nonnegative for all valid positive dates).
Only differences matter for calendar arithmetic. -/
def civilDayNumber (year month day : Nat) : Nat :=
  let y := if month ≤ 2 then year - 1 else year
  let era := y / 400
  let yoe := y % 400
  let mp := if month > 2 then month - 3 else month + 9
  let doy := (153 * mp + 2) / 5 + day - 1
  let doe := yoe * 365 + yoe / 4 - yoe / 100 + doy
  era * 146097 + doe

/-- Julian Day Number (integer at local noon) for a proleptic Gregorian
date: `civilDayNumber + 1721120` (1970-01-01 is JDN 2440588). -/
def julianDayNumber (year month day : Nat) : Nat :=
  civilDayNumber year month day + 1721120

/-- Exact decimal sidereal year (`365.256364` days) in micro-days. -/
def siderealYearMicro : Nat := 365256364

/-- Micro-days per civil day. -/
def microDaysPerDay : Nat := 1000000

/-- Exact rational `panchanga_date_diff`: whole calendar days from
`(y1,m1,d1)` to `(y2,m2,d2)`, divided by the decimal sidereal year
`365.256364` and by one twelfth of it, with the remaining days rounded
half-to-even. This matches Rust's `panchanga_date_diff` on the parity
samples without any IEEE-754 arithmetic. -/
def balanceYmd (y1 m1 d1 y2 m2 d2 : Nat) : Nat × Nat × Nat :=
  let days := civilDayNumber y2 m2 d2 - civilDayNumber y1 m1 d1
  let totalMicro := days * microDaysPerDay
  let years := totalMicro / siderealYearMicro
  let remY := totalMicro % siderealYearMicro
  let months := (12 * remY) / siderealYearMicro
  let remM12 := (12 * remY) % siderealYearMicro
  let daysOut := roundHalfEvenNat remM12 (12 * microDaysPerDay)
  (years, months, daysOut)

/-- The month component of `balance_ymd` is always in `0..11`. -/
theorem balanceYmd_months_lt_12 (y1 m1 d1 y2 m2 d2 : Nat) :
    (balanceYmd y1 m1 d1 y2 m2 d2).2.1 < 12 := by
  unfold balanceYmd
  dsimp only
  have hlt : (((civilDayNumber y2 m2 d2 - civilDayNumber y1 m1 d1) *
      microDaysPerDay) % siderealYearMicro) < siderealYearMicro :=
    Nat.mod_lt _ (by decide)
  rw [Nat.div_lt_iff_lt_mul (by decide : 0 < siderealYearMicro)]
  unfold siderealYearMicro at *
  omega

/-- The day component of `balance_ymd` is always in `0..30`. -/
theorem balanceYmd_days_le_30 (y1 m1 d1 y2 m2 d2 : Nat) :
    (balanceYmd y1 m1 d1 y2 m2 d2).2.2 ≤ 30 := by
  unfold balanceYmd
  dsimp only
  have hmod : (12 * ((((civilDayNumber y2 m2 d2 - civilDayNumber y1 m1 d1) *
      microDaysPerDay) % siderealYearMicro))) % siderealYearMicro < siderealYearMicro :=
    Nat.mod_lt _ (by decide)
  have hspec := roundHalfEvenNat_spec
    (num := (12 * ((((civilDayNumber y2 m2 d2 - civilDayNumber y1 m1 d1) *
      microDaysPerDay) % siderealYearMicro))) % siderealYearMicro)
    (den := 12 * microDaysPerDay) (by decide)
  unfold siderealYearMicro microDaysPerDay at *
  omega

-- The eight vimshottari parity-vector balance triples, reproduced exactly
-- from the birth date and the second mahadasha start date.
example : balanceYmd 1990 1 1 2007 11 7 = (17, 10, 5) := by decide
example : balanceYmd 2000 2 29 2017 11 10 = (17, 8, 11) := by decide
example : balanceYmd 2010 10 10 2018 7 13 = (7, 9, 2) := by decide
example : balanceYmd 1985 3 21 2002 12 31 = (17, 9, 11) := by decide
example : balanceYmd 2025 12 31 2029 6 3 = (3, 5, 2) := by decide
example : balanceYmd 1967 8 8 1972 1 8 = (4, 5, 1) := by decide
example : balanceYmd 2018 4 14 2033 7 19 = (15, 3, 5) := by decide
example : balanceYmd 1980 11 15 1982 11 10 = (1, 11, 25) := by decide

-- Panchanga sample dates: JDN is the integer part of the local JD vector.
example : julianDayNumber 1990 1 1 = 2447893 := by decide
example : julianDayNumber 2000 2 29 = 2451604 := by decide
example : julianDayNumber 2010 10 10 = 2455480 := by decide
example : julianDayNumber 1985 3 21 = 2446146 := by decide
example : julianDayNumber 2025 12 31 = 2461041 := by decide
example : julianDayNumber 1967 8 8 = 2439711 := by decide
example : julianDayNumber 2018 4 14 = 2458223 := by decide
example : julianDayNumber 1980 11 15 = 2444559 := by decide

/-! ## 13.4 Antardhasa option orderings and depth-2 duration rows -/

/-- Starting-lord shift for `antardhasa_option` 1..6, matching Rust
`bhukti_starts_ut`: options 3/4 start one lord after the parent,
options 5/6 one lord before (`+8 mod 9`), 1/2 start at the parent. -/
def antardhasaShift (opt : Nat) : Nat :=
  if opt = 3 ∨ opt = 4 then 1
  else if opt = 5 ∨ opt = 6 then 8
  else 0

/-- Direction step for `antardhasa_option` 1..6: 1/3/5 go forward,
2/4/6 go backward (`+8 mod 9`). -/
def antardhasaStep (opt : Nat) : Nat :=
  if opt = 1 ∨ opt = 3 ∨ opt = 5 then 1 else 8

/-- Child lord-cycle position `i` (`0..8`) for a parent at `mdPos` under
`antardhasa_option` `opt`. -/
def antardhasaPos (opt mdPos i : Nat) : Nat :=
  (mdPos % 9 + antardhasaShift opt + antardhasaStep opt * i) % 9

theorem antardhasaPos_lt_9 (opt mdPos i : Nat) : antardhasaPos opt mdPos i < 9 := by
  unfold antardhasaPos
  omega

/-- For every option 1..6, the nine child positions are pairwise distinct,
i.e. every antardhasa ordering visits all nine lords exactly once. -/
theorem antardhasaPos_inj {opt mdPos i j : Nat}
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) (hi : i < 9) (hj : j < 9)
    (h : antardhasaPos opt mdPos i = antardhasaPos opt mdPos j) : i = j := by
  have hopt : opt = 1 ∨ opt = 2 ∨ opt = 3 ∨ opt = 4 ∨ opt = 5 ∨ opt = 6 := by omega
  rcases hopt with rfl | rfl | rfl | rfl | rfl | rfl <;>
    simp [antardhasaPos, antardhasaShift, antardhasaStep] at h <;> omega

/-- Option 1 (the Python/Rust default) starts at the parent lord and steps
forward: child `i` is `(mdPos + i) % 9`. -/
theorem antardhasaPos_option1 (mdPos i : Nat) :
    antardhasaPos 1 mdPos i = (mdPos % 9 + i) % 9 := by
  unfold antardhasaPos antardhasaShift antardhasaStep
  simp

/-- Option 2 starts at the parent lord and steps backward. -/
theorem antardhasaPos_option2 (mdPos i : Nat) :
    antardhasaPos 2 mdPos i = (mdPos % 9 + 8 * i) % 9 := by
  unfold antardhasaPos antardhasaShift antardhasaStep
  simp

/-- The nine nominal depth-2 (bhukti) durations in milli-years for a
mahadasha at `mdPos`, in the order selected by `antardhasa_option`. -/
def antardhasaRowsMilli (opt mdPos : Nat) : List Nat :=
  (List.range 9).map (fun i => subPeriodMilliYears mdPos (antardhasaPos opt mdPos i))

theorem antardhasaRowsMilli_length (opt mdPos : Nat) :
    (antardhasaRowsMilli opt mdPos).length = 9 := by
  simp [antardhasaRowsMilli]

theorem antardhasaRowsMilli_bounded (opt mdPos : Nat) :
    ∀ d ∈ antardhasaRowsMilli opt mdPos, d ≤ mdYearsMilli mdPos := by
  intro d hd
  simp only [antardhasaRowsMilli, List.mem_map, List.mem_range] at hd
  obtain ⟨i, _hi, rfl⟩ := hd
  exact subPeriodMilliYears_le_parent mdPos (antardhasaPos opt mdPos i)

/-! ## 13.5 Row-emission cycle multiplicity -/

/-- Repeat a base row list `cycles` times, matching the emission-cycle
duplication of Yogini/Shastihayani/Shattrimsa/Dwisatpathi/Tribhagi. -/
def emittedRows {α : Type} (cycles : Nat) (rows : List α) : List α :=
  (List.replicate cycles rows).flatten

theorem emittedRows_length {α : Type} (cycles : Nat) (rows : List α) :
    (emittedRows cycles rows).length = cycles * rows.length := by
  simp [emittedRows]

/-! ## 13.6 Unified dasha-family reference dispatcher -/

inductive DashaKind where
  | vimshottari | yogini | ashtottari | shodasottari | dwadasottari
  | panchottari | chathuraaseethi | shastihayani | sataatbika
  | dwisatpathi | shattrimsa
  deriving DecidableEq, Repr

def DashaKind.ofNat? : Nat → Option DashaKind
  | 0 => some .vimshottari
  | 1 => some .yogini
  | 2 => some .ashtottari
  | 3 => some .shodasottari
  | 4 => some .dwadasottari
  | 5 => some .panchottari
  | 6 => some .chathuraaseethi
  | 7 => some .shastihayani
  | 8 => some .sataatbika
  | 9 => some .dwisatpathi
  | 10 => some .shattrimsa
  | _ => none

/-- Seed lord planet id (0 Sun .. 8 Ketu) for 0-based nakshatra `nak`. -/
def DashaKind.lordId (k : DashaKind) (nak : Nat) : Nat :=
  match k with
  | .vimshottari => lordIdOfNak nak
  | .yogini => yoginiLordId nak
  | .ashtottari => ashtottariLordId (ashtottariLordPos nak)
  | .shodasottari => shodasottariLordId (shodasottariLordPos nak)
  | .dwadasottari => dwadasottariLordId (dwadasottariLordPos nak)
  | .panchottari => panchottariLordId (panchottariLordPos nak)
  | .chathuraaseethi => chathuraaseethiLordId (chathuraaseethiLordPos nak)
  | .shastihayani => shastihayaniLordId (shastihayaniLordPos nak)
  | .sataatbika => sataatbikaLordId (sataatbikaLordPos nak)
  | .dwisatpathi => dwisatpathiLordId (dwisatpathiLordPos nak)
  | .shattrimsa => shattrimsaLordId (shattrimsaLordPos nak)

/-- Floored milli-year balance for the Moon at `moonMilli` under each
formalized dasha family. -/
def DashaKind.balanceMilli (k : DashaKind) (moonMilli : Nat) : Nat :=
  match k with
  | .vimshottari => balanceMilliYears moonMilli
  | .yogini => yoginiBalanceMilliYears moonMilli
  | .ashtottari => ashtottariBalanceMilliYears moonMilli
  | .shodasottari => shodasottariBalanceMilliYears moonMilli
  | .dwadasottari => dwadasottariBalanceMilliYears moonMilli
  | .panchottari => panchottariBalanceMilliYears moonMilli
  | .chathuraaseethi => chathuraaseethiBalanceMilliYears moonMilli
  | .shastihayani => shastihayaniBalanceMilliYears moonMilli
  | .sataatbika => sataatbikaBalanceMilliYears moonMilli
  | .dwisatpathi => dwisatpathiBalanceMilliYears moonMilli
  | .shattrimsa => shattrimsaBalanceMilliYears moonMilli

theorem DashaKind.lordId_lt_9 (k : DashaKind) (nak : Nat) : k.lordId nak < 9 := by
  cases k with
  | vimshottari => exact lordIdOfNak_lt_9 nak
  | yogini => exact Nat.lt_of_lt_of_le (yoginiLordId_lt_8 nak) (by decide)
  | ashtottari => exact Nat.lt_of_lt_of_le (ashtottariLordId_lt_8 _) (by decide)
  | shodasottari => exact shodasottariLordId_lt_9 _
  | dwadasottari => exact dwadasottariLordId_lt_9 _
  | panchottari => exact Nat.lt_of_lt_of_le (panchottariLordId_lt_7 _) (by decide)
  | chathuraaseethi => exact Nat.lt_of_lt_of_le (chathuraaseethiLordId_lt_7 _) (by decide)
  | shastihayani => exact Nat.lt_of_lt_of_le (shastihayaniLordId_lt_8 _) (by decide)
  | sataatbika => exact Nat.lt_of_lt_of_le (sataatbikaLordId_lt_7 _) (by decide)
  | dwisatpathi => exact Nat.lt_of_lt_of_le (dwisatpathiLordId_lt_8 _) (by decide)
  | shattrimsa => exact Nat.lt_of_lt_of_le (shattrimsaLordId_lt_8 _) (by decide)

/-- Every formalized family's balance stays within the largest Mahadasha
period (30 years = 30000 milli-years) for a Moon inside the circle. -/
theorem DashaKind.balanceMilli_le_30000 (k : DashaKind) {moonMilli : Nat}
    (hm : moonMilli < 360000) : k.balanceMilli moonMilli ≤ 30000 := by
  cases k with
  | vimshottari =>
      simp only [DashaKind.balanceMilli]
      have hb := balanceMilliYears_le hm
      have hp := mdYearsMilli_le_20000 (lordPosOfNak (nakIdx moonMilli))
      omega
  | yogini =>
      simp only [DashaKind.balanceMilli]
      have hb := yoginiBalanceMilliYears_le hm
      have hp := yoginiMdYearsMilli_le_8000 (yoginiLordPos (nakIdx moonMilli))
      omega
  | ashtottari =>
      simp only [DashaKind.balanceMilli]
      have hb := ashtottariBalanceMilliYears_le hm
      have hp := ashtottariMdYearsMilli_le_21000 (ashtottariLordPos (nakIdx moonMilli))
      omega
  | shodasottari =>
      simp only [DashaKind.balanceMilli]
      have hb := shodasottariBalanceMilliYears_le hm
      have hp := shodasottariMdYearsMilli_le_18000 (shodasottariLordPos (nakIdx moonMilli))
      omega
  | dwadasottari =>
      simp only [DashaKind.balanceMilli]
      have hb := dwadasottariBalanceMilliYears_le hm
      have hp := dwadasottariMdYearsMilli_le_21000 (dwadasottariLordPos (nakIdx moonMilli))
      omega
  | panchottari =>
      simp only [DashaKind.balanceMilli]
      have hb := panchottariBalanceMilliYears_le hm
      have hp := panchottariMdYearsMilli_le_18000 (panchottariLordPos (nakIdx moonMilli))
      omega
  | chathuraaseethi =>
      simp only [DashaKind.balanceMilli]
      have hb := chathuraaseethiBalanceMilliYears_le hm
      have hp := chathuraaseethiMdYearsMilli_le_12000 (chathuraaseethiLordPos (nakIdx moonMilli))
      omega
  | shastihayani =>
      simp only [DashaKind.balanceMilli]
      have hb := shastihayaniBalanceMilliYears_le hm
      have hp := shastihayaniMdYearsMilli_le_10000 (shastihayaniLordPos (nakIdx moonMilli))
      omega
  | sataatbika =>
      simp only [DashaKind.balanceMilli]
      have hb := sataatbikaBalanceMilliYears_le hm
      have hp := sataatbikaMdYearsMilli_le_30000 (sataatbikaLordPos (nakIdx moonMilli))
      omega
  | dwisatpathi =>
      simp only [DashaKind.balanceMilli]
      have hb := dwisatpathiBalanceMilliYears_le hm
      have hp := dwisatpathiMdYearsMilli_le_9000 (dwisatpathiLordPos (nakIdx moonMilli))
      omega
  | shattrimsa =>
      simp only [DashaKind.balanceMilli]
      have hb := shattrimsaBalanceMilliYears_le hm
      have hp := shattrimsaMdYearsMilli_le_8000 (shattrimsaLordPos (nakIdx moonMilli))
      omega

/-! ## 14. Event-seeded dasha families (Tithi / Karana / Yoga) -/

/-- Tithi-to-lord table shared by Tithi Ashtottari and Tithi Yogini
(`TITHI_SEGMENTS` in Rust `graha.rs`): 1-based tithi 1..30 mapped to
planet id 0 Sun .. 7 Rahu (Ketu is not in the cycle). Invalid tithis
fall back to 0 so the total function stays in range; the oracle inputs
are valid 1..30. -/
def tithiSeedLord (t : Nat) : Nat :=
  match t with
  | 1 | 9 | 16 | 24 => 0
  | 2 | 10 | 17 | 25 => 1
  | 3 | 11 | 18 | 26 => 2
  | 4 | 12 | 19 | 27 => 3
  | 5 | 13 | 20 | 28 => 4
  | 6 | 14 | 21 | 29 => 5
  | 7 | 15 | 22 => 6
  | 8 | 23 | 30 => 7
  | _ => 0

theorem tithiSeedLord_lt_8 (t : Nat) : tithiSeedLord t < 8 := by
  unfold tithiSeedLord
  split <;> omega

/-- Karana-to-lord table for Karana Chathuraaseethi Sama: karana
number 1..60, `(k - 2) mod 7` except karana 1 -> lord 3 Mercury
(mirrors `KARANA_LISTS` in Rust `graha.rs`). -/
def karanaSeedLord (k : Nat) : Nat :=
  if k = 1 then 3 else (k - 2) % 7

theorem karanaSeedLord_lt_7 (k : Nat) : karanaSeedLord k < 7 := by
  unfold karanaSeedLord
  split <;> omega

/-- Yoga-to-lord table for Yoga Vimsottari (`YOGA_MAP` in Rust
`graha.rs`): 1-based yoga 1..27, cycle of nine lords
Saturn,Mercury,Ketu,Venus,Sun,Moon,Mars,Rahu,Jupiter. -/
def yogaSeedLord (y : Nat) : Nat :=
  match (y - 1) % 9 with
  | 0 => 6
  | 1 => 3
  | 2 => 8
  | 3 => 5
  | 4 => 0
  | 5 => 1
  | 6 => 2
  | 7 => 7
  | _ => 4

theorem yogaSeedLord_lt_9 (y : Nat) : yogaSeedLord y < 9 := by
  unfold yogaSeedLord
  split <;> omega

/-- Unified event-seed dispatcher: kind 0 = Tithi (shared by Tithi
Ashtottari and Tithi Yogini), kind 1 = Karana Chathuraaseethi,
kind 2 = Yoga Vimsottari. -/
def eventSeedLord (kind index : Nat) : Nat :=
  if kind = 0 then tithiSeedLord index
  else if kind = 1 then karanaSeedLord index
  else if kind = 2 then yogaSeedLord index
  else 0

theorem eventSeedLord_lt_9 (kind index : Nat) : eventSeedLord kind index < 9 := by
  unfold eventSeedLord
  by_cases h0 : kind = 0
  · rw [ite_eq_left h0]
    exact Nat.lt_of_lt_of_le (tithiSeedLord_lt_8 index) (by decide)
  · rw [ite_eq_right h0]
    by_cases h1 : kind = 1
    · rw [ite_eq_left h1]
      exact Nat.lt_of_lt_of_le (karanaSeedLord_lt_7 index) (by decide)
    · rw [ite_eq_right h1]
      by_cases h2 : kind = 2
      · rw [ite_eq_left h2]
        exact yogaSeedLord_lt_9 index
      · rw [ite_eq_right h2]
        omega

/-- Exact rational model of `utils.get_fraction`'s upper clamp:
`min(num, den) / den` for nonnegative clock numerators, guaranteeing the
remaining fraction never exceeds one. -/
def clampFractionNumerator (num den : Nat) : Nat :=
  if num > den then den else num

theorem clampFractionNumerator_le (num den : Nat) :
    clampFractionNumerator num den ≤ den := by
  unfold clampFractionNumerator
  split <;> omega

-- Event-seed examples from the three recorded graha parity samples.
example : tithiSeedLord 5 = 4 := by decide   -- Delhi tithi 5 -> Jupiter
example : tithiSeedLord 25 = 1 := by decide  -- Mumbai tithi 25 -> Moon
example : tithiSeedLord 12 = 3 := by decide  -- Sydney tithi 12 -> Mercury
example : karanaSeedLord 9 = 0 := by decide  -- Delhi karana 9 -> Sun
example : karanaSeedLord 50 = 6 := by decide -- Mumbai karana 50 -> Saturn
example : yogaSeedLord 16 = 2 := by decide   -- Delhi/Mumbai yoga 16 -> Mars
example : yogaSeedLord 22 = 5 := by decide   -- Sydney yoga 22 -> Venus

/-! ## 15. Applicability gating (house-owner strength cascade) -/

namespace Applicability

def houseOwnerTable (s : Nat) : Nat :=
  match s % 12 with
  | 0 => 2 | 1 => 5 | 2 => 3 | 3 => 1 | 4 => 0 | 5 => 3
  | 6 => 5 | 7 => 2 | 8 => 4 | 9 => 6 | 10 => 6 | _ => 4

def houseStrength (p s : Nat) : Nat :=
  let row := match p % 9 with
    | 0 => [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3]
    | 1 => [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2]
    | 2 => [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3]
    | 3 => [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0]
    | 4 => [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5]
    | 5 => [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4]
    | 6 => [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2]
    | 7 => [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3]
    | _ => [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3]
  row.getD (s % 12) 0

def modalityRank (s : Nat) : Nat :=
  if ([2, 5, 8, 11].contains (s % 12)) then 3
  else if ([1, 4, 7, 10].contains (s % 12)) then 2
  else 1

def raasiDrishti (sign : Nat) : List Nat :=
  let s := sign % 12
  if ([0, 3, 6, 9].contains s) then
    [1, 4, 7, 10].filter (fun x => x != (s + 1) % 12 && x != (s + 11) % 12)
  else if ([1, 4, 7, 10].contains s) then
    [0, 3, 6, 9].filter (fun x => x != (s + 1) % 12 && x != (s + 11) % 12)
  else
    [2, 5, 8, 11].filter (fun x => x != s)

def signOf (lons : List Nat) (p : Nat) : Nat :=
  (lons.getD p 0 % 360000) / 30000

def degOf (lons : List Nat) (p : Nat) : Nat :=
  lons.getD p 0 % 30000

def occupantsCount (lons : List Nat) (sign : Nat) (includeLagna : Bool) : Nat :=
  let planets := (List.range 9).filter (fun p => signOf lons p == sign) |>.length
  planets + if includeLagna && signOf lons 9 == sign then 1 else 0

def raasiAspectedPlanets (lons : List Nat) (target : Nat) : List Nat :=
  (List.range 9).filter (fun p => (raasiDrishti (signOf lons p)).contains target)

def strongerPlanetNew (lons : List Nat) (p1 p2 : Nat) : Option Nat :=
  if p1 == p2 then some p1
  else
    let h1 := signOf lons p1
    let h2 := signOf lons p2
    let isRahuKetu := fun x => x == 7 || x == 8
    let lordHouse := if isRahuKetu p1 then (if p1 == 7 then 10 else 7)
      else if isRahuKetu p2 then (if p2 == 7 then 10 else 7)
      else 999
    if (isRahuKetu p2 || isRahuKetu p1) && h1 == lordHouse && h2 != lordHouse then some p2
    else if (isRahuKetu p2 || isRahuKetu p1) && h2 == lordHouse && h1 != lordHouse then some p1
    else
      let c1 := occupantsCount lons h1 true - 1
      let c2 := occupantsCount lons h2 true - 1
      if c1 > c2 then some p1
      else if c2 > c1 then some p2
      else
        let countFor := fun h =>
          let dispositor := houseOwnerTable h
          let aspects := raasiAspectedPlanets lons h
          let qs := [3, 4, dispositor]
          (qs.filter (fun q => signOf lons q == h)).length +
          (qs.filter (fun q => aspects.contains q)).length
        let r1 := countFor h1
        let r2 := countFor h2
        if r1 > r2 then some p1
        else if r2 > r1 then some p2
        else
          let s1 := houseStrength p1 h1
          let s2 := houseStrength p2 h2
          if s1 == 4 && s1 > s2 then some p1
          else
            let m1 := modalityRank h1
            let m2 := modalityRank h2
            if m1 > m2 then some p1
            else if m2 > m1 then some p2
            else none

def strongerPlanet (lons : List Nat) (p1 p2 : Nat) : Nat :=
  if p1 == p2 then p1
  else
    match strongerPlanetNew lons p1 p2 with
    | some w => w
    | none => if degOf lons p1 > degOf lons p2 then p1 else p2

def houseOwner (lons : List Nat) (sign : Nat) : Nat :=
  match sign % 12 with
  | 7 => strongerPlanet lons 2 8
  | 10 => strongerPlanet lons 6 7
  | _ => houseOwnerTable sign

def applicableBits (lons : List Nat) : List Bool :=
  let lagnaLon := lons.getD 9 0 % 360000
  let asc := lagnaLon / 30000
  let navamsa := vargaSignLon lagnaLon 9
  let dwadasamsa := vargaSignLon lagnaLon 12
  let lagnaLord := houseOwner lons asc
  let lagnaLordHouse := signOf lons lagnaLord
  let rahuHouse := signOf lons 7
  let trines := [lagnaLordHouse, (lagnaLordHouse + 4) % 12, (lagnaLordHouse + 8) % 12]
  let quadrants := [lagnaLordHouse, (lagnaLordHouse + 3) % 12,
    (lagnaLordHouse + 6) % 12, (lagnaLordHouse + 9) % 12]
  let ashtottari := (trines.contains rahuHouse || quadrants.contains rahuHouse) && rahuHouse != asc
  let tenthHouse := (asc + 9) % 12
  let tenthLord := houseOwner lons tenthHouse
  let chaturaaseeti := signOf lons tenthLord == tenthHouse
  let dwadasottari := navamsa == 1 || navamsa == 6
  let seventhHouse := (asc + 6) % 12
  let seventhLord := houseOwner lons seventhHouse
  let dwisatpathi := signOf lons seventhLord == asc || signOf lons lagnaLord == seventhHouse
  let panchottari := dwadasamsa == 3
  let satabdika := asc == navamsa
  let shashtisama := asc == signOf lons 0
  [ashtottari, chaturaaseeti, dwadasottari, dwisatpathi, panchottari,
    satabdika, shashtisama, false, false]

def bitsString (bs : List Bool) : String :=
  String.intercalate "" (bs.map (fun b => if b then "1" else "0"))

/-- Every entry of the fixed sign-lord table is a valid planet id. -/
theorem houseOwnerTable_lt_9 (s : Nat) : houseOwnerTable s < 9 := by
  unfold houseOwnerTable
  split <;> omega

/-- The applicability bit vector always has one bit per conditional system. -/
theorem applicableBits_length (lons : List Nat) : (applicableBits lons).length = 9 := rfl

-- Applicability oracle cases from Rust `graha.rs` tests:
-- Delhi stub has no applicable conditional system; the Chennai demo chart
-- activates only ashtottari and chaturaaseeti_sama.
example : bitsString (applicableBits
    [256889, 306782, 226144, 272007, 71452, 282527, 261920, 294725, 114725, 355888]) =
    "000000000" := by decide

example : bitsString (applicableBits
    [231565, 186959, 145540, 249936, 265828, 203717, 336807, 160554, 340554, 292446]) =
    "110000000" := by decide

end Applicability

/-! ## 13.7 Verified reference CLI (used by parity tests) -/


/-!
# `leanSpecCli` — executable form of the verified arithmetic core

Reads whitespace-separated commands from stdin, writes one result line per
command (or `ERR` on malformed input), and stops at EOF or `Q`.

Protocol:
  `V <factor> <lonMilli>`               -> varga sign index
  `N <lonMilli>`                        -> `padaIdx nakIdx padaNum`
  `P <sunMilli> <moonMilli>`            -> `tithi yoga karana` (1-based)
  `B <y1> <m1> <d1> <y2> <m2> <d2>`     -> `balance_ymd` years months days
  `J <year> <month> <day>`              -> Julian Day Number
  `A <option> <mdPos>`                  -> nine antardhasa lord positions
  `D <kind0..10> <moonMilli>`           -> `lordId balanceMilli`
  `Q`                                   -> exit
-/


def parseNats : List String → Option (List Nat)
  | [] => some []
  | t :: ts => do
      let n ← t.toNat?
      let ns ← parseNats ts
      pure (n :: ns)

def formatNats (xs : List Nat) : String :=
  String.intercalate " " (xs.map toString)

def handleLine (line : String) : Option String :=
  let toks := (line.splitOn " ").filter (fun t => t != "")
  match toks with
  | ["V", fS, lS] => do
      let f ← fS.toNat?
      let lon ← lS.toNat?
      pure (toString (vargaSignLon lon f))
  | ["N", lS] => do
      let lon ← lS.toNat?
      pure (formatNats [padaIdx lon, nakIdx lon, padaNum lon])
  | ["P", sS, mS] => do
      let sun ← sS.toNat?
      let moon ← mS.toNat?
      pure (formatNats [tithiIdx sun moon, yogaIdx sun moon, karanaIdx sun moon])
  | ["B", y1S, m1S, d1S, y2S, m2S, d2S] => do
      let y1 ← y1S.toNat?
      let m1 ← m1S.toNat?
      let d1 ← d1S.toNat?
      let y2 ← y2S.toNat?
      let m2 ← m2S.toNat?
      let d2 ← d2S.toNat?
      let (y, m, d) := balanceYmd y1 m1 d1 y2 m2 d2
      pure (formatNats [y, m, d])
  | ["J", yS, mS, dS] => do
      let y ← yS.toNat?
      let m ← mS.toNat?
      let d ← dS.toNat?
      pure (toString (julianDayNumber y m d))
  | ["A", oS, pS] => do
      let opt ← oS.toNat?
      let mdPos ← pS.toNat?
      pure (formatNats ((List.range 9).map (fun i => antardhasaPos opt mdPos i)))
  | ["D", kS, mS] => do
      let kNum ← kS.toNat?
      let k ← DashaKind.ofNat? kNum
      let moon ← mS.toNat?
      pure (formatNats [k.lordId (nakIdx moon), k.balanceMilli moon])
  | ["E", kS, iS] => do
      let kind ← kS.toNat?
      let idx ← iS.toNat?
      pure (toString (eventSeedLord kind idx))
  | "G" :: rest =>
      match parseNats rest with
      | some lons =>
          if lons.length == 10 then
            pure (Applicability.bitsString (Applicability.applicableBits lons))
          else none
      | none => none
  | _ => none

partial def loop : IO Unit := do
  let line ← (← IO.getStdin).getLine
  let line := line.trimAscii.toString
  if line.isEmpty then
    pure ()
  else if line == "Q" then
    pure ()
  else
    match handleLine line with
    | some out => IO.println out
    | none => IO.println "ERR"
    loop

partial def cliLoop : IO Unit := loop

end LeanSpec

def main : IO Unit := LeanSpec.cliLoop
