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

/-- Pāda index 0..107 from longitude in milli-degrees. Precondition for
the `< 108` and interval lemmas: `lonMilli < circleMilli` (the Rust
exact helper carries the same domain precondition; the f64 helper
normalizes 360° to pada 0 first). -/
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
samples without any IEEE-754 arithmetic. Precondition: the second date is
at or after the first (the Rust wrapper's signed fallback for
reverse-ordered dates is outside this Nat model). -/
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
          let qs := if dispositor == 3 || dispositor == 4 then [3, 4]
            else [3, 4, dispositor]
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
          else if s2 == 4 && s2 > s1 then some p2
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

-- Classical Rule-2 unique-witness and symmetric Rule-3 witnesses vs the
-- old PyJHora duplicate/dead-branch behaviour:
example : houseOwner
    [160000, 280000, 70000, 160000, 190000, 100000, 130000, 310000, 40000, 190000] 7 = 8 := by decide
example : houseOwner
    [278952, 31084, 285289, 337125, 262394, 241828, 175996, 84759, 119851, 358477] 10 = 7 := by decide

end Applicability

/-! ## 16. Fixed-point dasha-year modes and exact event-clock fractions

This section closes two more pure-arithmetic pieces of the Rust engine
without introducing any f64 model:

* `DashaYearMode` mirrors `crates/jyotish-dashas/src/lib.rs`'s five
  modes and their nominal `days()` constants in exact nano-day
  fixed-point (`daysNano`). Rust's mean/savana branches offset a JD by
  `years * mode.days()` (`dasa_end_jd_ut_with_mode` /
  `dasa_start_jd_ut_with_mode`); `boundaryOffsetNano` mirrors that
  arithmetic exactly in integer nano-days. The `sidereal` mode's value
  is only its nominal hosted-profile constant (`365.256363004` days):
  the runtime true-sidereal branch uses dynamic Sun-arc crossings and
  remains unmodeled. Positivity, ordering, whole-year exactness,
  monotonicity and a 120-year bound are proved below.
* `eventClockNumerator` / `eventClockDenominator` mirror the shape of
  `utils.get_fraction(start, end, birth) = min((end-birth)/(end-start),
  1)` for valid nonnegative integer clock ticks. The negative-start
  f64 adjustment in Rust (`start < 0.0` recomputes
  `tl = (abs(start)/24 + 1).trunc()*24 + end - abs(start)`) and all f64
  rounding remain deliberately unmodeled. Tithi, yoga and karana
  divisions are represented as exact rational angle segments; an
  exact rational clock embedding (`AngleSegment` -> `ExactClockSegment`)
  shows the speed-cancelled remaining fraction equals the angle
  fraction without any floating-point step.
-/

/-- Fixed-point scale used for dasha-year day counts: nano-days per
day (and nano-years per year). -/
def nanoScale : Nat := 1000000000

/-- Dasha-year length modes mirroring Rust `DashaYearMode` in
`crates/jyotish-dashas/src/lib.rs` (Sidereal, Savana360, Tropical,
MeanSidereal, Lunar). -/
inductive DashaYearMode where
  | sidereal
  | savana360
  | tropical
  | meanSidereal
  | lunar
  deriving DecidableEq, Repr

/-- Nominal days per dasha year in nano-days (`1e-9` day units),
matching Rust `DashaYearMode::days()`:
Sidereal `365.256363004`, Savana360 `360`, Tropical `365.242190`,
MeanSidereal `365.256364`, Lunar `354.36707`. For `sidereal` this is
the nominal hosted-profile constant, not the dynamic true-Sun-arc
denominator. -/
def DashaYearMode.daysNano : DashaYearMode → Nat
  | .sidereal => 365256363004
  | .savana360 => 360000000000
  | .tropical => 365242190000
  | .meanSidereal => 365256364000
  | .lunar => 354367070000

/-- Every dasha-year length is strictly positive. -/
theorem DashaYearMode.daysNano_pos (m : DashaYearMode) : 0 < m.daysNano := by
  cases m <;> decide

/-- Every mode's year lies between 354 and 366 days. -/
theorem DashaYearMode.daysNano_bounds (m : DashaYearMode) :
    354000000000 ≤ m.daysNano ∧ m.daysNano ≤ 366000000000 := by
  cases m <;> decide

/-- The five constants preserve the Rust ordering:
lunar < savana360 < tropical < sidereal < meanSidereal. -/
theorem DashaYearMode.daysNano_order :
    DashaYearMode.lunar.daysNano < DashaYearMode.savana360.daysNano ∧
      DashaYearMode.savana360.daysNano < DashaYearMode.tropical.daysNano ∧
      DashaYearMode.tropical.daysNano < DashaYearMode.sidereal.daysNano ∧
      DashaYearMode.sidereal.daysNano < DashaYearMode.meanSidereal.daysNano := by
  decide

/-- Fixed-point boundary offset in nano-days for `yearsNano`
nano-years. Mirrors the mean/savana early-return arithmetic
`start + years * mode.days()` in `dasa_end_jd_ut_with_mode` and the
`birth - fraction * total_years * mode.days()` shift in
`dasa_start_jd_ut_with_mode`, floored to integer nano-days.
Whole-year inputs are exact (see `boundaryOffsetNano_wholeYears`); the
`sidereal` case is nominal only because runtime sidereal boundaries
use true Sun-arc crossings. -/
def DashaYearMode.boundaryOffsetNano (m : DashaYearMode) (yearsNano : Nat) : Nat :=
  (m.daysNano * yearsNano) / nanoScale

/-- A zero-length duration offsets by zero. -/
theorem DashaYearMode.boundaryOffsetNano_zero (m : DashaYearMode) :
    m.boundaryOffsetNano 0 = 0 := by
  simp [boundaryOffsetNano]

/-- The one-year offset is exactly the mode's constant for every mode. -/
theorem DashaYearMode.oneYearOffsetNano (m : DashaYearMode) :
    m.boundaryOffsetNano nanoScale = m.daysNano := by
  unfold boundaryOffsetNano nanoScale
  exact Nat.mul_div_cancel m.daysNano (by decide)

/-- For any integer number `k` of years (entered as `k * nanoScale`
nano-years), the fixed-point offset is exact: `k * daysNano`. -/
theorem DashaYearMode.boundaryOffsetNano_wholeYears (m : DashaYearMode) (k : Nat) :
    m.boundaryOffsetNano (k * nanoScale) = k * m.daysNano := by
  unfold boundaryOffsetNano nanoScale
  rw [← Nat.mul_assoc, Nat.mul_div_cancel _ (by decide), Nat.mul_comm]

/-- The fixed-point offset is monotone in the duration. -/
theorem DashaYearMode.boundaryOffsetNano_mono (m : DashaYearMode) {a b : Nat}
    (h : a ≤ b) : m.boundaryOffsetNano a ≤ m.boundaryOffsetNano b := by
  unfold boundaryOffsetNano
  exact Nat.div_le_div_right (Nat.mul_le_mul_left _ h)

/-- Flooring only reduces the exact rational product. -/
theorem DashaYearMode.boundaryOffsetNano_le_product (m : DashaYearMode) (y : Nat) :
    m.boundaryOffsetNano y ≤ m.daysNano * y := by
  unfold boundaryOffsetNano
  exact Nat.div_le_self _ _

/-- A full 120-year Vimshottari span stays below 43,830,763,680,000
nano-days (the meanSidereal maximum), checked by `decide` per mode. -/
theorem DashaYearMode.span120_bound (m : DashaYearMode) :
    m.boundaryOffsetNano (120 * nanoScale) ≤ 43830763680000 := by
  rw [m.boundaryOffsetNano_wholeYears 120]
  cases m <;> decide

-- 1-year fixed-point offsets for every mode.
example : DashaYearMode.sidereal.boundaryOffsetNano nanoScale = 365256363004 := by decide
example : DashaYearMode.savana360.boundaryOffsetNano nanoScale = 360000000000 := by decide
example : DashaYearMode.tropical.boundaryOffsetNano nanoScale = 365242190000 := by decide
example : DashaYearMode.meanSidereal.boundaryOffsetNano nanoScale = 365256364000 := by decide
example : DashaYearMode.lunar.boundaryOffsetNano nanoScale = 354367070000 := by decide

-- 19-year Tara seed Mahadasha offsets in nano-days, matching the
-- Rust `DashaYearMode` test expectations (Saturn 19 years):
-- savana 6840, tropical 6939.60161, mean sidereal 6939.870916,
-- lunar 6732.97433 days (and nominal profile sidereal 6939.870897076).
example : DashaYearMode.savana360.boundaryOffsetNano (19 * nanoScale) =
    6840000000000 := by decide
example : DashaYearMode.tropical.boundaryOffsetNano (19 * nanoScale) =
    6939601610000 := by decide
example : DashaYearMode.meanSidereal.boundaryOffsetNano (19 * nanoScale) =
    6939870916000 := by decide
example : DashaYearMode.lunar.boundaryOffsetNano (19 * nanoScale) =
    6732974330000 := by decide
example : DashaYearMode.sidereal.boundaryOffsetNano (19 * nanoScale) =
    6939870897076 := by decide

/-! ### Exact rational event-clock fractions -/

/-- Validity condition for a nonnegative integer clock segment:
`start ≤ birth ≤ end`. -/
def eventClockValid (start stop birth : Nat) : Prop :=
  start ≤ birth ∧ birth ≤ stop

/-- `utils.get_fraction` numerator shape on nonnegative clock ticks:
`end - birth` (remaining clock). -/
def eventClockNumerator (_start stop birth : Nat) : Nat :=
  stop - birth

/-- `utils.get_fraction` denominator shape on nonnegative clock ticks:
`end - start` (total segment length). -/
def eventClockDenominator (start stop _birth : Nat) : Nat :=
  stop - start

/-- `utils.get_fraction` shape for nonnegative clocks: remaining
numerator over total length, clamped above at 1 via
`clampFractionNumerator`. The negative-start f64 branch and f64
rounding in Rust's `get_fraction` are not modeled. -/
def eventClockFractionNumerator (start stop birth : Nat) : Nat :=
  clampFractionNumerator (eventClockNumerator start stop birth)
    (eventClockDenominator start stop birth)

/-- Elapsed-clock numerator `birth - start` (complement of the
remaining numerator when the clock is valid). -/
def eventClockElapsedNumerator (start birth : Nat) : Nat :=
  birth - start

/-- A nonempty valid clock segment has positive total length. -/
theorem eventClockDenominator_pos {start stop birth : Nat}
    (h : start < stop) : 0 < eventClockDenominator start stop birth := by
  unfold eventClockDenominator
  omega

/-- Under valid nonnegative clocks (`start ≤ birth ≤ end`), the
remaining numerator `end - birth` is at most the total length
`end - start`. -/
theorem eventClockNumerator_le_denominator {start stop birth : Nat}
    (hstart : start ≤ birth) (hstop : birth ≤ stop) :
    eventClockNumerator start stop birth ≤
      eventClockDenominator start stop birth := by
  unfold eventClockNumerator eventClockDenominator
  omega

/-- Under valid nonnegative clocks the upper clamp is inactive, so the
fraction numerator is exactly `end - birth`. -/
theorem eventClockFractionNumerator_eq_numerator {start stop birth : Nat}
    (hstart : start ≤ birth) (hstop : birth ≤ stop) :
    eventClockFractionNumerator start stop birth =
      eventClockNumerator start stop birth := by
  unfold eventClockFractionNumerator
  have hle := eventClockNumerator_le_denominator hstart hstop
  have hnot : ¬ eventClockNumerator start stop birth >
      eventClockDenominator start stop birth := by omega
  unfold clampFractionNumerator
  rw [ite_eq_right hnot]

/-- The clamped event-clock numerator never exceeds the total clock
length for any nonnegative inputs. -/
theorem eventClockFractionNumerator_le_denominator (start stop birth : Nat) :
    eventClockFractionNumerator start stop birth ≤
      eventClockDenominator start stop birth := by
  unfold eventClockFractionNumerator
  exact clampFractionNumerator_le _ _

/-- Valid-clock version of fraction numerator ≤ denominator (the
rational fraction is ≤ 1). -/
theorem eventClockValid_fraction_le_denominator {start stop birth : Nat}
    (h : eventClockValid start stop birth) :
    eventClockFractionNumerator start stop birth ≤
      eventClockDenominator start stop birth := by
  rw [eventClockFractionNumerator_eq_numerator h.1 h.2]
  exact eventClockNumerator_le_denominator h.1 h.2

/-- Valid-clock remaining and elapsed numerators sum to the total
segment length. -/
theorem eventClock_numerator_add_elapsed {start stop birth : Nat}
    (hstart : start ≤ birth) (hstop : birth ≤ stop) :
    eventClockNumerator start stop birth +
      eventClockElapsedNumerator start birth =
      eventClockDenominator start stop birth := by
  unfold eventClockNumerator eventClockElapsedNumerator eventClockDenominator
  omega

example : eventClockFractionNumerator 100 200 150 = 50 := by decide
example : eventClockFractionNumerator 0 10 4 = 6 := by decide
example : eventClockElapsedNumerator 100 150 = 50 := by decide

/-! ### Exact angular segments for tithi, yoga and karana -/

/-- Exact rational position inside a panchanga division: elapsed and
remaining angle numerators over `spanDen`, with
`elapsedNum + remainingNum = spanDen`. -/
structure AngleSegment where
  elapsedNum : Nat
  remainingNum : Nat
  spanDen : Nat
  deriving DecidableEq, Repr

/-- Position within a division of width `span` at angle offset `angle`:
`elapsed = angle % span`, `remaining = span - elapsed`. -/
def angleSegment (angle span : Nat) : AngleSegment :=
  let e := angle % span
  { elapsedNum := e, remainingNum := span - e, spanDen := span }

/-- The two angle numerators partition the division span. -/
theorem angleSegment_sum (angle span : Nat) (hspan : 0 < span) :
    (angleSegment angle span).elapsedNum +
      (angleSegment angle span).remainingNum = (angleSegment angle span).spanDen := by
  unfold angleSegment
  dsimp only
  have hlt := Nat.mod_lt angle hspan
  omega

/-- Remaining angle numerator never exceeds the division span. -/
theorem angleSegment_remaining_le_den (angle span : Nat) :
    (angleSegment angle span).remainingNum ≤ (angleSegment angle span).spanDen := by
  unfold angleSegment
  dsimp only
  omega

/-- Elapsed angle numerator never exceeds the division span for a
positive-width division. -/
theorem angleSegment_elapsed_le_den (angle span : Nat) (hspan : 0 < span) :
    (angleSegment angle span).elapsedNum ≤ (angleSegment angle span).spanDen := by
  unfold angleSegment
  dsimp only
  have hlt := Nat.mod_lt angle hspan
  omega

/-- Tithi (12° = 12000 milli-degrees) angular segment from the
Moon−Sun elongation. -/
def tithiAngleSegment (sunMilli moonMilli : Nat) : AngleSegment :=
  angleSegment ((moonMilli + 360000 - sunMilli) % 360000) 12000

/-- Yoga angular segment from Sun+Moon. The 27-fold division is kept
exact in milli-degree-scaled 27ths: `(s * 27) % 360000 / 360000`. -/
def yogaAngleSegment (sunMilli moonMilli : Nat) : AngleSegment :=
  angleSegment (((sunMilli + moonMilli) % 360000) * 27) 360000

/-- Karana (6° = 6000 milli-degrees, half-tithi) angular segment. -/
def karanaAngleSegment (sunMilli moonMilli : Nat) : AngleSegment :=
  angleSegment ((moonMilli + 360000 - sunMilli) % 360000) 6000

theorem tithiAngleSegment_sum (sunMilli moonMilli : Nat) :
    (tithiAngleSegment sunMilli moonMilli).elapsedNum +
      (tithiAngleSegment sunMilli moonMilli).remainingNum = 12000 := by
  have h := angleSegment_sum ((moonMilli + 360000 - sunMilli) % 360000) 12000 (by decide)
  simpa [tithiAngleSegment, angleSegment] using h

theorem yogaAngleSegment_sum (sunMilli moonMilli : Nat) :
    (yogaAngleSegment sunMilli moonMilli).elapsedNum +
      (yogaAngleSegment sunMilli moonMilli).remainingNum = 360000 := by
  have h := angleSegment_sum (((sunMilli + moonMilli) % 360000) * 27) 360000 (by decide)
  simpa [yogaAngleSegment, angleSegment] using h

theorem karanaAngleSegment_sum (sunMilli moonMilli : Nat) :
    (karanaAngleSegment sunMilli moonMilli).elapsedNum +
      (karanaAngleSegment sunMilli moonMilli).remainingNum = 6000 := by
  have h := angleSegment_sum ((moonMilli + 360000 - sunMilli) % 360000) 6000 (by decide)
  simpa [karanaAngleSegment, angleSegment] using h

/-- Exact rational clock segment: start, birth and end positions all
scaled by a common positive denominator `scale`. -/
structure ExactClockSegment where
  startScaled : Nat
  birthScaled : Nat
  endScaled : Nat
  scale : Nat
  deriving DecidableEq, Repr

/-- Embed an angle segment in an exact integer clock window of
`spanClock` ticks starting at `startClock`; all positions are scaled
by the angle denominator so the linear interpolation is exact. -/
def angleSegmentClock (seg : AngleSegment) (startClock spanClock : Nat) :
    ExactClockSegment :=
  { startScaled := startClock * seg.spanDen
    birthScaled := startClock * seg.spanDen + seg.elapsedNum * spanClock
    endScaled := (startClock + spanClock) * seg.spanDen
    scale := seg.spanDen }

/-- The embedded clock's total length is `spanClock * spanDen` in
scaled units. -/
theorem angleSegmentClock_denominator (seg : AngleSegment)
    (startClock spanClock : Nat) :
    eventClockDenominator
      (angleSegmentClock seg startClock spanClock).startScaled
      (angleSegmentClock seg startClock spanClock).endScaled
      (angleSegmentClock seg startClock spanClock).birthScaled =
    spanClock * seg.spanDen := by
  unfold eventClockDenominator angleSegmentClock
  dsimp only
  rw [Nat.add_mul]
  omega

/-- The embedded clock has positive total length when both the angle
span and the clock window are positive. -/
theorem angleSegmentClock_denominator_pos (seg : AngleSegment)
    (startClock spanClock : Nat) (hden : 0 < seg.spanDen) (hspanClock : 0 < spanClock) :
    0 < eventClockDenominator
      (angleSegmentClock seg startClock spanClock).startScaled
      (angleSegmentClock seg startClock spanClock).endScaled
      (angleSegmentClock seg startClock spanClock).birthScaled := by
  rw [angleSegmentClock_denominator]
  exact Nat.mul_pos hspanClock hden

/-- The embedded clock's remaining numerator is
`remainingNum * spanClock`. -/
theorem angleSegmentClock_numerator (seg : AngleSegment)
    (startClock spanClock : Nat)
    (hsum : seg.elapsedNum + seg.remainingNum = seg.spanDen) :
    eventClockNumerator
      (angleSegmentClock seg startClock spanClock).startScaled
      (angleSegmentClock seg startClock spanClock).endScaled
      (angleSegmentClock seg startClock spanClock).birthScaled =
    seg.remainingNum * spanClock := by
  unfold eventClockNumerator angleSegmentClock
  dsimp only
  have hel : seg.elapsedNum ≤ seg.spanDen := by omega
  have hR : seg.remainingNum = seg.spanDen - seg.elapsedNum := by omega
  rw [Nat.add_mul, Nat.add_sub_add_left]
  rw [hR]
  rw [Nat.sub_mul]
  rw [Nat.mul_comm seg.spanDen spanClock, Nat.mul_comm seg.elapsedNum spanClock]

/-- Exactness of the angle -> clock embedding: the clamped
`get_fraction` numerator equals `remainingNum * spanClock`, so the
remaining fraction is exactly `remainingNum / spanDen` (the clock
window factor cancels). -/
theorem angleSegmentClock_fraction_eq (seg : AngleSegment)
    (startClock spanClock : Nat)
    (hsum : seg.elapsedNum + seg.remainingNum = seg.spanDen) :
    eventClockFractionNumerator
      (angleSegmentClock seg startClock spanClock).startScaled
      (angleSegmentClock seg startClock spanClock).endScaled
      (angleSegmentClock seg startClock spanClock).birthScaled =
    seg.remainingNum * spanClock := by
  unfold eventClockFractionNumerator
  rw [angleSegmentClock_numerator seg startClock spanClock hsum]
  rw [angleSegmentClock_denominator seg startClock spanClock]
  have hle : seg.remainingNum * spanClock ≤ spanClock * seg.spanDen := by
    have hR : seg.remainingNum ≤ seg.spanDen := by omega
    rw [Nat.mul_comm spanClock seg.spanDen]
    exact Nat.mul_le_mul_right spanClock hR
  have hnot : ¬ seg.remainingNum * spanClock > spanClock * seg.spanDen := by
    omega
  unfold clampFractionNumerator
  rw [ite_eq_right hnot]

-- Ujjain chart (Sun 256890, Moon 306782 milli-degrees):
-- tithi 5 elapsed angle 1892/12000, yoga 16 elapsed 99144/360000,
-- karana 9 elapsed 1892/6000 (matching the seed-lord samples).
example : tithiAngleSegment 256890 306782 =
    { elapsedNum := 1892, remainingNum := 10108, spanDen := 12000 } := by decide
example : yogaAngleSegment 256890 306782 =
    { elapsedNum := 99144, remainingNum := 260856, spanDen := 360000 } := by decide
example : karanaAngleSegment 256890 306782 =
    { elapsedNum := 1892, remainingNum := 4108, spanDen := 6000 } := by decide

/-! ## 17. Pure-integer tables for remaining graha dasha systems

The chart-dependent and f64-driven parts of the remaining graha systems
(stronger-planet seed selection, solcross JD boundaries, speed-dependent
ray/combustion values, sunrise/sunset clocks and emitted f64 durations)
stay outside the model. The fixed integer tables and exact integer
arithmetic below are mirrored directly from:

* `crates/jyotish-dashas/src/lib.rs`: `VIMSOTTARI_YEARS_BY_PLANET_ID`.
* `crates/jyotish-dashas/src/graha.rs`: Tara cycle/years and balance
  fraction (`tara_rows_impl`), Saptharishi token progression
  (`saptharishi_rows_impl`), Panchasvara 28-nakshatra index, svara map,
  order and first-period balance (`panchasvara_rows_impl`).
* `crates/jyotish-dashas/src/graha/bespoke.rs`: Naisargika fixed cycle
  and bhukthi-house list, Karaka `_dd` distance, Kaala lord weights.

Only definitions whose Rust logic is pure table/formula arithmetic are
included; no speculative model of the unmodeled f64 paths is added.
-/

/-- Vimshottari Mahadasha years in milli-years by planet id
0 Sun .. 8 Ketu, mirroring Rust `VIMSOTTARI_YEARS_BY_PLANET_ID =
[6, 10, 7, 17, 16, 20, 19, 18, 7]`. -/
def planetMdYearsMilli (planetId : Nat) : Nat :=
  match planetId % 9 with
  | 0 => 6000
  | 1 => 10000
  | 2 => 7000
  | 3 => 17000
  | 4 => 16000
  | 5 => 20000
  | 6 => 19000
  | 7 => 18000
  | _ => 7000

theorem planetMdYearsMilli_le_20000 (planetId : Nat) :
    planetMdYearsMilli planetId <= 20000 := by
  have h : planetId % 9 = 0 ∨ planetId % 9 = 1 ∨ planetId % 9 = 2 ∨
      planetId % 9 = 3 ∨ planetId % 9 = 4 ∨ planetId % 9 = 5 ∨
      planetId % 9 = 6 ∨ planetId % 9 = 7 ∨ planetId % 9 = 8 := by
    omega
  unfold planetMdYearsMilli
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h]

theorem planetMdYearsMilli_sum :
    planetMdYearsMilli 0 + planetMdYearsMilli 1 + planetMdYearsMilli 2 +
      planetMdYearsMilli 3 + planetMdYearsMilli 4 + planetMdYearsMilli 5 +
      planetMdYearsMilli 6 + planetMdYearsMilli 7 + planetMdYearsMilli 8 =
        120000 := by
  decide

/-! ### Tara cycle, seed rotation and seed balance -/

/-- Tara lord at cycle index `i`, mirroring the default Sanjay Rath
order `[5, 1, 8, 6, 4, 3, 7, 2, 0]` (Venus, Moon, Ketu, Saturn,
Jupiter, Mercury, Rahu, Mars, Sun). -/
def taraCycleAt (i : Nat) : Nat :=
  match i % 9 with
  | 0 => 5
  | 1 => 1
  | 2 => 8
  | 3 => 6
  | 4 => 4
  | 5 => 3
  | 6 => 7
  | 7 => 2
  | _ => 0

theorem taraCycleAt_lt_9 (i : Nat) : taraCycleAt i < 9 := by
  unfold taraCycleAt
  split <;> omega

/-- Position of a planet id in the Tara cycle; inverse of
`taraCycleAt` on residues mod 9. -/
def taraCyclePos (planetId : Nat) : Nat :=
  match planetId % 9 with
  | 0 => 8
  | 1 => 1
  | 2 => 7
  | 3 => 5
  | 4 => 4
  | 5 => 0
  | 6 => 3
  | 7 => 6
  | _ => 2

theorem taraCyclePos_lt_9 (planetId : Nat) : taraCyclePos planetId < 9 := by
  unfold taraCyclePos
  split <;> omega

theorem taraCycleAt_taraCyclePos (planetId : Nat) :
    taraCycleAt (taraCyclePos planetId) = planetId % 9 := by
  have h : planetId % 9 = 0 ∨ planetId % 9 = 1 ∨ planetId % 9 = 2 ∨
      planetId % 9 = 3 ∨ planetId % 9 = 4 ∨ planetId % 9 = 5 ∨
      planetId % 9 = 6 ∨ planetId % 9 = 7 ∨ planetId % 9 = 8 := by
    omega
  rcases h with h | h | h | h | h | h | h | h | h <;>
    simp [taraCycleAt, taraCyclePos, h]

theorem taraCyclePos_taraCycleAt (i : Nat) :
    taraCyclePos (taraCycleAt i) = i % 9 := by
  have h : i % 9 = 0 ∨ i % 9 = 1 ∨ i % 9 = 2 ∨ i % 9 = 3 ∨
      i % 9 = 4 ∨ i % 9 = 5 ∨ i % 9 = 6 ∨ i % 9 = 7 ∨ i % 9 = 8 := by
    omega
  rcases h with h | h | h | h | h | h | h | h | h <;>
    simp [taraCycleAt, taraCyclePos, h]

/-- Tara lord at step `i` from a seed planet id (cycle rotated from the
seed lord). -/
def taraLordAt (seedPlanetId i : Nat) : Nat :=
  taraCycleAt (taraCyclePos seedPlanetId + i)

theorem taraLordAt_lt_9 (seedPlanetId i : Nat) :
    taraLordAt seedPlanetId i < 9 :=
  taraCycleAt_lt_9 _

/-- Tara Mahadasha years in milli-years at step `i`: Vimshottari years
of the rotated Tara lord (`years_table` in Rust `tara_rows_impl`). -/
def taraMdYearsMilli (seedPlanetId i : Nat) : Nat :=
  planetMdYearsMilli (taraLordAt seedPlanetId i)

theorem taraMdYearsMilli_le_20000 (seedPlanetId i : Nat) :
    taraMdYearsMilli seedPlanetId i <= 20000 :=
  planetMdYearsMilli_le_20000 _

/-- Floored Tara seed balance in milli-years: remaining fraction of the
Moon's nakshatra (`remainingMilli * 27 / 360000`) times the seed
planet's Vimshottari period. Mirrors the `moon_nak` seed fraction in
`tara_rows_impl` using the same exact scaling as `balanceMilliYears`. -/
def taraBalanceMilliYears (seedPlanetId moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) * planetMdYearsMilli seedPlanetId) / 360000

theorem taraBalanceMilliYears_le {seedPlanetId moonMilli : Nat}
    (hm : moonMilli < 360000) :
    taraBalanceMilliYears seedPlanetId moonMilli <=
      planetMdYearsMilli seedPlanetId := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) * planetMdYearsMilli seedPlanetId <=
      360000 * planetMdYearsMilli seedPlanetId :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold taraBalanceMilliYears
  omega

/-! ### Saptharishi token progression -/

/-- Saptharishi nakshatra token at step `i` from seed nakshatra `seed`:
the Rust progression `(seed + 27 - i) % 27` (as a total euclidean
form for arbitrary `i`, agreeing for `i = 0..9`). Tokens are 0..26,
not planet ids. -/
def saptharishiToken (seed i : Nat) : Nat :=
  (seed % 27 + 27 - i % 27) % 27

theorem saptharishiToken_lt_27 (seed i : Nat) : saptharishiToken seed i < 27 := by
  unfold saptharishiToken
  exact Nat.mod_lt _ (by decide)

theorem saptharishiToken_zero (seed : Nat) :
    saptharishiToken seed 0 = seed % 27 := by
  unfold saptharishiToken
  omega

/-- Saptharishi seed nakshatra index from the lagna longitude in
milli-degrees (`lagna_lon_required` is normalized to the circle). -/
def saptharishiSeedNak (lagnaMilli : Nat) : Nat :=
  nakIdx (lagnaMilli % 360000)

theorem saptharishiSeedNak_lt_27 (lagnaMilli : Nat) :
    saptharishiSeedNak lagnaMilli < 27 :=
  nakIdx_lt (Nat.mod_lt _ (by decide))

/-- Saptharishi Mahadasha duration: 10 years each (10000 milli-years). -/
def saptharishiMdYearsMilli : Nat := 10000

theorem saptharishiMdYearsMilli_pos : 0 < saptharishiMdYearsMilli := by decide

/-! ### Panchasvara 28-nakshatra svara order and first-period balance -/

/-- 0..27 nakshatra index (including Abhijit) from the Moon longitude
in milli-degrees: `floor(moon * 28 / 360)` in exact integer floor
arithmetic. -/
def panchasvaraIdx28 (moonMilli : Nat) : Nat :=
  ((moonMilli % 360000) * 28) / 360000

theorem panchasvaraIdx28_lt_28 (moonMilli : Nat) : panchasvaraIdx28 moonMilli < 28 := by
  unfold panchasvaraIdx28
  rw [Nat.div_lt_iff_lt_mul (by decide : 0 < 360000)]
  have h := Nat.mod_lt moonMilli (by decide : 0 < 360000)
  have hm := Nat.mul_lt_mul_of_pos_right h (by decide : 0 < 28)
  omega

/-- Panchasvara svara id 0..4 for 28-nakshatra index, mirroring
`panchasvara_svara_id` in Rust `graha.rs`. -/
def panchasvaraSvarId (idx28 : Nat) : Nat :=
  match idx28 with
  | 0 | 2 | 4 | 7 | 9 | 11 | 13 | 15 => 0
  | 1 | 3 | 5 | 8 | 10 | 12 | 14 | 16 => 1
  | 17 | 18 | 19 | 20 | 21 | 22 | 23 => 2
  | 24 | 25 | 26 | 27 => 3
  | _ => 4

theorem panchasvaraSvarId_lt_5 (idx28 : Nat) : panchasvaraSvarId idx28 < 5 := by
  unfold panchasvaraSvarId
  split <;> omega

/-- Starting svara at birth from Moon longitude. -/
def panchasvaraStartSvara (moonMilli : Nat) : Nat :=
  panchasvaraSvarId (panchasvaraIdx28 moonMilli)

theorem panchasvaraStartSvara_lt_5 (moonMilli : Nat) :
    panchasvaraStartSvara moonMilli < 5 :=
  panchasvaraSvarId_lt_5 _

/-- Panchasvara cyclic svara order starting at `startSvara`, step `i`. -/
def panchasvaraOrderSvara (startSvara i : Nat) : Nat :=
  (startSvara + i) % 5

theorem panchasvaraOrderSvara_lt_5 (startSvara i : Nat) :
    panchasvaraOrderSvara startSvara i < 5 := by
  unfold panchasvaraOrderSvara
  omega

/-- Remaining 28-nakshatra fraction numerator over 360000:
`360000 - (moon * 28 % 360000)`, mirroring
`balance_factor = 1 - (nak_val - nak_index)` in Rust
`panchasvara_rows_impl`. -/
def panchasvaraRemainingNum (moonMilli : Nat) : Nat :=
  360000 - ((moonMilli % 360000) * 28) % 360000

theorem panchasvaraRemainingNum_le (moonMilli : Nat) :
    panchasvaraRemainingNum moonMilli <= 360000 := by
  unfold panchasvaraRemainingNum
  omega

/-- First Panchasvara 12-year Mahadasha balance in floored milli-years:
`12 * remainingNum / 360000` years scaled by 1000. -/
def panchasvaraBalanceMilliYears (moonMilli : Nat) : Nat :=
  (panchasvaraRemainingNum moonMilli * 12000) / 360000

theorem panchasvaraBalanceMilliYears_le (moonMilli : Nat) :
    panchasvaraBalanceMilliYears moonMilli <= 12000 := by
  unfold panchasvaraBalanceMilliYears
  have h := panchasvaraRemainingNum_le moonMilli
  have hm := Nat.mul_le_mul_right 12000 h
  omega

/-! ### Naisargika fixed cycle, Karaka distance and Kaala weights -/

/-- Naisargika Mahadasha lord token at cycle index `i` (`i mod 8`):
`[1, 2, 3, 5, 4, 0, 6, 9]` where 9 is the lagna token `'L'`. -/
def naisargikaCycleToken (i : Nat) : Nat :=
  match i % 8 with
  | 0 => 1
  | 1 => 2
  | 2 => 3
  | 3 => 5
  | 4 => 4
  | 5 => 0
  | 6 => 6
  | _ => 9

theorem naisargikaCycleToken_lt_10 (i : Nat) : naisargikaCycleToken i < 10 := by
  unfold naisargikaCycleToken
  split <;> omega

/-- Naisargika cycle years in milli-years: `[1, 2, 9, 20, 18, 20, 50, 12]`. -/
def naisargikaCycleYearsMilli (i : Nat) : Nat :=
  match i % 8 with
  | 0 => 1000
  | 1 => 2000
  | 2 => 9000
  | 3 => 20000
  | 4 => 18000
  | 5 => 20000
  | 6 => 50000
  | _ => 12000

theorem naisargikaCycleYearsMilli_pos (i : Nat) :
    0 < naisargikaCycleYearsMilli i := by
  unfold naisargikaCycleYearsMilli
  split <;> omega

theorem naisargikaCycleYearsMilli_sum :
    naisargikaCycleYearsMilli 0 + naisargikaCycleYearsMilli 1 +
      naisargikaCycleYearsMilli 2 + naisargikaCycleYearsMilli 3 +
      naisargikaCycleYearsMilli 4 + naisargikaCycleYearsMilli 5 +
      naisargikaCycleYearsMilli 6 + naisargikaCycleYearsMilli 7 =
        132000 := by
  decide

/-- Naisargika bhukthi-house order `[0,3,6,9,1,4,7,10,2,5,8,11]` relative
to the parent's sign. -/
def naisargikaBhukthiHouse (i : Nat) : Nat :=
  match i % 12 with
  | 0 => 0
  | 1 => 3
  | 2 => 6
  | 3 => 9
  | 4 => 1
  | 5 => 4
  | 6 => 7
  | 7 => 10
  | 8 => 2
  | 9 => 5
  | 10 => 8
  | _ => 11

theorem naisargikaBhukthiHouse_lt_12 (i : Nat) :
    naisargikaBhukthiHouse i < 12 := by
  unfold naisargikaBhukthiHouse
  split <;> omega

/-- Karaka Mahadasha years before proportional reduction:
`(planetSign + 12 - lagnaSign) % 12` (Rust `karaka_rows` `_dd`). -/
def karakaDd (planetSign lagnaSign : Nat) : Nat :=
  ((planetSign % 12) + 12 - lagnaSign % 12) % 12

theorem karakaDd_lt_12 (planetSign lagnaSign : Nat) :
    karakaDd planetSign lagnaSign < 12 := by
  unfold karakaDd
  exact Nat.mod_lt _ (by decide)

/-- Eight-karaka Parashari names in karaka order, mirroring
`CHARA_KARAKA_NAMES` in Rust `graha/bespoke.rs`. -/
def charaKarakaNames : List String :=
  ["atma_karaka", "amatya_karaka", "bhratri_karaka", "maitri_karaka",
    "pitri_karaka", "putra_karaka", "jnaati_karaka", "data_karaka"]

theorem charaKarakaNames_length : charaKarakaNames.length = 8 := by decide

/-- Kaala lord weight `p + 1` for planet index `p = 0..8`, whose nine
weights sum to 45 (`kaala_rows` first/second cycle split). Only the
weight table is formalized; the sunrise/sunset f64 fraction path is not. -/
def kaalaWeight (p : Nat) : Nat :=
  p % 9 + 1

theorem kaalaWeight_pos (p : Nat) : 0 < kaalaWeight p := by
  unfold kaalaWeight
  omega

theorem kaalaWeight_le_9 (p : Nat) : kaalaWeight p <= 9 := by
  unfold kaalaWeight
  have h := Nat.mod_lt p (by decide : 0 < 9)
  omega

theorem kaalaWeight_sum :
    kaalaWeight 0 + kaalaWeight 1 + kaalaWeight 2 + kaalaWeight 3 +
      kaalaWeight 4 + kaalaWeight 5 + kaalaWeight 6 + kaalaWeight 7 +
      kaalaWeight 8 = 45 := by
  decide

-- Pure-table examples: Delhi stub Tara seed is Saturn (6), first MD
-- Saturn 19 years then Jupiter 16; Saptharishi lagna nak 26 descends;
-- Panchasvara Ujjain Moon 306782 gives idx 23, svara 2, balance 1670;
-- Naisargika fixed cycle and Karaka/Kaala table samples.
example : taraLordAt 6 0 = 6 := by decide
example : taraMdYearsMilli 6 0 = 19000 := by decide
example : taraMdYearsMilli 6 1 = 16000 := by decide
example : saptharishiToken 26 0 = 26 := by decide
example : saptharishiToken 26 1 = 25 := by decide
example : panchasvaraIdx28 306782 = 23 := by decide
example : panchasvaraStartSvara 306782 = 2 := by decide
example : panchasvaraOrderSvara 2 3 = 0 := by decide
example : panchasvaraBalanceMilliYears 306782 = 1670 := by decide
example : naisargikaCycleToken 7 = 9 := by decide
example : naisargikaCycleYearsMilli 6 = 50000 := by decide
example : naisargikaBhukthiHouse 11 = 11 := by decide
example : karakaDd 6 11 = 7 := by decide
example : kaalaWeight 8 = 9 := by decide

-- ============================================================================
-- Round 18: Generalized rotated balances, nominal depth recursion, extra
-- pure-integer bespoke tables
-- ============================================================================

/-! ## 18. Generalized rotated balance fractions and pure recursion tables -/

/-! ### 18.1 Generalised Ashtottari and Shastihayani rotated balances

Round 8 formalized the rotated *lord positions* for Ashtottari and
Shastihayani (`*LordPosSeed`), but left their rotated-frame balance
fractions unmodeled (LEAN-VERIFICATION section 4 item 6). This section
fills that gap directly from PyJHora:

* Ashtottari (`graha/ashtottari.py`): `_get_dhasa_dict(seedStar)` rotates
  the label ranges in mod-28 arithmetic; `ashtottari_adhipathi` tests the
  cyclic interval, then `ashtottari_dasha_start_date` computes
  `start_deg = (start_nak - 1) * one_star`, optionally adds 360 to the
  Moon longitude for the wrap segment, and sets
  `span_stars = count_stars(start_nak, end_nak, direction=1, total=27)`
  with `count_stars(a,b) = ((27 + b - a) % 27) + 1`.  The `%28` labels can
  contain the phantom label 0, which is skipped by the mod-27 count; this
  is the documented "count-based fraction under the `%28` labelling
  quirk".  In exact milli-degree scaled-by-27 integer arithmetic, the
  segment spans `start_nak`..`start_nak + count - 1` star-widths, so the
  remaining scaled numerator is
  `floor((start + count - 1) * 360000 / 27) - linearMoon`, giving a
  floored milli-year balance with the usual boundary floor class.
* Shastihayani (`graha/shastihayani.py`): `_dhasa_start` always uses the
  within-nakshatra fraction `rem / one_star`; only the seed lord comes
  from the rotated `%28` block map.  Its rotated balance therefore reuses
  the existing `remainingMilli` scaling with the rotated lord position.

For Ashtottari we prove the scaled segment containment
`remaining * 27 <= count * 360000` for every valid rotated seed 1..27
using a decidable 27x27 label-interval check (the continuous milli-degree
inequality then follows by `omega`), and derive the balance bound
`<= period`.  For Shastihayani the bound follows immediately from the
existing within-nakshatra bound.  Default-seed agreement theorems connect
the rotated defs back to the round-4/5 default balances on the
nakshatra domain. -/

/-- Ashtottari's rotated segment star count under Python's `%28` label
ranges: `count_stars(start, end, total=27) = (end + 27 - start) % 27 + 1`.
The subtraction is truncated-safe because `start = ashtottariSegStart28`
is at most 27 and `end = ashtottariSegEnd28` is nonnegative. -/
def ashtottariRotSegCount (seedStar lordPos : Nat) : Nat :=
  (ashtottariSegEnd28 seedStar lordPos + 27 -
    ashtottariSegStart28 seedStar lordPos) % 27 + 1

theorem ashtottariRotSegCount_pos (seedStar lordPos : Nat) :
    0 < ashtottariRotSegCount seedStar lordPos := by
  unfold ashtottariRotSegCount
  omega

theorem ashtottariRotSegCount_le_27 (seedStar lordPos : Nat) :
    ashtottariRotSegCount seedStar lordPos <= 27 := by
  unfold ashtottariRotSegCount
  have h := Nat.mod_lt
    (ashtottariSegEnd28 seedStar lordPos + 27 -
      ashtottariSegStart28 seedStar lordPos) (by decide : 0 < 27)
  omega

/-- Rotated Ashtottari segment end index in star-width units:
`start + count - 1` (0-based index of the end boundary on the
unwrapped star line).  The `+ (count - 1)` form is truncated-safe since
the count is positive. -/
def ashtottariRotEndIdx (seedStar lordPos : Nat) : Nat :=
  ashtottariSegStart28 seedStar lordPos +
    (ashtottariRotSegCount seedStar lordPos - 1)

theorem ashtottariRotEndIdx_eq (seedStar lordPos : Nat) :
    ashtottariRotEndIdx seedStar lordPos =
      ashtottariSegStart28 seedStar lordPos +
        ashtottariRotSegCount seedStar lordPos - 1 := by
  unfold ashtottariRotEndIdx
  have h := ashtottariRotSegCount_pos seedStar lordPos
  omega

/-- Floored end boundary of a rotated Ashtottari segment in
milli-degrees, matching `start_deg + span_stars * one_star` ending at
the next star boundary. -/
def ashtottariRotEndMilli (seedStar lordPos : Nat) : Nat :=
  (ashtottariRotEndIdx seedStar lordPos * 360000) / 27

/-- Moon longitude in rotated-segment linear coordinates.  Mirrors
`ashtottari_dasha_start_date`'s
`if end_nak < start_nak and pl < start_deg: pl += 360`, expressed
exactly in scaled-by-27 milli-degrees:
`moonMilli * 27 + 360000 < start_nak * 360000` is equivalent to
`moonMilli < (start_nak - 1) * (360000 / 27)`. -/
def ashtottariRotMoonLinearAt (seedStar lordPos moonMilli : Nat) : Nat :=
  if ashtottariSegEnd28 seedStar lordPos <
        ashtottariSegStart28 seedStar lordPos ∧
      moonMilli * 27 + 360000 <
        ashtottariSegStart28 seedStar lordPos * 360000 then
    moonMilli + 360000
  else
    moonMilli

/-- Moon longitude in linear coordinates for its rotated Ashtottari
segment. -/
def ashtottariRotMoonLinear (seedStar moonMilli : Nat) : Nat :=
  ashtottariRotMoonLinearAt seedStar
    (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) moonMilli

/-- Remaining milli-degrees in the Moon's rotated Ashtottari segment
(floored end boundary minus linear Moon longitude). -/
def ashtottariRotRemainingMilli (seedStar moonMilli : Nat) : Nat :=
  ashtottariRotEndMilli seedStar
      (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) -
    ashtottariRotMoonLinear seedStar moonMilli

/-- Rotated Ashtottari seed balance in floored milli-years:
remaining segment fraction times the rotated lord period. -/
def ashtottariBalanceMilliYearsSeed (seedStar moonMilli : Nat) : Nat :=
  let pos := ashtottariLordPosSeed seedStar (nakIdx moonMilli)
  ((ashtottariRotRemainingMilli seedStar moonMilli * 27) *
      ashtottariMdYearsMilli pos) /
    (ashtottariRotSegCount seedStar pos * 360000)

/-- The unwrapped birth-star label relative to a rotated segment start:
label `label` is shifted by one full 27-star cycle when the segment
wraps past label 0 and `label < start`.  This is the integer labelling
whose contiguous block `start .. start + count - 1` the scaled linear
Moon coordinate occupies. -/
def ashtottariRotUnwrappedLabel (seedStar label : Nat) : Nat :=
  let pos := ashtottariLordPosSeed seedStar (label - 1)
  let sb := ashtottariSegStart28 seedStar pos
  let se := ashtottariSegEnd28 seedStar pos
  if se < sb ∧ label < sb then label + 27 else label

/-- Finite label-interval check used to prove rotated segment
containment for all valid seeds 1..27 and labels 1..27. -/
def ashtottariRotLabelOk (seedStar label : Nat) : Bool :=
  let pos := ashtottariLordPosSeed seedStar (label - 1)
  let sb := ashtottariSegStart28 seedStar pos
  let c := ashtottariRotSegCount seedStar pos
  let u := ashtottariRotUnwrappedLabel seedStar label
  decide (sb <= u ∧ u <= sb + c - 1)

/-- Exhaustive 27x27 check of the rotated Ashtottari label containment:
every valid seed-star (1..27) and birth-star label (1..27) unwraps into
its selected segment's contiguous label block `start .. start+count-1`. -/
theorem ashtottariRotLabelOk_all :
    (List.range 27).all (fun s0 =>
      (List.range 27).all (fun l0 =>
        ashtottariRotLabelOk (s0 + 1) (l0 + 1))) = true := by
  decide

theorem ashtottariRotLabelOk_true {seedStar label : Nat}
    (hs1 : 1 <= seedStar) (hs2 : seedStar <= 27)
    (hl1 : 1 <= label) (hl2 : label <= 27) :
    ashtottariRotLabelOk seedStar label = true := by
  have hall := ashtottariRotLabelOk_all
  rw [List.all_eq_true] at hall
  have hs_mem : seedStar - 1 ∈ List.range 27 := by
    rw [List.mem_range]; omega
  have h1 := hall (seedStar - 1) hs_mem
  rw [List.all_eq_true] at h1
  have hl_mem : label - 1 ∈ List.range 27 := by
    rw [List.mem_range]; omega
  have h2 := h1 (label - 1) hl_mem
  have hs_eq : seedStar - 1 + 1 = seedStar := by omega
  have hl_eq : label - 1 + 1 = label := by omega
  simpa [hs_eq, hl_eq] using h2

/-- Lower shifted-label arithmetic: adding one full 27-star cycle to
the Moon coordinate preserves the scaled label lower bound. -/
theorem ashtottariScaled_shift_lower (label moonMilli : Nat)
    (hlabel : 1 <= label)
    (hlo : (label - 1) * 360000 <= moonMilli * 27) :
    (label + 27 - 1) * 360000 <=
      (moonMilli + 360000) * 27 := by
  have hlab : label + 27 - 1 = (label - 1) + 27 := by omega
  rw [hlab, Nat.add_mul, Nat.add_mul]
  have hmul : 27 * 360000 = 360000 * 27 := Nat.mul_comm _ _
  rw [hmul]
  exact Nat.add_le_add_right hlo (360000 * 27)

/-- Upper shifted-label arithmetic for the wrapped Ashtottari segment. -/
theorem ashtottariScaled_shift_upper (label moonMilli : Nat)
    (hhi : moonMilli * 27 < label * 360000) :
    (moonMilli + 360000) * 27 <
      (label + 27) * 360000 := by
  rw [Nat.add_mul, Nat.add_mul]
  have hmul : 360000 * 27 = 27 * 360000 := Nat.mul_comm _ _
  rw [hmul]
  exact Nat.add_lt_add_right hhi (27 * 360000)

/-- Key scaled-containment theorem for rotated Ashtottari: the Moon's
linear scaled-by-27 coordinate lies in the selected segment's label
block.  The lower bound is written as `sb * 360000 <= lin * 27 +
360000`, which remains valid when the wrapped start label is 0 (where
the Python degree start is one star-width below zero). -/
theorem ashtottariRot_scaled_bounds {seedStar moonMilli : Nat}
    (hs1 : 1 <= seedStar) (hs2 : seedStar <= 27)
    (hm : moonMilli < 360000) :
    let pos := ashtottariLordPosSeed seedStar (nakIdx moonMilli)
    let sb := ashtottariSegStart28 seedStar pos
    let c := ashtottariRotSegCount seedStar pos
    let lin := ashtottariRotMoonLinear seedStar moonMilli
    sb * 360000 <= lin * 27 + 360000 ∧
      lin * 27 < (sb + c - 1) * 360000 := by
  dsimp only
  let pos := ashtottariLordPosSeed seedStar (nakIdx moonMilli)
  let sb := ashtottariSegStart28 seedStar pos
  let se := ashtottariSegEnd28 seedStar pos
  let c := ashtottariRotSegCount seedStar pos
  let label := nakIdx moonMilli + 1
  have hklt : nakIdx moonMilli < 27 := nakIdx_lt hm
  have hlabel1 : 1 <= label := by omega
  have hlabel2 : label <= 27 := by omega
  -- Division bounds for the scaled Moon coordinate.
  have hnd : nakIdx moonMilli = (moonMilli * 27) / 360000 := by
    have h := nakIdx_eq_direct moonMilli
    unfold nakIdxDirect at h
    exact h
  have hXlo : (label - 1) * 360000 <= moonMilli * 27 := by
    have h := Nat.div_add_mod (moonMilli * 27) 360000
    have hmod := Nat.mod_lt (moonMilli * 27) (by decide : 0 < 360000)
    omega
  have hXhi : moonMilli * 27 < label * 360000 := by
    have h := Nat.div_add_mod (moonMilli * 27) 360000
    have hmod := Nat.mod_lt (moonMilli * 27) (by decide : 0 < 360000)
    omega
  -- The selected segment's unwrapped label block contains this label.
  have hok := ashtottariRotLabelOk_true hs1 hs2 hlabel1 hlabel2
  have hblock : sb <= ashtottariRotUnwrappedLabel seedStar label ∧
      ashtottariRotUnwrappedLabel seedStar label <= sb + c - 1 := by
    unfold ashtottariRotLabelOk at hok
    exact of_decide_eq_true hok
  have hu_def : ashtottariRotUnwrappedLabel seedStar label =
      if se < sb ∧ label < sb then label + 27 else label := by
    unfold ashtottariRotUnwrappedLabel
    have hsub : label - 1 = nakIdx moonMilli := by omega
    simp [pos, sb, se, hsub]
  -- The scaled wrap test is equivalent to the label comparison.
  have hcond : (se < sb ∧ moonMilli * 27 + 360000 < sb * 360000) ↔
      (se < sb ∧ label < sb) := by
    constructor
    · rintro ⟨hwrap, hlt⟩
      refine ⟨hwrap, ?_⟩
      have hXlb : label * 360000 <= moonMilli * 27 + 360000 := by
        have hstep : (label - 1) * 360000 + 360000 = label * 360000 := by
          have h := Nat.add_mul (label - 1) 1 360000
          rw [Nat.one_mul] at h
          rw [← h, Nat.sub_add_cancel hlabel1]
        rw [← hstep]
        exact Nat.add_le_add_right hXlo 360000
      have hchain : label * 360000 < sb * 360000 :=
        Nat.lt_of_le_of_lt hXlb hlt
      by_cases hls : label < sb
      · exact hls
      · have hle : sb <= label := by omega
        have hm := Nat.mul_le_mul_right 360000 hle
        omega
    · rintro ⟨hwrap, hlt⟩
      refine ⟨hwrap, ?_⟩
      have hstep : (label + 1) * 360000 = label * 360000 + 360000 := by
        rw [Nat.add_mul, Nat.one_mul]
      have hXub : moonMilli * 27 + 360000 < (label + 1) * 360000 := by
        rw [hstep]
        exact Nat.add_lt_add_right hXhi 360000
      have hlsb : label + 1 <= sb := by omega
      exact Nat.lt_of_lt_of_le hXub (Nat.mul_le_mul_right 360000 hlsb)
  have hlin : ashtottariRotMoonLinear seedStar moonMilli =
      if se < sb ∧ label < sb then moonMilli + 360000 else moonMilli := by
    unfold ashtottariRotMoonLinear ashtottariRotMoonLinearAt
    simp [pos, sb, se, hcond]
  -- Establish scaled linear coordinate interval for the unwrapped label.
  have hlin_lo : (ashtottariRotUnwrappedLabel seedStar label - 1) * 360000 <=
      ashtottariRotMoonLinear seedStar moonMilli * 27 := by
    rw [hu_def, hlin]
    by_cases hc : se < sb ∧ label < sb
    · simp [hc]
      exact ashtottariScaled_shift_lower label moonMilli hlabel1 hXlo
    · simp [hc]
      exact hXlo
  have hlin_hi : ashtottariRotMoonLinear seedStar moonMilli * 27 <
      ashtottariRotUnwrappedLabel seedStar label * 360000 := by
    rw [hu_def, hlin]
    by_cases hc : se < sb ∧ label < sb
    · simp [hc]
      exact ashtottariScaled_shift_upper label moonMilli hXhi
    · simp [hc]
      exact hXhi
  have hu_ge : sb <= ashtottariRotUnwrappedLabel seedStar label := hblock.1
  have hu_le : ashtottariRotUnwrappedLabel seedStar label <= sb + c - 1 :=
    hblock.2
  have hu_pos : 1 <= ashtottariRotUnwrappedLabel seedStar label := by
    rw [hu_def]
    by_cases hc : se < sb ∧ label < sb <;> simp [hc] <;> omega
  constructor
  · -- sb*360000 <= lin*27 + 360000
    have hua : sb * 360000 <=
        ashtottariRotUnwrappedLabel seedStar label * 360000 :=
      Nat.mul_le_mul_right 360000 hu_ge
    have hstep : (ashtottariRotUnwrappedLabel seedStar label - 1) *
          360000 + 360000 =
        ashtottariRotUnwrappedLabel seedStar label * 360000 := by
      have h := Nat.add_mul
        (ashtottariRotUnwrappedLabel seedStar label - 1) 1 360000
      rw [Nat.one_mul] at h
      rw [← h, Nat.sub_add_cancel hu_pos]
    have hmono := Nat.add_le_add_right hlin_lo 360000
    rw [hstep] at hmono
    exact Nat.le_trans hua hmono
  · -- lin*27 < (sb+c-1)*360000
    exact Nat.lt_of_lt_of_le hlin_hi (Nat.mul_le_mul_right 360000 hu_le)

/-- Pure arithmetic step from rotated segment containment to the
remaining-fraction bound. -/
theorem ashtottariRot_remaining_arith {sb c lin endMilli : Nat}
    (hc : 1 <= c)
    (hlo : sb * 360000 <= lin * 27 + 360000)
    (_hup : lin * 27 < (sb + c - 1) * 360000)
    (hend : endMilli = ((sb + (c - 1)) * 360000) / 27) :
    (endMilli - lin) * 27 <= c * 360000 := by
  have hidx : sb + c - 1 = sb + (c - 1) := by omega
  have hdiv : endMilli * 27 <= (sb + c - 1) * 360000 := by
    rw [hend, hidx]
    have h := Nat.mul_div_le ((sb + (c - 1)) * 360000) 27
    rw [Nat.mul_comm 27] at h
    exact h
  have hscaled : (sb + c - 1) * 360000 <= lin * 27 + c * 360000 := by
    rw [hidx]
    have h1 := Nat.add_le_add_right hlo ((c - 1) * 360000)
    have h2 : (sb + (c - 1)) * 360000 =
        sb * 360000 + (c - 1) * 360000 := Nat.add_mul _ _ _
    have h3 : lin * 27 + 360000 + (c - 1) * 360000 =
        lin * 27 + c * 360000 := by omega
    rw [h2, ← h3]
    exact h1
  by_cases hle : lin <= endMilli
  · have hEq : (endMilli - lin) * 27 + lin * 27 = endMilli * 27 := by
      rw [← Nat.add_mul, Nat.sub_add_cancel hle]
    omega
  · have hzero : endMilli - lin = 0 := by
      have hlt : endMilli < lin := by omega
      exact Nat.sub_eq_zero_of_le (Nat.le_of_lt hlt)
    rw [hzero]
    omega

/-- Rotated Ashtottari segment containment in scaled form:
`remaining * 27 <= count * 360000`. -/
theorem ashtottariRotRemaining_bound {seedStar moonMilli : Nat}
    (hs1 : 1 <= seedStar) (hs2 : seedStar <= 27)
    (hm : moonMilli < 360000) :
    ashtottariRotRemainingMilli seedStar moonMilli * 27 <=
      ashtottariRotSegCount seedStar
          (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) * 360000 := by
  let pos := ashtottariLordPosSeed seedStar (nakIdx moonMilli)
  have hs := ashtottariRot_scaled_bounds hs1 hs2 hm
  dsimp only at hs
  have hc := ashtottariRotSegCount_pos seedStar pos
  have hend : ashtottariRotEndMilli seedStar pos =
      ((ashtottariSegStart28 seedStar pos +
        (ashtottariRotSegCount seedStar pos - 1)) * 360000) / 27 := rfl
  have harith := ashtottariRot_remaining_arith
    (sb := ashtottariSegStart28 seedStar pos)
    (c := ashtottariRotSegCount seedStar pos)
    (lin := ashtottariRotMoonLinear seedStar moonMilli)
    (endMilli := ashtottariRotEndMilli seedStar pos)
    hc hs.1 hs.2 hend
  unfold ashtottariRotRemainingMilli
  exact harith

/-- The rotated Ashtottari balance never exceeds the rotated lord's
period, for every valid seed star 1..27 and longitude inside the
circle. -/
theorem ashtottariBalanceMilliYearsSeed_le {seedStar moonMilli : Nat}
    (hs1 : 1 <= seedStar) (hs2 : seedStar <= 27)
    (hm : moonMilli < 360000) :
    ashtottariBalanceMilliYearsSeed seedStar moonMilli <=
      ashtottariMdYearsMilli
        (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) := by
  have hrem := ashtottariRotRemaining_bound hs1 hs2 hm
  have hmul : (ashtottariRotRemainingMilli seedStar moonMilli * 27) *
        ashtottariMdYearsMilli
          (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) <=
      (ashtottariRotSegCount seedStar
          (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) * 360000) *
        ashtottariMdYearsMilli
          (ashtottariLordPosSeed seedStar (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold ashtottariBalanceMilliYearsSeed
  exact Nat.div_le_of_le_mul hmul

theorem ashtottariBalanceMilliYearsSeed_nonneg
    (seedStar moonMilli : Nat) :
    0 <= ashtottariBalanceMilliYearsSeed seedStar moonMilli :=
  Nat.zero_le _

/-- Default-seed (6) rotated Ashtottari segment count agrees with the
round-4 default segment count for every cycle position. -/
theorem ashtottariRotSegCount_default_seed (p : Nat) :
    ashtottariRotSegCount 6 p = ashtottariSegCount p := by
  have h : p % 8 = 0 ∨ p % 8 = 1 ∨ p % 8 = 2 ∨ p % 8 = 3 ∨
      p % 8 = 4 ∨ p % 8 = 5 ∨ p % 8 = 6 ∨ p % 8 = 7 := by omega
  rcases h with h | h | h | h | h | h | h | h <;>
    simp [ashtottariRotSegCount, ashtottariSegStart28,
      ashtottariSegEnd28, ashtottariSegCount, h]

/-- Default-seed (6) rotated Ashtottari segment end agrees with the
round-4 default end boundary. -/
theorem ashtottariRotEndMilli_default_seed (p : Nat) :
    ashtottariRotEndMilli 6 p = ashtottariSegEndMilli p := by
  have h : p % 8 = 0 ∨ p % 8 = 1 ∨ p % 8 = 2 ∨ p % 8 = 3 ∨
      p % 8 = 4 ∨ p % 8 = 5 ∨ p % 8 = 6 ∨ p % 8 = 7 := by omega
  rcases h with h | h | h | h | h | h | h | h <;>
    simp [ashtottariRotEndMilli, ashtottariRotEndIdx,
      ashtottariRotSegCount, ashtottariSegStart28,
      ashtottariSegEnd28, ashtottariSegEndMilli, ashtottariStartIdx,
      ashtottariSegCount, h]

/-- Default-seed (6) rotated Ashtottari linear Moon longitude equals
the round-4 default linear longitude for all Moon longitudes inside the
circle. -/
theorem ashtottariRotMoonLinear_default {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    ashtottariRotMoonLinear 6 moonMilli = ashtottariMoonLinear moonMilli := by
  have hnaklt : nakIdx moonMilli < 27 := nakIdx_lt hm
  have hpos := ashtottariLordPosSeed_default (nak := nakIdx moonMilli) hnaklt
  have hnd : nakIdx moonMilli = (moonMilli * 27) / 360000 := by
    have h := nakIdx_eq_direct moonMilli
    unfold nakIdxDirect at h
    exact h
  have hk : nakIdx moonMilli = 0 ∨ nakIdx moonMilli = 1 ∨ nakIdx moonMilli = 2 ∨
      nakIdx moonMilli = 3 ∨ nakIdx moonMilli = 4 ∨ nakIdx moonMilli = 5 ∨
      nakIdx moonMilli = 6 ∨ nakIdx moonMilli = 7 ∨ nakIdx moonMilli = 8 ∨
      nakIdx moonMilli = 9 ∨ nakIdx moonMilli = 10 ∨ nakIdx moonMilli = 11 ∨
      nakIdx moonMilli = 12 ∨ nakIdx moonMilli = 13 ∨ nakIdx moonMilli = 14 ∨
      nakIdx moonMilli = 15 ∨ nakIdx moonMilli = 16 ∨ nakIdx moonMilli = 17 ∨
      nakIdx moonMilli = 18 ∨ nakIdx moonMilli = 19 ∨ nakIdx moonMilli = 20 ∨
      nakIdx moonMilli = 21 ∨ nakIdx moonMilli = 22 ∨ nakIdx moonMilli = 23 ∨
      nakIdx moonMilli = 24 ∨ nakIdx moonMilli = 25 ∨ nakIdx moonMilli = 26 := by
    omega
  unfold ashtottariRotMoonLinear ashtottariRotMoonLinearAt ashtottariMoonLinear
  rw [hpos]
  rcases hk with hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk |
    hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk | hk
  all_goals
    have hdiv := Nat.div_add_mod (moonMilli * 27) 360000
    have hmod := Nat.mod_lt (moonMilli * 27) (by decide : 0 < 360000)
    rw [← hnd, hk] at hdiv
    simp [ashtottariLordPos, ashtottariSegStart28, ashtottariSegEnd28,
      ashtottariSegStartMilli, ashtottariStartIdx, hk]
    first | omega | (split <;> (first | omega | (split <;> omega)))

/-- Default-seed (6) rotated Ashtottari remaining segment milli-degrees
equals the round-4 default remaining milli-degrees. -/
theorem ashtottariRotRemainingMilli_default {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    ashtottariRotRemainingMilli 6 moonMilli = ashtottariRemainingMilli moonMilli := by
  have hpos := ashtottariLordPosSeed_default (nak := nakIdx moonMilli) (nakIdx_lt hm)
  have hlin := ashtottariRotMoonLinear_default hm
  unfold ashtottariRotRemainingMilli ashtottariRemainingMilli
  rw [hlin, hpos, ashtottariRotEndMilli_default_seed]

/-- Default-seed (6) rotated Ashtottari balance equals the round-4
default balance for every Moon longitude inside the circle. -/
theorem ashtottariBalanceMilliYearsSeed_default {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    ashtottariBalanceMilliYearsSeed 6 moonMilli =
      ashtottariBalanceMilliYears moonMilli := by
  have hpos := ashtottariLordPosSeed_default (nak := nakIdx moonMilli) (nakIdx_lt hm)
  unfold ashtottariBalanceMilliYearsSeed ashtottariBalanceMilliYears
  rw [ashtottariRotRemainingMilli_default hm, hpos]
  dsimp only
  rw [ashtottariRotSegCount_default_seed]

-- Rotated generalized-seed balance checks cross-verified against the
-- PyJHora fraction formula (floor-class differences under 1 milli-year
-- can occur at exact milli-year boundaries; these inputs avoid them).
example : ashtottariBalanceMilliYearsSeed 1 306782 = 4779 := by decide
example : ashtottariBalanceMilliYearsSeed 2 306782 = 7179 := by decide
example : ashtottariBalanceMilliYearsSeed 27 306782 = 20939 := by decide
example : ashtottariBalanceMilliYearsSeed 6 306782 = 12611 := by decide
example : ashtottariRotSegCount 1 6 = 5 := by decide

/-! ### 18.2 Shastihayani rotated balance and default agreement -/

/-- Generalized Shastihayani balance in floored milli-years: the
within-nakshatra remaining fraction (`remainingMilli * 27 / 360000`)
times the period of the rotated block lord
(`shastihayaniLordPosSeed`). -/
def shastihayaniBalanceMilliYearsSeed (seedStar moonMilli : Nat) : Nat :=
  ((remainingMilli moonMilli * 27) *
    shastihayaniMdYearsMilli
      (shastihayaniLordPosSeed seedStar (nakIdx moonMilli))) / 360000

/-- Rotated Shastihayani balances never exceed the rotated seed lord
period. -/
theorem shastihayaniBalanceMilliYearsSeed_le {seedStar moonMilli : Nat}
    (hm : moonMilli < 360000) :
    shastihayaniBalanceMilliYearsSeed seedStar moonMilli <=
      shastihayaniMdYearsMilli
        (shastihayaniLordPosSeed seedStar (nakIdx moonMilli)) := by
  have hrem := remainingMilli_mul27_le hm
  have hmul : (remainingMilli moonMilli * 27) *
        shastihayaniMdYearsMilli
          (shastihayaniLordPosSeed seedStar (nakIdx moonMilli)) <=
      360000 *
        shastihayaniMdYearsMilli
          (shastihayaniLordPosSeed seedStar (nakIdx moonMilli)) :=
    Nat.mul_le_mul hrem (Nat.le_refl _)
  unfold shastihayaniBalanceMilliYearsSeed
  omega

theorem shastihayaniBalanceMilliYearsSeed_nonneg
    (seedStar moonMilli : Nat) :
    0 <= shastihayaniBalanceMilliYearsSeed seedStar moonMilli :=
  Nat.zero_le _

/-- Default-seed (1) Shastihayani rotated balance equals the round-5
default balance for every Moon longitude inside the circle. -/
theorem shastihayaniBalanceMilliYearsSeed_default {moonMilli : Nat}
    (hm : moonMilli < 360000) :
    shastihayaniBalanceMilliYearsSeed 1 moonMilli =
      shastihayaniBalanceMilliYears moonMilli := by
  have hndef : nakIdx moonMilli < 27 := nakIdx_lt hm
  unfold shastihayaniBalanceMilliYearsSeed shastihayaniBalanceMilliYears
  rw [shastihayaniLordPosSeed_default hndef]

-- Rotated Shastihayani balance checks (the block lord changes with the
-- rotated seed while the within-nakshatra balance uses the same fraction).
example : shastihayaniBalanceMilliYearsSeed 5 306782 = 5948 := by decide
example : shastihayaniBalanceMilliYearsSeed 27 306782 = 5948 := by decide

/-! ### 18.3 Nominal depth 4-6 row arithmetic and emission-cycle multipliers

Rust depths 4-6 (`emit_recursive_nominal` in `crates/jyotish-dashas/src/lib.rs`)
chain nominal child durations from the depth-1 Mahadasha years with no
JD arithmetic in the duration itself:
`child_years = parent_years * (working[child] / span_years)`.
In exact milli-year floor form this is `nominalChildMilli`; the recursive
row path duration is `nominalPathMilli` (floored at each recursion step),
and `nominalDepthDurations` expands a parent into its 9-way descendant
duration list.  We prove the depth-`d` row count `9^d`, per-parent child
sum `<= parent` (hence cumulative depth-`d` sum `<= root`), plus the
exact rational numerator tiling identity `sum_c N * mdYearsMilli c = N *
120000` (H = 120 years).  Clones emit `cycles * n` Mahadashas and expand
each into `n^(depth-1)` rows, giving `cycles * n^depth`; the Rust
multiplicity constants are formalized in `DashaKind.emissionCycles`
(Vimshottari tribhagi 3, normal 1, Yogini 3, Shastihayani 2,
Dwisatpathi 2, Shattrimsa 3). -/

/-- One nominal recursive child duration in floored milli-years:
`parentMilli * mdYearsMilli child / 120000`, mirroring Rust's
`parent_years * (working[child] / span_years)` with H = 120 years. -/
def nominalChildMilli (parentMilli childLordPos : Nat) : Nat :=
  (parentMilli * mdYearsMilli childLordPos) / 120000

/-- Nominal path duration in floored milli-years for a lord-position
sequence `[p0, p1, ...]`: start from `mdYearsMilli p0` and fold the
nominal child recursion through the remaining lords. -/
def nominalPathMilli : List Nat → Nat
  | [] => 0
  | p :: ps => ps.foldl nominalChildMilli (mdYearsMilli p)

/-- A nominal child never exceeds its parent duration. -/
theorem nominalChildMilli_le_parent (parentMilli childLordPos : Nat) :
    nominalChildMilli parentMilli childLordPos <= parentMilli := by
  unfold nominalChildMilli
  apply Nat.div_le_of_le_mul
  rw [Nat.mul_comm 120000 parentMilli]
  calc parentMilli * mdYearsMilli childLordPos
      <= parentMilli * 20000 :=
        Nat.mul_le_mul_left parentMilli
          (mdYearsMilli_le_20000 childLordPos)
    _ <= parentMilli * 120000 :=
        Nat.mul_le_mul_left parentMilli (by decide)

/-- Folding nominal children along any suffix never increases the
starting duration. -/
theorem nominalFold_le (ps : List Nat) (a : Nat) :
    ps.foldl nominalChildMilli a <= a := by
  induction ps generalizing a with
  | nil => simp
  | cons q qs ih =>
      simp only [List.foldl_cons]
      exact Nat.le_trans (ih (nominalChildMilli a q))
        (nominalChildMilli_le_parent a q)

/-- Every nominal path duration is bounded by its root Mahadasha period. -/
theorem nominalPathMilli_cons_le (p : Nat) (ps : List Nat) :
    nominalPathMilli (p :: ps) <= mdYearsMilli p := by
  unfold nominalPathMilli
  exact nominalFold_le ps (mdYearsMilli p)

/-- The depth-2 path duration is exactly the existing round-2
`subPeriodMilliYears` definition. -/
theorem nominalPathMilli_two (p q : Nat) :
    nominalPathMilli [p, q] = subPeriodMilliYears p q := by
  rfl

/-- The nine nominal child durations of a parent in milli-years. -/
def nominalChildren (parentMilli : Nat) : List Nat :=
  [nominalChildMilli parentMilli 0, nominalChildMilli parentMilli 1,
    nominalChildMilli parentMilli 2, nominalChildMilli parentMilli 3,
    nominalChildMilli parentMilli 4, nominalChildMilli parentMilli 5,
    nominalChildMilli parentMilli 6, nominalChildMilli parentMilli 7,
    nominalChildMilli parentMilli 8]

theorem nominalChildren_length (parentMilli : Nat) :
    (nominalChildren parentMilli).length = 9 := by
  rfl

/-- The nine floored nominal children sum to at most the parent
duration (the exact rational sum is the parent, so only floor loss
remains). -/
theorem nominalChildren_sum_le (parentMilli : Nat) :
    (nominalChildren parentMilli).sum <= parentMilli := by
  have h0 : 120000 * ((parentMilli * mdYearsMilli 0) / 120000) <=
      parentMilli * mdYearsMilli 0 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 0) 120000
  have h1 : 120000 * ((parentMilli * mdYearsMilli 1) / 120000) <=
      parentMilli * mdYearsMilli 1 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 1) 120000
  have h2 : 120000 * ((parentMilli * mdYearsMilli 2) / 120000) <=
      parentMilli * mdYearsMilli 2 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 2) 120000
  have h3 : 120000 * ((parentMilli * mdYearsMilli 3) / 120000) <=
      parentMilli * mdYearsMilli 3 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 3) 120000
  have h4 : 120000 * ((parentMilli * mdYearsMilli 4) / 120000) <=
      parentMilli * mdYearsMilli 4 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 4) 120000
  have h5 : 120000 * ((parentMilli * mdYearsMilli 5) / 120000) <=
      parentMilli * mdYearsMilli 5 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 5) 120000
  have h6 : 120000 * ((parentMilli * mdYearsMilli 6) / 120000) <=
      parentMilli * mdYearsMilli 6 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 6) 120000
  have h7 : 120000 * ((parentMilli * mdYearsMilli 7) / 120000) <=
      parentMilli * mdYearsMilli 7 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 7) 120000
  have h8 : 120000 * ((parentMilli * mdYearsMilli 8) / 120000) <=
      parentMilli * mdYearsMilli 8 :=
    Nat.mul_div_le (parentMilli * mdYearsMilli 8) 120000
  unfold nominalChildren
  simp only [List.sum_cons, List.sum_nil, nominalChildMilli]
  have htot : 120000 *
      ((parentMilli * mdYearsMilli 0) / 120000 +
        (parentMilli * mdYearsMilli 1) / 120000 +
        (parentMilli * mdYearsMilli 2) / 120000 +
        (parentMilli * mdYearsMilli 3) / 120000 +
        (parentMilli * mdYearsMilli 4) / 120000 +
        (parentMilli * mdYearsMilli 5) / 120000 +
        (parentMilli * mdYearsMilli 6) / 120000 +
        (parentMilli * mdYearsMilli 7) / 120000 +
        (parentMilli * mdYearsMilli 8) / 120000) <=
      parentMilli * 120000 := by
    simp only [mdYearsMilli] at h0 h1 h2 h3 h4 h5 h6 h7 h8 ⊢
    omega
  have hgoal : 120000 *
      ((parentMilli * mdYearsMilli 0) / 120000 +
        ((parentMilli * mdYearsMilli 1) / 120000 +
          ((parentMilli * mdYearsMilli 2) / 120000 +
            ((parentMilli * mdYearsMilli 3) / 120000 +
              ((parentMilli * mdYearsMilli 4) / 120000 +
                ((parentMilli * mdYearsMilli 5) / 120000 +
                  ((parentMilli * mdYearsMilli 6) / 120000 +
                    ((parentMilli * mdYearsMilli 7) / 120000 +
                      ((parentMilli * mdYearsMilli 8) / 120000 + 0))))))))) <=
      120000 * parentMilli := by
    omega
  exact Nat.le_of_mul_le_mul_left hgoal (by decide : 0 < 120000)

/-- Exact rational-numerator child tiling: the nine scaled child
numerators (over the next denominator power 120000) sum exactly to the
parent numerator times 120000. -/
def nominalWeightedChildren (parentNumerator : Nat) : List Nat :=
  [parentNumerator * mdYearsMilli 0, parentNumerator * mdYearsMilli 1,
    parentNumerator * mdYearsMilli 2, parentNumerator * mdYearsMilli 3,
    parentNumerator * mdYearsMilli 4, parentNumerator * mdYearsMilli 5,
    parentNumerator * mdYearsMilli 6, parentNumerator * mdYearsMilli 7,
    parentNumerator * mdYearsMilli 8]

theorem nominalWeightedChildren_length (parentNumerator : Nat) :
    (nominalWeightedChildren parentNumerator).length = 9 := by
  rfl

theorem nominalWeightedChildren_sum (parentNumerator : Nat) :
    (nominalWeightedChildren parentNumerator).sum =
      parentNumerator * 120000 := by
  simp [nominalWeightedChildren, mdYearsMilli]
  omega

/-- List-sum monotonicity for a pointwise-bounded map. -/
theorem list_sum_map_le_self (l : List Nat) (f : Nat → Nat)
    (h : ∀ x ∈ l, f x <= x) :
    (l.map f).sum <= l.sum := by
  induction l with
  | nil => simp
  | cons a as ih =>
      rw [List.map_cons, List.sum_cons, List.sum_cons]
      exact Nat.add_le_add (h a (by simp))
        (ih (fun x hx => h x (by simp [hx])))

/-- Flat-map sum decomposition over Nat lists. -/
theorem list_sum_flatMap_nat (l : List Nat) (f : Nat → List Nat) :
    (l.flatMap f).sum = (l.map (fun x => (f x).sum)).sum := by
  induction l with
  | nil => simp
  | cons a as ih =>
      rw [List.flatMap_cons, List.sum_append, ih]
      simp

/-- Sum of a constant list. -/
theorem list_sum_map_const_nat (l : List Nat) (a : Nat) :
    (l.map (fun _ => a)).sum = l.length * a := by
  induction l with
  | nil => simp
  | cons x xs ih =>
      simp only [List.map_cons, List.sum_cons, List.length_cons, ih]
      rw [Nat.add_comm a (xs.length * a), Nat.succ_mul]

/-- Nominal duration list at depth `depth` for one root parent: depth 1
is `[parentMilli]`; each further level replaces every duration by its
nine nominal children. -/
def nominalDepthDurations : Nat → Nat → List Nat
  | 0, _ => []
  | 1, p => [p]
  | d + 2, p =>
      (nominalChildren p).flatMap (fun q => nominalDepthDurations (d + 1) q)

/-- Depth `d` (starting at depth 1) has exactly `9^(d-1)` nominal rows
under one root; stated for `d+1` as `9^d`. -/
theorem nominalDepthDurations_length (d p : Nat) :
    (nominalDepthDurations (d + 1) p).length = 9 ^ d := by
  induction d generalizing p with
  | zero =>
      simp [nominalDepthDurations]
  | succ d ih =>
      rw [show d + 1 + 1 = d + 2 by omega]
      simp only [nominalDepthDurations]
      rw [List.length_flatMap]
      have hconst : List.map
          (fun q => (nominalDepthDurations (d + 1) q).length)
          (nominalChildren p) =
          List.map (fun _ => 9 ^ d) (nominalChildren p) := by
        apply List.map_congr_left
        intro q _
        exact ih q
      rw [hconst, list_sum_map_const_nat, nominalChildren_length]
      rw [Nat.mul_comm 9 (9 ^ d), ← Nat.pow_succ]

/-- Cumulative nominal tiling bound: the sum of all depth-`d` row
durations under one root never exceeds that root's duration. -/
theorem nominalDepthDurations_sum_le (d p : Nat) :
    (nominalDepthDurations (d + 1) p).sum <= p := by
  induction d generalizing p with
  | zero =>
      simp [nominalDepthDurations]
  | succ d ih =>
      rw [show d + 1 + 1 = d + 2 by omega]
      simp only [nominalDepthDurations]
      rw [list_sum_flatMap_nat]
      have hmap : (List.map
          (fun q => (nominalDepthDurations (d + 1) q).sum)
          (nominalChildren p)).sum <= (nominalChildren p).sum :=
        list_sum_map_le_self (nominalChildren p)
          (fun q => (nominalDepthDurations (d + 1) q).sum)
          (fun q _ => ih q)
      exact Nat.le_trans hmap (nominalChildren_sum_le p)

/-- Runtime emission cycle multipliers: Vimshottari normal 1 /
tribhagi 3 (`_dhasa_cycles = int(1 / (1/3))`), Yogini 3, Shastihayani 2,
Dwisatpathi 2, Shattrimsa 3; all other formalized families 1. -/
def DashaKind.emissionCycles : DashaKind → Nat
  | .vimshottari => 1
  | .yogini => 3
  | .ashtottari => 1
  | .shodasottari => 1
  | .dwadasottari => 1
  | .panchottari => 1
  | .chathuraaseethi => 1
  | .shastihayani => 2
  | .sataatbika => 1
  | .dwisatpathi => 2
  | .shattrimsa => 3

/-- Number of distinct lords per Mahadasha cycle (Vimshottari 9, the
clone families 7 or 8). -/
def DashaKind.cycleLen : DashaKind → Nat
  | .vimshottari => 9
  | .yogini => 8
  | .ashtottari => 8
  | .shodasottari => 8
  | .dwadasottari => 8
  | .panchottari => 7
  | .chathuraaseethi => 7
  | .shastihayani => 8
  | .sataatbika => 7
  | .dwisatpathi => 8
  | .shattrimsa => 8

/-- Nominal flat row count for `cycles * n` Mahadashas expanded `depth`
levels: `cycles * n^depth` (includes depth 1: `cycles * n`). -/
def DashaKind.nominalRowCount (kind : DashaKind) (depth : Nat) : Nat :=
  kind.emissionCycles * kind.cycleLen ^ depth

/-- Vimshottari normal/tribhagi cycles: 1 or 3. -/
def vimEmissionCycles (tribhagi : Bool) : Nat :=
  if tribhagi then 3 else 1

theorem vimEmissionCycles_normal : vimEmissionCycles false = 1 := by
  decide

theorem vimEmissionCycles_tribhagi : vimEmissionCycles true = 3 := by
  decide

/-- Vimshottari/tribhagi nominal row count at formula depth `depth`:
`cycles * 9^depth` (equals 9^depth normal, 3 * 9^depth tribhagi). -/
def vimNominalRowCount (tribhagi : Bool) (depth : Nat) : Nat :=
  vimEmissionCycles tribhagi * 9 ^ depth

theorem vimNominalRowCount_normal (depth : Nat) :
    vimNominalRowCount false depth = 9 ^ depth := by
  simp [vimNominalRowCount, vimEmissionCycles]

theorem vimNominalRowCount_tribhagi (depth : Nat) :
    vimNominalRowCount true depth = 3 * 9 ^ depth := by
  simp [vimNominalRowCount, vimEmissionCycles]

theorem DashaKind.emissionCycles_bounds (kind : DashaKind) :
    1 <= kind.emissionCycles ∧ kind.emissionCycles <= 3 := by
  cases kind <;> decide

theorem DashaKind.cycleLen_bounds (kind : DashaKind) :
    7 <= kind.cycleLen ∧ kind.cycleLen <= 9 := by
  cases kind <;> decide

theorem DashaKind.nominalRowCount_pos (kind : DashaKind) (depth : Nat) :
    0 < kind.nominalRowCount depth := by
  unfold DashaKind.nominalRowCount
  have hc : 0 < kind.emissionCycles := by
    have h := (DashaKind.emissionCycles_bounds kind).1
    omega
  have hl : 0 < kind.cycleLen := by
    have h := (DashaKind.cycleLen_bounds kind).1
    omega
  exact Nat.mul_pos hc (Nat.pow_pos hl)

theorem DashaKind.emissionCycles_vimshottari :
    DashaKind.vimshottari.emissionCycles = 1 := rfl

theorem DashaKind.emissionCycles_yogini :
    DashaKind.yogini.emissionCycles = 3 := rfl

theorem DashaKind.emissionCycles_shastihayani :
    DashaKind.shastihayani.emissionCycles = 2 := rfl

theorem DashaKind.emissionCycles_dwisatpathi :
    DashaKind.dwisatpathi.emissionCycles = 2 := rfl

theorem DashaKind.emissionCycles_shattrimsa :
    DashaKind.shattrimsa.emissionCycles = 3 := rfl

theorem DashaKind.nominalRowCount_yogini (depth : Nat) :
    DashaKind.yogini.nominalRowCount depth = 3 * 8 ^ depth := by
  simp [DashaKind.nominalRowCount, DashaKind.emissionCycles,
    DashaKind.cycleLen]

theorem DashaKind.nominalRowCount_shastihayani (depth : Nat) :
    DashaKind.shastihayani.nominalRowCount depth = 2 * 8 ^ depth := by
  simp [DashaKind.nominalRowCount, DashaKind.emissionCycles,
    DashaKind.cycleLen]

theorem DashaKind.nominalRowCount_dwisatpathi (depth : Nat) :
    DashaKind.dwisatpathi.nominalRowCount depth = 2 * 8 ^ depth := by
  simp [DashaKind.nominalRowCount, DashaKind.emissionCycles,
    DashaKind.cycleLen]

theorem DashaKind.nominalRowCount_shattrimsa (depth : Nat) :
    DashaKind.shattrimsa.nominalRowCount depth = 3 * 8 ^ depth := by
  simp [DashaKind.nominalRowCount, DashaKind.emissionCycles,
    DashaKind.cycleLen]

/-- Maximum depth-6 nominal row count over all formalized families is
the tribhagi Vimshottari `3 * 9^6 = 1,594,323`. -/
theorem DashaKind.nominalRowCount_depth6_le (kind : DashaKind) :
    kind.nominalRowCount 6 <= 1594323 := by
  cases kind <;> decide

-- Depth 4-6 row count samples and exact depth-2 path agreement.
example : DashaKind.vimshottari.nominalRowCount 4 = 6561 := by decide
example : DashaKind.vimshottari.nominalRowCount 5 = 59049 := by decide
example : DashaKind.vimshottari.nominalRowCount 6 = 531441 := by decide
example : vimNominalRowCount true 6 = 1594323 := by decide
example : DashaKind.yogini.nominalRowCount 4 = 12288 := by decide
example : (nominalDepthDurations 4 18000).length = 729 := by
  rw [nominalDepthDurations_length 3 18000]
example : nominalPathMilli [5, 5, 5, 5] = 60 := by decide

/-! ### 18.4 Extra pure-integer tables from the bespoke graha systems

Exact tables transcribed from `crates/jyotish-dashas/src/graha/bespoke.rs`
and `crates/jyotish-dashas/src/graha.rs` that are pure integer
constants/formulas (chart-dependent selection and f64 speed/ray/
longevity arithmetic remain outside the Lean model):

* Rashmi: `RASHMI_MAX_RAYS`, `RASHMI_DEEP_EXALT`, `RASHMI_EXALT_SIGNS`.
* Moola: `MOOLA_MT`, `MOOLA_MT_CORRECTION`.
* Aayu: `PINDAYU_FULL`, `NISARGAYU_FULL`, `DEEP_EXALT_LON`,
  `COMBUSTION_RANGE`, `COMBUSTION_RANGE_RETRO`, plus the half-open
  30-tithi index shape.
* Buddhi Gathi: `max_cycles = 2`, `lifespan = 144`, and the pure
  residue formula for raw emitted years before the chart-strength
  exalt/debilitation adjustment. -/

/-- Rashmi maximum rays by planet id 0 Sun .. 6 Saturn:
`[10, 9, 5, 5, 7, 16, 4]`. -/
def rashmiMaxRays (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 10
  | 1 => 9
  | 2 => 5
  | 3 => 5
  | 4 => 7
  | 5 => 16
  | _ => 4

theorem rashmiMaxRays_bounds (planetId : Nat) :
    4 <= rashmiMaxRays planetId ∧ rashmiMaxRays planetId <= 16 := by
  unfold rashmiMaxRays
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

theorem rashmiMaxRays_sum :
    rashmiMaxRays 0 + rashmiMaxRays 1 + rashmiMaxRays 2 +
      rashmiMaxRays 3 + rashmiMaxRays 4 + rashmiMaxRays 5 +
      rashmiMaxRays 6 = 56 := by decide

/-- Rashmi deep-exaltation longitudes in milli-degrees by planet id
0 Sun .. 6 Saturn: `[10, 33, 298, 165, 95, 357, 200]` degrees. -/
def rashmiDeepExaltMilli (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 10000
  | 1 => 33000
  | 2 => 298000
  | 3 => 165000
  | 4 => 95000
  | 5 => 357000
  | _ => 200000

theorem rashmiDeepExaltMilli_lt_circle (planetId : Nat) :
    rashmiDeepExaltMilli planetId < 360000 := by
  unfold rashmiDeepExaltMilli
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Rashmi exaltation signs by planet id 0 Sun .. 6 Saturn:
`[0, 1, 9, 5, 3, 11, 6]`. -/
def rashmiExaltSign (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 0
  | 1 => 1
  | 2 => 9
  | 3 => 5
  | 4 => 3
  | 5 => 11
  | _ => 6

theorem rashmiExaltSign_lt_12 (planetId : Nat) :
    rashmiExaltSign planetId < 12 := by
  unfold rashmiExaltSign
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Moola Mūlatrikoṇa sign by planet id 0 Sun .. 8 Ketu, mirroring the
Rust `MOOLA_MT = [4, 1, 0, 5, 8, 6, 10, 10, 7]` (with the module's
Rahu→Aquarius 10 / Ketu→Scorpio 7 node overrides). -/
def moolaMtSign (planetId : Nat) : Nat :=
  match planetId % 9 with
  | 0 => 4
  | 1 => 1
  | 2 => 0
  | 3 => 5
  | 4 => 8
  | 5 => 6
  | 6 => 10
  | 7 => 10
  | _ => 7

theorem moolaMtSign_lt_12 (planetId : Nat) : moolaMtSign planetId < 12 := by
  unfold moolaMtSign
  have h : planetId % 9 = 0 ∨ planetId % 9 = 1 ∨ planetId % 9 = 2 ∨
      planetId % 9 = 3 ∨ planetId % 9 = 4 ∨ planetId % 9 = 5 ∨
      planetId % 9 = 6 ∨ planetId % 9 = 7 ∨ planetId % 9 = 8 := by
    omega
  rcases h with h | h | h | h | h | h | h | h | h <;> simp [h]

theorem moolaMtSign_sum :
    moolaMtSign 0 + moolaMtSign 1 + moolaMtSign 2 + moolaMtSign 3 +
      moolaMtSign 4 + moolaMtSign 5 + moolaMtSign 6 + moolaMtSign 7 +
      moolaMtSign 8 = 51 := by decide

/-- Moola `moolatrikona_correction = 12` (the Python default). -/
def moolaMtCorrection : Nat := 12

theorem moolaMtCorrection_pos : 0 < moolaMtCorrection := by decide

/-- Aayu Pindayu full longevity in years by planet id 0 Sun .. 6 Saturn:
`[19, 25, 15, 12, 15, 21, 20]`. -/
def aayuPindayuFullYears (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 19
  | 1 => 25
  | 2 => 15
  | 3 => 12
  | 4 => 15
  | 5 => 21
  | _ => 20

/-- Aayu Nisargayu full longevity in years by planet id 0 Sun .. 6
Saturn: `[20, 1, 2, 9, 18, 20, 50]`. -/
def aayuNisargayuFullYears (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 20
  | 1 => 1
  | 2 => 2
  | 3 => 9
  | 4 => 18
  | 5 => 20
  | _ => 50

theorem aayuPindayuFullYears_bounds (planetId : Nat) :
    12 <= aayuPindayuFullYears planetId ∧
      aayuPindayuFullYears planetId <= 25 := by
  unfold aayuPindayuFullYears
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

theorem aayuNisargayuFullYears_bounds (planetId : Nat) :
    1 <= aayuNisargayuFullYears planetId ∧
      aayuNisargayuFullYears planetId <= 50 := by
  unfold aayuNisargayuFullYears
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

theorem aayuPindayuFullYears_sum :
    aayuPindayuFullYears 0 + aayuPindayuFullYears 1 +
      aayuPindayuFullYears 2 + aayuPindayuFullYears 3 +
      aayuPindayuFullYears 4 + aayuPindayuFullYears 5 +
      aayuPindayuFullYears 6 = 127 := by decide

theorem aayuNisargayuFullYears_sum :
    aayuNisargayuFullYears 0 + aayuNisargayuFullYears 1 +
      aayuNisargayuFullYears 2 + aayuNisargayuFullYears 3 +
      aayuNisargayuFullYears 4 + aayuNisargayuFullYears 5 +
      aayuNisargayuFullYears 6 = 120 := by decide

/-- Aayu deep-exaltation longitudes in milli-degrees by planet id
0 Sun .. 6 Saturn: `[10, 33, 298, 165, 95, 357, 200]` degrees. -/
def aayuDeepExaltMilli (planetId : Nat) : Nat :=
  match planetId % 7 with
  | 0 => 10000
  | 1 => 33000
  | 2 => 298000
  | 3 => 165000
  | 4 => 95000
  | 5 => 357000
  | _ => 200000

theorem aayuDeepExaltMilli_lt_circle (planetId : Nat) :
    aayuDeepExaltMilli planetId < 360000 := by
  unfold aayuDeepExaltMilli
  have h : planetId % 7 = 0 ∨ planetId % 7 = 1 ∨ planetId % 7 = 2 ∨
      planetId % 7 = 3 ∨ planetId % 7 = 4 ∨ planetId % 7 = 5 ∨
      planetId % 7 = 6 := by omega
  rcases h with h | h | h | h | h | h | h <;> simp [h]

/-- Aayu combustion range in degrees by Moon..Saturn id offset p-2:
`[12, 17, 14, 11, 10, 15]` (classical Surya Siddhanta orbs: Jupiter 11°,
Venus 10°). -/
def aayuCombustionRange (idx : Nat) : Nat :=
  match idx % 6 with
  | 0 => 12
  | 1 => 17
  | 2 => 14
  | 3 => 11
  | 4 => 10
  | _ => 15

theorem aayuCombustionRange_bounds (idx : Nat) :
    10 <= aayuCombustionRange idx ∧ aayuCombustionRange idx <= 17 := by
  unfold aayuCombustionRange
  have h : idx % 6 = 0 ∨ idx % 6 = 1 ∨ idx % 6 = 2 ∨
      idx % 6 = 3 ∨ idx % 6 = 4 ∨ idx % 6 = 5 := by omega
  rcases h with h | h | h | h | h | h <;> simp [h]

/-- Aayu retrograde combustion range in degrees by Moon..Saturn offset:
`[12, 8, 12, 11, 8, 16]`. -/
def aayuCombustionRangeRetro (idx : Nat) : Nat :=
  match idx % 6 with
  | 0 => 12
  | 1 => 8
  | 2 => 12
  | 3 => 11
  | 4 => 8
  | _ => 16

theorem aayuCombustionRangeRetro_bounds (idx : Nat) :
    8 <= aayuCombustionRangeRetro idx ∧
      aayuCombustionRangeRetro idx <= 16 := by
  unfold aayuCombustionRangeRetro
  have h : idx % 6 = 0 ∨ idx % 6 = 1 ∨ idx % 6 = 2 ∨
      idx % 6 = 3 ∨ idx % 6 = 4 ∨ idx % 6 = 5 := by omega
  rcases h with h | h | h | h | h | h <;> simp [h]

/-- Half-open 30-tithi index from elongation in milli-degrees:
`floor(elongation / 12°)` wrapped to 1..30, mirroring
`tithi_index_half_open` in Rust `bespoke.rs` on the integer-scale
elongation. -/
def aayuTithiIndexHalfOpen (elongMilli : Nat) : Nat :=
  (elongMilli / 12000) % 30 + 1

theorem aayuTithiIndexHalfOpen_bounds (elongMilli : Nat) :
    1 <= aayuTithiIndexHalfOpen elongMilli ∧
      aayuTithiIndexHalfOpen elongMilli <= 30 := by
  unfold aayuTithiIndexHalfOpen
  have h := Nat.mod_lt (elongMilli / 12000) (by decide : 0 < 30)
  omega

/-- Buddhi Gathi repeats the base progression at most 2 cycles and stops
once 144 years are covered (`max_cycles=2`,
`human_life_span_for_narayana_dhasa=144`). -/
def buddhigathiMaxCycles : Nat := 2

def buddhigathiLifespanYears : Nat := 144

theorem buddhigathiMaxCycles_pos : 0 < buddhigathiMaxCycles := by decide

theorem buddhigathiLifespanYears_pos :
    0 < buddhigathiLifespanYears := by decide

/-- Pure integer residue part of Buddhi Gathi's emitted duration:
`((lagna_sign + emitted_count + 12) - planet_sign).rem_euclid(12)`
from `buddhigathi_rows` (before the chart-strength ±1 adjustment). -/
def buddhigathiRawYears (lagnaSign emittedCount planetSign : Nat) : Nat :=
  ((lagnaSign % 12 + emittedCount + 12) - planetSign % 12) % 12

theorem buddhigathiRawYears_lt_12
    (lagnaSign emittedCount planetSign : Nat) :
    buddhigathiRawYears lagnaSign emittedCount planetSign < 12 := by
  unfold buddhigathiRawYears
  exact Nat.mod_lt _ (by decide)

-- Extra table samples from the Rust constants.
example : rashmiMaxRays 5 = 16 := by decide
example : rashmiDeepExaltMilli 2 = 298000 := by decide
example : rashmiExaltSign 5 = 11 := by decide
example : moolaMtSign 7 = 10 := by decide
example : aayuPindayuFullYears 1 = 25 := by decide
example : aayuNisargayuFullYears 6 = 50 := by decide
example : aayuCombustionRange 1 = 17 := by decide
example : aayuCombustionRange 3 = 11 := by decide
example : aayuCombustionRange 4 = 10 := by decide
example : aayuCombustionRangeRetro 5 = 16 := by decide
example : aayuTithiIndexHalfOpen 360000 = 1 := by decide
example : buddhigathiRawYears 0 3 6 = 9 := by decide



/-! ## 19. Varga method and override semantics (pure integer mirror)

This section mirrors the pure-integer sign consequences of the Rust
varga method/override dispatch in `crates/jyotish-chart/src/chart_ext.rs`
(`resolve_chart_method`, `project_standard`, `project_custom`,
`project_element`, `project_d2_kashinatha`) and the service wrapper in
`crates/jyotish-api/src/service.rs` (`parse_varga_options`,
`effective_method`, `divisional_block`). It is sign-only and uses the
exact milli-degree segment model `segIdx`; the f64 within-part degree
scaling (`scaled_deg`), f64 `seg_of` boundary quirks, and API JSON
validation/error plumbing remain outside the model. All definitions
below are additions; the existing standard `vargaSign` mappings are
unchanged and are proved to agree with the method-1 projection on all
23 standard factors. -/

/-- Rust `is_even_sign`: 0-based sign index `1,3,5,7,9,11`
(Taurus, Cancer, ... Pisces) are the "even" zodiac signs. -/
def vargaEvenSign (s : Nat) : Bool := (s % 12) % 2 == 1

/-- Rust `fixed` modality (`sign % 12 % 3 == 1`). -/
def vargaFixedSign (s : Nat) : Bool := (s % 12) % 3 == 1

/-- Rust `dual` modality (`sign % 12 % 3 == 2`). -/
def vargaDualSign (s : Nat) : Bool := (s % 12) % 3 == 2

/-- Earth signs `{1,5,9}` (Taurus, Virgo, Capricorn). -/
def vargaEarthSign (s : Nat) : Bool := (s % 12) % 4 == 1

/-- Air signs `{2,6,10}` (Gemini, Libra, Aquarius). -/
def vargaAirSign (s : Nat) : Bool := (s % 12) % 4 == 2

/-- Water signs `{3,7,11}` (Cancer, Scorpio, Pisces). -/
def vargaWaterSign (s : Nat) : Bool := (s % 12) % 4 == 3

/-- Modular subtraction `(a - b) rem_euclid 12` in natural arithmetic,
written with `b % 12` so the subtraction never truncates. -/
def vargaModSub12 (a b : Nat) : Nat := (a + 12 - b % 12) % 12

theorem vargaModSub12_lt_12 (a b : Nat) : vargaModSub12 a b < 12 :=
  Nat.mod_lt _ (by decide)

/-- Parivritti cyclic sign (`utils.parivritti_cyclic`):
`(s * factor + seg) % 12`. -/
def parivrittiCyclicSign (s factor seg : Nat) : Nat :=
  (s * factor + seg) % 12

theorem parivrittiCyclicSign_lt_12 (s factor seg : Nat) :
    parivrittiCyclicSign s factor seg < 12 :=
  Nat.mod_lt _ (by decide)

/-- Parivritti even-reverse sign (`utils.parivritti_even_reverse`):
odd 0-based signs count forward in pairs, even 0-based signs count
backward within each pair. Valid for `seg < factor`. -/
def parivrittiEvenReverseSign (s factor seg : Nat) : Nat :=
  let k := s / 2
  let base := k * 2 * factor
  if s % 2 = 0 then
    (base + seg) % 12
  else
    (base + 2 * factor - 1 - seg) % 12

theorem parivrittiEvenReverseSign_lt_12 (s factor seg : Nat) :
    parivrittiEvenReverseSign s factor seg < 12 := by
  unfold parivrittiEvenReverseSign
  split <;> exact Nat.mod_lt _ (by decide)

/-- Parivritti alternate sign (`utils.parivritti_alternate`): even
0-based signs ascend from Aries, odd 0-based signs descend from Pisces. -/
def parivrittiAlternateSign (s factor seg : Nat) : Nat :=
  if s % 2 = 0 then
    ((s / 2) * factor + seg) % 12
  else
    vargaModSub12 11 (((s - 1) / 2) * factor + seg)

theorem parivrittiAlternateSign_lt_12 (s factor seg : Nat) :
    parivrittiAlternateSign s factor seg < 12 := by
  unfold parivrittiAlternateSign
  split
  · exact Nat.mod_lt _ (by decide)
  · exact vargaModSub12_lt_12 _ _

/-- D2 method 3 (BV Raman) table `HORA_LIST_RAMAN` (`charts.py`):
rows by 0-based sign, columns by segment 0/1. -/
def horaRamanSign (s seg : Nat) : Nat :=
  (match s % 12, seg % 2 with
  | 0, 0 => 7  | 0, _ => 9
  | 1, 0 => 1  | 1, _ => 11
  | 2, 0 => 5  | 2, _ => 0
  | 3, 0 => 3  | 3, _ => 6
  | 4, 0 => 4  | 4, _ => 2
  | 5, 0 => 2  | 5, _ => 3
  | 6, 0 => 6  | 6, _ => 4
  | 7, 0 => 0  | 7, _ => 5
  | 8, 0 => 11 | 8, _ => 1
  | 9, 0 => 9  | 9, _ => 7
  | 10, 0 => 10 | 10, _ => 8
  | _, 0 => 8  | _, _ => 10) % 12

theorem horaRamanSign_lt_12 (s seg : Nat) : horaRamanSign s seg < 12 :=
  Nat.mod_lt _ (by decide)

/-- D3 method 4 (Jagannatha Drekkana) table `DREKKANA_JAGANNATHA`. -/
def drekkanaJagannathaSign (s seg : Nat) : Nat :=
  (match s % 4, seg % 3 with
  | 0, 0 => 0 | 0, 1 => 4 | 0, _ => 8
  | 1, 0 => 9 | 1, 1 => 1 | 1, _ => 5
  | 2, 0 => 6 | 2, 1 => 10 | 2, _ => 2
  | _, 0 => 3 | _, 1 => 7 | _, _ => 11) % 12

theorem drekkanaJagannathaSign_lt_12 (s seg : Nat) :
    drekkanaJagannathaSign s seg < 12 :=
  Nat.mod_lt _ (by decide)

/-- Kalachakra navamsa sign (`project_kalachakra`,
`KALACHAKRA_NAVAMSA`): full-longitude nakshatra/pada lookup in exact
milli-degree arithmetic. The 27×4 table is periodic in nakshatra mod 6. -/
def kalachakraSign (s degMilli : Nat) : Nat :=
  let lon := (s % 12) * 30000 + degMilli
  let nak := (lon * 27) / 360000
  let pada := ((lon * 27) % 360000) / 90000
  (match nak % 6, pada with
  | 0, 0 => 0  | 0, 1 => 1  | 0, 2 => 2  | 0, _ => 3
  | 1, 0 => 4  | 1, 1 => 5  | 1, 2 => 6  | 1, _ => 7
  | 2, 0 => 8  | 2, 1 => 9  | 2, 2 => 10 | 2, _ => 11
  | 3, 0 => 7  | 3, 1 => 6  | 3, 2 => 5  | 3, _ => 3
  | 4, 0 => 4  | 4, 1 => 2  | 4, 2 => 1  | 4, _ => 0
  | _, 0 => 11 | _, 1 => 10 | _, 2 => 9  | _, _ => 8) % 12

theorem kalachakraSign_lt_12 (s degMilli : Nat) :
    kalachakraSign s degMilli < 12 :=
  Nat.mod_lt _ (by decide)

/-- Chandra Kala Nadi non-uniform boundary segment for D150 method 2
from the existing exact 1/504-degree grid `cknGrid504`: largest boundary
`<= degMilli`, clamped to `0..149`, matching Rust `partition_point`. -/
def d150BoundaryIndex (degMilli : Nat) : Nat :=
  let count := (cknGrid504.filter
    (fun b => b * 1000 ≤ degMilli * 504)).length
  Nat.min 149 (count - 1)

/-- D150 sign projection methods 1..8 (`project_d150`), exact integer
mirror on `degMilli < 30000`. Method 2 uses the non-uniform boundary
grid; method 4 is generic cyclic; methods 1/3/5/6/7/8 use equal 150
parts and modality-based base/direction. -/
def d150MethodSign (s degMilli method : Nat) : Nat :=
  let m := s % 12
  let seg := segIdx degMilli 150
  (if method = 1 then
    (m + seg) % 12
  else if method = 4 then
    parivrittiCyclicSign m 150 seg
  else
    let l := if method = 2 then d150BoundaryIndex degMilli else seg
    let movable := m % 3 = 0
    let fixed := m % 3 = 1
    if method = 2 then
      if movable then l % 12
      else if fixed then vargaModSub12 1 l
      else (2 + l) % 12
    else if method = 3 then
      if movable then l % 12
      else if fixed then (1 + l) % 12
      else (2 + l) % 12
    else if method = 5 then
      if movable then l % 12
      else if fixed then vargaModSub12 1 l
      else (2 + l) % 12
    else if method = 6 then
      if movable then l % 12
      else if fixed then vargaModSub12 7 l
      else (8 + l) % 12
    else if method = 7 then
      if movable then l % 12
      else if fixed then vargaModSub12 4 l
      else (8 + l) % 12
    else
      if movable then (m + l) % 12
      else if fixed then vargaModSub12 m l
      else (m + l) % 12) % 12

theorem d150MethodSign_lt_12 (s degMilli method : Nat) :
    d150MethodSign s degMilli method < 12 :=
  Nat.mod_lt _ (by decide)

/-- Traditional Parasara D2 hora (`project_standard` method 2 and static
method-5 fallback): odd zodiac signs (0-based even) give Leo in the first
half and Cancer in the second; even signs reverse. -/
def d2ParasaraSign (s seg : Nat) : Nat :=
  if ((s % 2 = 0 && seg = 0) || (s % 2 = 1 && seg = 1)) then 4 else 3

theorem d2ParasaraSign_lt_12 (s seg : Nat) : d2ParasaraSign s seg < 12 := by
  unfold d2ParasaraSign
  split <;> decide

/-- Pure-integer sign mirror of Rust `project_standard` for all 23
standard factors, with the Rust method branches (D2 methods 1..6,
D3/D12/D30 methods 1..5, D150 methods 1..8, etc.). `method` is assumed
resolved; out-of-range methods follow the Rust `_` fallback in each
match. Sign only: within-part scaled degrees and D2 method-5 full-chart
interception are modeled separately below. -/
def vargaMethodSignRaw (signIdx degMilli factor method : Nat) : Nat :=
  let s := signIdx % 12
  match factor with
  | 2 =>
      let seg := segIdx degMilli 2
      match method with
      | 1 => parivrittiEvenReverseSign s 2 seg
      | 3 => horaRamanSign s seg
      | 4 => parivrittiCyclicSign s 2 seg
      | 6 => parivrittiAlternateSign s 2 seg
      | _ => d2ParasaraSign s seg
  | 3 =>
      let seg := segIdx degMilli 3
      match method with
      | 1 => (s + 4 * seg) % 12
      | 2 => parivrittiCyclicSign s 3 seg
      | 3 => parivrittiAlternateSign s 3 seg
      | 4 => drekkanaJagannathaSign s seg
      | _ => parivrittiEvenReverseSign s 3 seg
  | 4 =>
      let seg := segIdx degMilli 4
      match method with
      | 2 => parivrittiCyclicSign s 4 seg
      | 3 => parivrittiEvenReverseSign s 4 seg
      | 4 => parivrittiAlternateSign s 4 seg
      | _ => vargaSign signIdx degMilli 4
  | 5 =>
      let seg := segIdx degMilli 5
      match method with
      | 2 => parivrittiCyclicSign s 5 seg
      | 3 => parivrittiEvenReverseSign s 5 seg
      | 4 => parivrittiAlternateSign s 5 seg
      | _ => vargaSign signIdx degMilli 5
  | 6 =>
      let seg := segIdx degMilli 6
      match method with
      | 2 => parivrittiCyclicSign s 6 seg
      | 3 => parivrittiEvenReverseSign s 6 seg
      | 4 => parivrittiAlternateSign s 6 seg
      | _ => vargaSign signIdx degMilli 6
  | 7 =>
      let seg := segIdx degMilli 7
      match method with
      | 2 => if vargaEvenSign s then vargaModSub12 s (seg + 6) else (s + seg) % 12
      | 3 => if vargaEvenSign s then vargaModSub12 s (seg + 6 + 6) else (s + seg) % 12
      | 4 => parivrittiCyclicSign s 7 seg
      | 5 => parivrittiEvenReverseSign s 7 seg
      | 6 => parivrittiAlternateSign s 7 seg
      | _ => vargaSign signIdx degMilli 7
  | 8 =>
      let seg := segIdx degMilli 8
      match method with
      | 2 => parivrittiCyclicSign s 8 seg
      | 3 => parivrittiEvenReverseSign s 8 seg
      | 4 => parivrittiAlternateSign s 8 seg
      | _ => vargaSign signIdx degMilli 8
  | 9 =>
      let seg := segIdx degMilli 9
      match method with
      | 2 => parivrittiEvenReverseSign s 9 seg
      | 3 => kalachakraSign s degMilli
      | 4 =>
          let seedDir :=
            match s % 4 with
            | 0 => (0, 1)
            | 1 => (9, 0)
            | 2 => (6, 1)
            | _ => (3, 0)
          if seedDir.2 = 1 then (seedDir.1 + seg) % 12
          else vargaModSub12 seedDir.1 seg
      | 5 => parivrittiCyclicSign s 9 seg
      | 6 => parivrittiAlternateSign s 9 seg
      | _ => vargaSign signIdx degMilli 9
  | 10 =>
      let seg := segIdx degMilli 10
      match method with
      | 2 | 3 =>
          if vargaEvenSign s then
            let v := vargaModSub12 s (seg + 8)
            if method = 2 then vargaModSub12 v 8 else v
          else (s + seg) % 12
      | 4 => parivrittiCyclicSign s 10 seg
      | 5 => parivrittiEvenReverseSign s 10 seg
      | 6 => parivrittiAlternateSign s 10 seg
      | _ => vargaSign signIdx degMilli 10
  | 11 =>
      let seg := segIdx degMilli 11
      match method with
      | 2 =>
          let r := (12 - s + seg) % 12
          vargaModSub12 11 r
      | 3 => parivrittiCyclicSign s 11 seg
      | 4 => parivrittiEvenReverseSign s 11 seg
      | 5 => parivrittiAlternateSign s 11 seg
      | _ => vargaSign signIdx degMilli 11
  | 12 =>
      let seg := segIdx degMilli 12
      match method with
      | 2 => if vargaEvenSign s then vargaModSub12 s seg else (s + seg) % 12
      | 3 => parivrittiCyclicSign s 12 seg
      | 4 => parivrittiEvenReverseSign s 12 seg
      | 5 => parivrittiAlternateSign s 12 seg
      | _ => vargaSign signIdx degMilli 12
  | 16 =>
      let seg := segIdx degMilli 16
      match method with
      | 2 => parivrittiEvenReverseSign s 16 seg
      | 3 => parivrittiCyclicSign s 16 seg
      | 4 => parivrittiAlternateSign s 16 seg
      | _ => vargaSign signIdx degMilli 16
  | 20 =>
      let seg := segIdx degMilli 20
      match method with
      | 2 => parivrittiEvenReverseSign s 20 seg
      | 3 => parivrittiCyclicSign s 20 seg
      | 4 => parivrittiAlternateSign s 20 seg
      | _ => vargaSign signIdx degMilli 20
  | 24 =>
      let seg := segIdx degMilli 24
      if method = 1 then vargaSign signIdx degMilli 24
      else if vargaEvenSign s then
        if method = 2 then vargaModSub12 3 seg
        else if method = 3 then (4 + seg) % 12
        else (3 + seg) % 12
      else (4 + seg) % 12
  | 27 =>
      let seg := segIdx degMilli 27
      match method with
      | 2 => parivrittiEvenReverseSign s 27 seg
      | 3 => parivrittiAlternateSign s 27 seg
      | _ => vargaSign signIdx degMilli 27
  | 30 =>
      let seg := segIdx degMilli 30
      match method with
      | 2 => parivrittiCyclicSign s 30 seg
      | 3 => (seg + s) % 12
      | 4 => parivrittiEvenReverseSign s 30 seg
      | 5 => parivrittiAlternateSign s 30 seg
      | _ => vargaSign signIdx degMilli 30
  | 40 =>
      let seg := segIdx degMilli 40
      match method with
      | 2 => parivrittiCyclicSign s 40 seg
      | 3 => parivrittiEvenReverseSign s 40 seg
      | 4 => parivrittiAlternateSign s 40 seg
      | _ => vargaSign signIdx degMilli 40
  | 45 =>
      let seg := segIdx degMilli 45
      match method with
      | 2 => parivrittiCyclicSign s 45 seg
      | 3 => parivrittiEvenReverseSign s 45 seg
      | 4 => parivrittiAlternateSign s 45 seg
      | _ => vargaSign signIdx degMilli 45
  | 60 =>
      let seg := segIdx degMilli 60
      match method with
      | 2 => seg % 12
      | 3 => parivrittiAlternateSign s 60 seg
      | 4 => if vargaEvenSign s then vargaModSub12 s seg else (s + seg) % 12
      | _ => vargaSign signIdx degMilli 60
  | 81 =>
      let seg := segIdx degMilli 81
      match method with
      | 1 => parivrittiCyclicSign s 81 seg
      | 2 => parivrittiEvenReverseSign s 81 seg
      | 3 => parivrittiAlternateSign s 81 seg
      | _ =>
          let s1 := kalachakraSign s degMilli
          let d1 := (degMilli * 9) % 30000
          kalachakraSign s1 d1
  | 108 =>
      let seg := segIdx degMilli 108
      match method with
      | 2 => parivrittiCyclicSign s 108 seg
      | 3 => parivrittiEvenReverseSign s 108 seg
      | 4 => parivrittiAlternateSign s 108 seg
      | _ => vargaSign signIdx degMilli 108
  | 144 =>
      let seg := segIdx degMilli 144
      match method with
      | 2 => parivrittiCyclicSign s 144 seg
      | 3 => parivrittiEvenReverseSign s 144 seg
      | 4 => parivrittiAlternateSign s 144 seg
      | _ => vargaSign signIdx degMilli 144
  | 150 => d150MethodSign s degMilli method
  | _ => vargaSign signIdx degMilli factor

def vargaMethodSign (signIdx degMilli factor method : Nat) : Nat :=
  vargaMethodSignRaw signIdx degMilli factor method % 12

theorem vargaMethodSign_lt_12 (signIdx degMilli factor method : Nat) :
    vargaMethodSign signIdx degMilli factor method < 12 :=
  Nat.mod_lt _ (by decide)

theorem vargaMethodSign_eq_raw {signIdx degMilli factor method : Nat}
    (h : vargaMethodSignRaw signIdx degMilli factor method < 12) :
    vargaMethodSign signIdx degMilli factor method =
      vargaMethodSignRaw signIdx degMilli factor method :=
  Nat.mod_eq_of_lt h

/-- D2 method 5 (Kashinatha) pair table `PLANET_HORA_DICT` first
component (Sun..Ketu). -/
def planetHoraPairFirst (lord : Nat) : Nat :=
  match lord % 9 with
  | 0 => 4 | 1 => 3 | 2 => 7 | 3 => 5 | 4 => 11
  | 5 => 6 | 6 => 10 | 7 => 10 | _ => 4

/-- `PLANET_HORA_DICT` second component (Sun..Ketu). -/
def planetHoraPairSecond (lord : Nat) : Nat :=
  match lord % 9 with
  | 0 => 4 | 1 => 3 | 2 => 0 | 3 => 2 | 4 => 8
  | 5 => 1 | 6 => 9 | 7 => 10 | _ => 4

theorem planetHoraPairFirst_lt_12 (lord : Nat) :
    planetHoraPairFirst lord < 12 := by
  unfold planetHoraPairFirst
  split <;> omega

theorem planetHoraPairSecond_lt_12 (lord : Nat) :
    planetHoraPairSecond lord < 12 := by
  unfold planetHoraPairSecond
  split <;> omega

/-- Final sign of D2 method 5 (Kashinatha) given a chart's positions
list `lons` (Sun..Ketu at indices 0..8, Lagna at 9) and a sign/degree.
The co-lord resolution uses the existing exact house-owner cascade
`Applicability.houseOwner`. Only the sign is modeled. -/
def kashinathaHoraSignAt (lons : List Nat) (signIdx degMilli : Nat) : Nat :=
  let s := signIdx % 12
  let lord := Applicability.houseOwner lons s
  let first := planetHoraPairFirst lord
  let second := planetHoraPairSecond lord
  let hora0 := degMilli < 15000
  let odd := s % 2 = 0
  (if odd then
      (if hora0 then first else second)
    else
      (if hora0 then second else first)) % 12

theorem kashinathaHoraSignAt_lt_12 (lons : List Nat)
    (signIdx degMilli : Nat) :
    kashinathaHoraSignAt lons signIdx degMilli < 12 :=
  Nat.mod_lt _ (by decide)

/-- Project one chart entry index through D2 method 5. `idx` is 0..8
for Sun..Ketu and 9 for Lagna, matching `Applicability.signOf`/`degOf`. -/
def d2KashinathaProjectSign (lons : List Nat) (idx : Nat) : Nat :=
  kashinathaHoraSignAt lons
    (Applicability.signOf lons idx) (Applicability.degOf lons idx)

/-- Rust `resolve_chart_method`: valid method range per factor; all
other factors use 1..4. -/
def vargaMethodMax (factor : Nat) : Nat :=
  match factor with
  | 2 | 7 | 9 | 10 => 6
  | 3 | 11 | 12 | 30 => 5
  | 16 | 20 | 40 | 45 | 60 | 81 | 108 | 144 => 4
  | 24 | 27 => 3
  | 150 => 8
  | _ => 4

theorem vargaMethodMax_bounds (factor : Nat) :
    1 ≤ vargaMethodMax factor ∧ vargaMethodMax factor ≤ 8 := by
  unfold vargaMethodMax
  split <;> omega

/-- Valid resolved method range for a factor. -/
def vargaMethodValid (factor : Nat) (method : Int) : Prop :=
  1 ≤ method ∧ method ≤ (vargaMethodMax factor : Int)

/-- Rust `resolve_chart_method`: valid enum members pass through,
anything else (`None`, negative, zero, or out of range) falls back to 1. -/
def resolveChartMethod (factor : Nat) (method : Option Int) : Nat :=
  match method with
  | none => 1
  | some m =>
      if 1 ≤ m ∧ m ≤ (vargaMethodMax factor : Int) then m.toNat else 1

theorem resolveChartMethod_none (factor : Nat) :
    resolveChartMethod factor none = 1 := rfl

theorem resolveChartMethod_valid_some {factor : Nat} {m : Int}
    (h : vargaMethodValid factor m) :
    resolveChartMethod factor (some m) = m.toNat := by
  unfold vargaMethodValid at h
  unfold resolveChartMethod
  dsimp only
  rw [ite_eq_left h]

theorem resolveChartMethod_invalid_some {factor : Nat} {m : Int}
    (h : ¬ vargaMethodValid factor m) :
    resolveChartMethod factor (some m) = 1 := by
  unfold vargaMethodValid at h
  unfold resolveChartMethod
  dsimp only
  rw [ite_eq_right h]

theorem resolveChartMethod_bounds (factor : Nat) (method : Option Int) :
    1 ≤ resolveChartMethod factor method ∧
      resolveChartMethod factor method ≤ vargaMethodMax factor ∧
      resolveChartMethod factor method ≤ 8 := by
  unfold resolveChartMethod
  cases method with
  | none =>
      dsimp only
      have h := vargaMethodMax_bounds factor
      simp; omega
  | some m =>
      dsimp only
      by_cases h : 1 ≤ m ∧ m ≤ (vargaMethodMax factor : Int)
      · rw [ite_eq_left h]
        have hnon : 0 ≤ m := by omega
        have hcast : (m.toNat : Int) = m := Int.toNat_of_nonneg hnon
        have hmax := vargaMethodMax_bounds factor
        omega
      · rw [ite_eq_right h]
        have hmax := vargaMethodMax_bounds factor
        omega

/-- Service wrapper `effective_method` from `crates/jyotish-api/src/service.rs`:
D2 with absent `chart_method` and absent `base_rasi` defaults to method
2 (traditional Parasara Le/Cn); all other requests pass `chart_method`
through unchanged. -/
def effectiveVargaMethod (factor : Nat) (chartMethod : Option Int)
    (baseRasi : Option Nat) : Option Int :=
  if factor = 2 ∧ chartMethod = none ∧ baseRasi = none then
    some 2
  else
    chartMethod

theorem effectiveVargaMethod_d2_default :
    effectiveVargaMethod 2 none none = some 2 := by
  unfold effectiveVargaMethod
  simp

theorem effectiveVargaMethod_baseRasi_some (chartMethod : Option Int)
    (b : Nat) :
    effectiveVargaMethod 2 chartMethod (some b) = chartMethod := by
  unfold effectiveVargaMethod
  simp

theorem effectiveVargaMethod_chartMethod_some (m : Int)
    (baseRasi : Option Nat) :
    effectiveVargaMethod 2 (some m) baseRasi = some m := by
  unfold effectiveVargaMethod
  simp

theorem effectiveVargaMethod_not_two (factor : Nat) (hf : factor ≠ 2)
    (chartMethod : Option Int) (baseRasi : Option Nat) :
    effectiveVargaMethod factor chartMethod baseRasi = chartMethod := by
  unfold effectiveVargaMethod
  simp [hf]

/-- Resolved method actually used by the service `divisional_block`
for a request. -/
def serviceResolvedVargaMethod (factor : Nat) (chartMethod : Option Int)
    (baseRasi : Option Nat) : Nat :=
  resolveChartMethod factor
    (effectiveVargaMethod factor chartMethod baseRasi)

theorem serviceResolvedVargaMethod_d2_default :
    serviceResolvedVargaMethod 2 none none = 2 := by
  unfold serviceResolvedVargaMethod
  rw [effectiveVargaMethod_d2_default]
  unfold resolveChartMethod vargaMethodMax
  dsimp only
  decide

/-- `chart_method` request-key precedence in `parse_varga_options`:
a non-null `chart_method` is used; otherwise `method` is consulted.
`none` represents an absent or JSON-null field. -/
def requestedChartMethod (chartMethodField methodField : Option Int) :
    Option Int :=
  match chartMethodField with
  | some m => some m
  | none => methodField

theorem requestedChartMethod_precedence (m : Int)
    (methodField : Option Int) :
    requestedChartMethod (some m) methodField = some m := rfl

theorem requestedChartMethod_fallback (methodField : Option Int) :
    requestedChartMethod none methodField = methodField := rfl

/-- `project_custom` sign mirror (`custom_divisional_chart` over
`utils.__varga_non_cyclic`). `baseRasi = none` selects cyclic counting;
`some 0` seeds from Aries; any other `some _` seeds from the sign
itself. The chart-method offset table and the even-sign
`count_from_end_of_sign` reversal follow Rust exactly (with
`chartMethod.toNat` matching the Rust positive match arms and sending
zero/negative/large values to the default arm). -/
def customVargaSign (signIdx degMilli factor : Nat) (chartMethod : Int)
    (baseRasi : Option Nat) (countFromEnd : Bool) : Nat :=
  let s := signIdx % 12
  match baseRasi with
  | none =>
      parivrittiCyclicSign s factor (segIdx degMilli factor)
  | some b =>
      let seg := segIdx degMilli factor
      let seed := if b = 0 then 0 else s
      let even := vargaEvenSign s
      let fixed := vargaFixedSign s
      let dual := vargaDualSign s
      let earth := vargaEarthSign s
      let air := vargaAirSign s
      let water := vargaWaterSign s
      let m := chartMethod.toNat
      let start :=
        if m = 1 then (if even then seed + 6 else seed)
        else if m = 2 then (if even then seed + 8 else seed)
        else if m = 3 then (if even then seed + 4 else seed)
        else if m = 4 then (if even then seed + 10 else seed)
        else if m = 5 then (if even then seed + 2 else seed)
        else if m = 6 then
          (if fixed then seed + 4 else if dual then seed + 8 else seed)
        else if m = 7 then
          (if fixed then seed + 8 else if dual then seed + 4 else seed)
        else if m = 8 then
          (if earth then seed + 3
           else if air then seed + 6
           else if water then seed + 9 else seed)
        else if m = 9 then
          (if earth then seed + 9
           else if air then seed + 6
           else if water then seed + 3 else seed)
        else seed
      if countFromEnd && even then
        vargaModSub12 (vargaModSub12 (start % 12) (factor - 1)) seg
      else
        ((start % 12) + seg) % 12

theorem customVargaSign_lt_12 (signIdx degMilli factor : Nat)
    (chartMethod : Int) (baseRasi : Option Nat) (countFromEnd : Bool) :
    customVargaSign signIdx degMilli factor chartMethod baseRasi
      countFromEnd < 12 := by
  unfold customVargaSign
  split
  · exact parivrittiCyclicSign_lt_12 _ _ _
  · dsimp only
    split
    · exact vargaModSub12_lt_12 _ _
    · exact Nat.mod_lt _ (by decide)

theorem customVargaSign_none (signIdx degMilli factor : Nat)
    (chartMethod : Int) (countFromEnd : Bool) :
    customVargaSign signIdx degMilli factor chartMethod none countFromEnd =
      parivrittiCyclicSign (signIdx % 12) factor
        (segIdx degMilli factor) := by
  unfold customVargaSign
  rfl



theorem vargaEvenSign_eq_true (s : Nat) :
    vargaEvenSign s = true ↔ (s % 12) % 2 = 1 := by
  unfold vargaEvenSign; exact beq_iff_eq

theorem vargaFixedSign_eq_true (s : Nat) :
    vargaFixedSign s = true ↔ (s % 12) % 3 = 1 := by
  unfold vargaFixedSign; exact beq_iff_eq

theorem vargaDualSign_eq_true (s : Nat) :
    vargaDualSign s = true ↔ (s % 12) % 3 = 2 := by
  unfold vargaDualSign; exact beq_iff_eq

theorem vargaEarthSign_eq_true (s : Nat) :
    vargaEarthSign s = true ↔ (s % 12) % 4 = 1 := by
  unfold vargaEarthSign; exact beq_iff_eq

theorem vargaAirSign_eq_true (s : Nat) :
    vargaAirSign s = true ↔ (s % 12) % 4 = 2 := by
  unfold vargaAirSign; exact beq_iff_eq

theorem vargaWaterSign_eq_true (s : Nat) :
    vargaWaterSign s = true ↔ (s % 12) % 4 = 3 := by
  unfold vargaWaterSign; exact beq_iff_eq

theorem mod12_two_s_add (s k : Nat) :
    (2 * s + k) % 12 = (2 * (s % 12) + k) % 12 := by
  have h := Nat.mod_add_div s 12
  have h2 : 2 * s = 2 * (s % 12) + 24 * (s / 12) := by omega
  rw [h2]
  omega

theorem parivrittiEvenReverseSign_two_eq_d2Sign {s seg : Nat} (hseg : seg < 2) :
    parivrittiEvenReverseSign s 2 seg = d2Sign (s % 12) seg := by
  have hbase : (s / 2) * 2 * 2 = 2 * s - 2 * (s % 2) := by
    have h := Nat.div_add_mod s 2
    have hr : s % 2 = 0 ∨ s % 2 = 1 := by omega
    rcases hr with hr | hr <;> omega
  have hsegc : seg = 0 ∨ seg = 1 := by omega
  rcases hsegc with rfl | rfl
  · by_cases hs : s % 2 = 0
    · have hs12 : (s % 12) % 2 = 0 := by omega
      unfold parivrittiEvenReverseSign d2Sign
      dsimp only
      rw [ite_eq_left hs, ite_eq_left hs12]
      have hinner : (s / 2) * 2 * 2 + 0 = 2 * s + 0 := by omega
      rw [hinner]
      exact mod12_two_s_add s 0
    · have hs12 : (s % 12) % 2 ≠ 0 := by omega
      unfold parivrittiEvenReverseSign d2Sign
      dsimp only
      rw [ite_eq_right hs, ite_eq_right hs12]
      rw [ite_eq_left (rfl : (0 : Nat) = 0)]
      have hinner : (s / 2) * 2 * 2 + 2 * 2 - 1 - 0 = 2 * s + 1 := by omega
      rw [hinner]
      exact mod12_two_s_add s 1
  · by_cases hs : s % 2 = 0
    · have hs12 : (s % 12) % 2 = 0 := by omega
      unfold parivrittiEvenReverseSign d2Sign
      dsimp only
      rw [ite_eq_left hs, ite_eq_left hs12]
      have hinner : (s / 2) * 2 * 2 + 1 = 2 * s + 1 := by omega
      rw [hinner]
      exact mod12_two_s_add s 1
    · have hs12 : (s % 12) % 2 ≠ 0 := by omega
      unfold parivrittiEvenReverseSign d2Sign
      dsimp only
      rw [ite_eq_right hs, ite_eq_right hs12]
      have h10 : ¬ ((1 : Nat) = 0) := by decide
      rw [ite_eq_right h10]
      have hinner : (s / 2) * 2 * 2 + 2 * 2 - 1 - 1 = 2 * s + 0 := by omega
      rw [hinner]
      exact mod12_two_s_add s 0

theorem d3_method1_eq_vargaSign (signIdx degMilli : Nat)
    (hseg : segIdx degMilli 3 < 3) :
    (((signIdx % 12) + 4 * segIdx degMilli 3) % 12) =
      vargaSign signIdx degMilli 3 := by
  have h : segIdx degMilli 3 = 0 ∨ segIdx degMilli 3 = 1 ∨
      segIdx degMilli 3 = 2 := by omega
  rcases h with h | h | h <;> simp [h, vargaSign, d3Sign, d3Offset]

theorem d81_method1_eq_vargaSign (signIdx degMilli : Nat) :
    parivrittiCyclicSign (signIdx % 12) 81 (segIdx degMilli 81) =
      vargaSign signIdx degMilli 81 := by
  unfold parivrittiCyclicSign vargaSign d81Sign
  rfl

theorem d150MethodSign_one_eq (s degMilli : Nat) :
    d150MethodSign s degMilli 1 =
      (s % 12 + segIdx degMilli 150) % 12 := by
  unfold d150MethodSign
  dsimp only
  simp

theorem d150_method1_eq_vargaSign (signIdx degMilli : Nat) :
    d150MethodSign (signIdx % 12) degMilli 1 =
      vargaSign signIdx degMilli 150 := by
  rw [d150MethodSign_one_eq]
  simp [vargaSign, d150UniformSign]

def isStandardVargaFactor (factor : Nat) : Bool :=
  factor == 2 || (factor == 3 || (factor == 4 || (factor == 5 || (factor == 6 || (factor == 7 || (factor == 8 || (factor == 9 || (factor == 10 || (factor == 11 || (factor == 12 || (factor == 16 || (factor == 20 || (factor == 24 || (factor == 27 || (factor == 30 || (factor == 40 || (factor == 45 || (factor == 60 || (factor == 81 || (factor == 108 || (factor == 144 || (factor == 150))))))))))))))))))))))

theorem isStandardVargaFactor_bounds {factor : Nat}
    (hf : isStandardVargaFactor factor = true) :
    2 ≤ factor ∧ factor ≤ 150 := by
  unfold isStandardVargaFactor at hf
  simp only [Bool.or_eq_true, beq_iff_eq] at hf
  rcases hf with h | h | h | h | h | h | h | h | h | h | h | h | h | h |
      h | h | h | h | h | h | h | h | h <;> omega

theorem vargaMethodSign_method1_eq_vargaSign {signIdx degMilli factor : Nat}
    (hf : isStandardVargaFactor factor = true)
    (hdeg : degMilli < 30000) :
    vargaMethodSign signIdx degMilli factor 1 =
      vargaSign signIdx degMilli factor := by
  unfold isStandardVargaFactor at hf
  simp only [Bool.or_eq_true, beq_iff_eq] at hf
  rcases hf with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl |
      rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl
  · -- D2
    simp only [vargaMethodSign, vargaMethodSignRaw, vargaSign]
    rw [Nat.mod_eq_of_lt (parivrittiEvenReverseSign_lt_12 _ _ _)]
    have h := parivrittiEvenReverseSign_two_eq_d2Sign (s := signIdx % 12)
      (seg := segIdx degMilli 2) (segIdx_lt_factor hdeg (by decide : 0 < 2))
    simpa using h
  · -- D3
    simp only [vargaMethodSign, vargaMethodSignRaw]
    rw [Nat.mod_mod]
    exact d3_method1_eq_vargaSign signIdx degMilli
      (segIdx_lt_factor hdeg (by decide : 0 < 3))
  · -- D4
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 4)
  · -- D5
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 5)
  · -- D6
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 6)
  · -- D7
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 7)
  · -- D8
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 8)
  · -- D9
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 9)
  · -- D10
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 10)
  · -- D11
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 11)
  · -- D12
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 12)
  · -- D16
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 16)
  · -- D20
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 20)
  · -- D24 (method 1 takes the default branch)
    simp only [vargaMethodSign, vargaMethodSignRaw]
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 24)
  · -- D27
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 27)
  · -- D30
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 30)
  · -- D40
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 40)
  · -- D45
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 45)
  · -- D60
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 60)
  · -- D81
    simp only [vargaMethodSign, vargaMethodSignRaw]
    rw [Nat.mod_eq_of_lt (parivrittiCyclicSign_lt_12 _ _ _)]
    exact d81_method1_eq_vargaSign signIdx degMilli
  · -- D108
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 108)
  · -- D144
    unfold vargaMethodSign vargaMethodSignRaw vargaSign
    exact Nat.mod_eq_of_lt (vargaSign_lt_12 signIdx degMilli 144)
  · -- D150
    simp only [vargaMethodSign, vargaMethodSignRaw]
    rw [Nat.mod_eq_of_lt (d150MethodSign_lt_12 _ _ _)]
    exact d150_method1_eq_vargaSign signIdx degMilli

theorem vargaMethodSign_d2_method2_eq_parasara (signIdx degMilli : Nat) :
    vargaMethodSign signIdx degMilli 2 2 =
      d2ParasaraSign (signIdx % 12) (segIdx degMilli 2) := by
  unfold vargaMethodSign vargaMethodSignRaw
  dsimp only
  exact Nat.mod_eq_of_lt (d2ParasaraSign_lt_12 _ _)

theorem vargaMethodSign_d2_method5_static_eq_parasara
    (signIdx degMilli : Nat) :
    vargaMethodSign signIdx degMilli 2 5 =
      d2ParasaraSign (signIdx % 12) (segIdx degMilli 2) := by
  unfold vargaMethodSign vargaMethodSignRaw
  dsimp only
  exact Nat.mod_eq_of_lt (d2ParasaraSign_lt_12 _ _)

/-- D2 method 1 (Uma Shambhu) and method 2 (Parasara Le/Cn) genuinely
differ: Aries 16° gives Taurus (1) vs Cancer (3). -/
example : vargaMethodSign 0 16000 2 1 = 1 := by decide
example : vargaMethodSign 0 16000 2 2 = 3 := by decide
example : vargaMethodSign 0 16000 2 5 = 3 := by decide
example : vargaMethodSign 0 10000 2 2 = 4 := by decide
example : d150MethodSign 3 12345 8 = 4 := by decide

def vargaStandardRoute (factor : Nat) (chartMethod : Option Int)
    (baseRasi : Option Nat) : Bool :=
  isStandardVargaFactor factor &&
    (match baseRasi with | none => true | some _ => false) &&
    (match chartMethod with | none => true | some m => decide (0 < m))

def vargaDispatchSign (signIdx degMilli factor : Nat)
    (chartMethod : Option Int) (baseRasi : Option Nat)
    (countFromEnd : Bool) : Nat :=
  if factor ≤ 1 ∨ 300 < factor then
    signIdx % 12
  else if vargaStandardRoute factor chartMethod baseRasi then
    vargaMethodSign signIdx degMilli factor
      (resolveChartMethod factor chartMethod)
  else
    customVargaSign signIdx degMilli factor
      (match chartMethod with | none => 0 | some m => m)
      baseRasi countFromEnd

theorem vargaDispatchSign_lt_12 (signIdx degMilli factor : Nat)
    (chartMethod : Option Int) (baseRasi : Option Nat)
    (countFromEnd : Bool) :
    vargaDispatchSign signIdx degMilli factor chartMethod baseRasi
      countFromEnd < 12 := by
  unfold vargaDispatchSign
  by_cases h : factor ≤ 1 ∨ 300 < factor
  · rw [ite_eq_left h]
    exact Nat.mod_lt _ (by decide)
  · rw [ite_eq_right h]
    by_cases hr : vargaStandardRoute factor chartMethod baseRasi = true
    · rw [ite_eq_left hr]
      exact vargaMethodSign_lt_12 _ _ _ _
    · rw [ite_eq_right hr]
      exact customVargaSign_lt_12 _ _ _ _ _ _

theorem vargaDispatchSign_identity_low (signIdx degMilli factor : Nat)
    (chartMethod : Option Int) (baseRasi : Option Nat)
    (countFromEnd : Bool) (hf : factor ≤ 1) :
    vargaDispatchSign signIdx degMilli factor chartMethod baseRasi
      countFromEnd = signIdx % 12 := by
  unfold vargaDispatchSign
  rw [ite_eq_left (Or.inl hf)]

theorem vargaDispatchSign_identity_high (signIdx degMilli factor : Nat)
    (chartMethod : Option Int) (baseRasi : Option Nat)
    (countFromEnd : Bool) (hf : 300 < factor) :
    vargaDispatchSign signIdx degMilli factor chartMethod baseRasi
      countFromEnd = signIdx % 12 := by
  unfold vargaDispatchSign
  rw [ite_eq_left (Or.inr hf)]

theorem vargaStandardRoute_none_none {factor : Nat}
    (hf : isStandardVargaFactor factor = true) :
    vargaStandardRoute factor none none = true := by
  unfold vargaStandardRoute
  simp [hf]

theorem vargaDispatchSign_default_eq_vargaSign {signIdx degMilli factor : Nat}
    (hf : isStandardVargaFactor factor = true) (hdeg : degMilli < 30000) :
    vargaDispatchSign signIdx degMilli factor none none false =
      vargaSign signIdx degMilli factor := by
  have hb := isStandardVargaFactor_bounds hf
  unfold vargaDispatchSign
  have hnot : ¬ (factor ≤ 1 ∨ 300 < factor) := by omega
  rw [ite_eq_right hnot]
  rw [ite_eq_left (vargaStandardRoute_none_none hf)]
  unfold resolveChartMethod
  dsimp only
  exact vargaMethodSign_method1_eq_vargaSign hf hdeg

theorem vargaStandardRoute_baseSome_false (factor : Nat)
    (chartMethod : Option Int) (b : Nat) :
    vargaStandardRoute factor chartMethod (some b) = false := by
  unfold vargaStandardRoute
  simp

theorem vargaStandardRoute_chartMethod_zero_false (factor : Nat)
    (baseRasi : Option Nat) :
    vargaStandardRoute factor (some 0) baseRasi = false := by
  unfold vargaStandardRoute
  simp

theorem customVargaSign_baseZero_method0_false (signIdx degMilli factor : Nat) :
    customVargaSign signIdx degMilli factor 0 (some 0) false =
      segIdx degMilli factor % 12 := by
  unfold customVargaSign
  simp

theorem customVargaSign_baseNonzero_method0_false {signIdx degMilli factor b : Nat}
    (hb : b ≠ 0) :
    customVargaSign signIdx degMilli factor 0 (some b) false =
      ((signIdx % 12) + segIdx degMilli factor) % 12 := by
  unfold customVargaSign
  simp [hb]

theorem customVargaSign_odd_countFromEnd_eq {signIdx degMilli factor : Nat}
    {chartMethod : Int} {baseRasi : Option Nat}
    (hodd : vargaEvenSign (signIdx % 12) = false) :
    customVargaSign signIdx degMilli factor chartMethod baseRasi true =
      customVargaSign signIdx degMilli factor chartMethod baseRasi false := by
  unfold customVargaSign
  revert hodd
  split
  · intro _; rfl
  · dsimp only
    intro hodd
    simp [hodd]

theorem customVargaSign_even_countFromEnd_baseZero
    {signIdx degMilli factor b : Nat} (hb : b ≠ 0)
    (heven : vargaEvenSign (signIdx % 12) = true) :
    customVargaSign signIdx degMilli factor 0 (some b) true =
      vargaModSub12
        (vargaModSub12 (signIdx % 12) (factor - 1))
        (segIdx degMilli factor) := by
  unfold customVargaSign
  simp [hb, heven]

theorem requestedChartMethod_none_none :
    requestedChartMethod none none = none := rfl

theorem requestedChartMethod_null_fallbacks (m : Int) :
    requestedChartMethod none (some m) = some m := rfl

def isD2KashinathaPath (factor : Nat) (chartMethod : Option Int)
    (baseRasi : Option Nat) : Prop :=
  factor = 2 ∧ baseRasi = none ∧
    (match chartMethod with | none => False | some m => 0 < m) ∧
    resolveChartMethod 2 chartMethod = 5

theorem vargaMethodMax_two : vargaMethodMax 2 = 6 := rfl

theorem vargaMethodMax_two_int : (vargaMethodMax 2 : Int) = 6 := by
  rw [vargaMethodMax_two]; rfl

theorem resolveChartMethod_two_eq_five_iff (m : Int) :
    resolveChartMethod 2 (some m) = 5 ↔ m = 5 := by
  unfold resolveChartMethod
  dsimp only
  rw [vargaMethodMax_two_int]
  by_cases h : 1 ≤ m ∧ m ≤ 6
  · rw [ite_eq_left h]
    constructor
    · intro hm
      have hnon : 0 ≤ m := by omega
      have hcast : (m.toNat : Int) = m := Int.toNat_of_nonneg hnon
      have h5 : (m.toNat : Int) = (5 : Int) := by rw [hm]; rfl
      omega
    · intro hm
      subst hm
      decide
  · rw [ite_eq_right h]
    constructor
    · intro h15
      omega
    · intro hm
      subst hm
      exact absurd (by decide : 1 ≤ (5 : Int) ∧ (5 : Int) ≤ 6) h

theorem isD2KashinathaPath_some5_none :
    isD2KashinathaPath 2 (some 5) none := by
  unfold isD2KashinathaPath
  refine ⟨rfl, rfl, by decide, ?_⟩
  unfold resolveChartMethod
  dsimp only
  rw [vargaMethodMax_two_int]
  decide

theorem isD2KashinathaPath_baseSome_false (factor : Nat)
    (chartMethod : Option Int) (b : Nat) :
    ¬ isD2KashinathaPath factor chartMethod (some b) := by
  unfold isD2KashinathaPath
  simp

theorem isD2KashinathaPath_iff (factor : Nat) (chartMethod : Option Int)
    (baseRasi : Option Nat) :
    isD2KashinathaPath factor chartMethod baseRasi ↔
      factor = 2 ∧ baseRasi = none ∧ chartMethod = some 5 := by
  unfold isD2KashinathaPath
  constructor
  · intro h
    rcases h with ⟨hf, hb, hpos, hres⟩
    cases chartMethod with
    | none =>
        simp [resolveChartMethod] at hres
    | some m =>
        have hm : m = 5 := (resolveChartMethod_two_eq_five_iff m).mp hres
        subst hm
        exact ⟨hf, hb, rfl⟩
  · intro h
    rcases h with ⟨rfl, rfl, rfl⟩
    refine ⟨rfl, rfl, by decide, ?_⟩
    unfold resolveChartMethod
    dsimp only
    rw [vargaMethodMax_two_int]
    decide

-- D11 method samples from Rust `d11_method5_and_method_ranges_and_d2_kashinatha_full_chart`
-- (Aries 16° synthetic: methods 1..5 give 5, 6, 5, 5, 5).
example : vargaMethodSign 0 16000 11 1 = 5 := by decide
example : vargaMethodSign 0 16000 11 2 = 6 := by decide
example : vargaMethodSign 0 16000 11 3 = 5 := by decide
example : vargaMethodSign 0 16000 11 4 = 5 := by decide
example : vargaMethodSign 0 16000 11 5 = 5 := by decide

-- Method range resolution samples from the Rust tests:
-- D11 out-of-range method 9 falls back to 1; D9 6, D11 5, D27 3, D81 4 valid;
-- D27 method 4 falls back to 1.
example : resolveChartMethod 11 (some 9) = 1 := by decide
example : resolveChartMethod 9 (some 6) = 6 := by decide
example : resolveChartMethod 11 (some 5) = 5 := by decide
example : resolveChartMethod 27 (some 3) = 3 := by decide
example : resolveChartMethod 27 (some 4) = 1 := by decide
example : resolveChartMethod 81 (some 4) = 4 := by decide
example : resolveChartMethod 2 none = 1 := by decide
example : resolveChartMethod 2 (some 2) = 2 := by decide
example : effectiveVargaMethod 2 none none = some 2 := by decide
example : serviceResolvedVargaMethod 2 none none = 2 := by decide
example : vargaDispatchSign 0 16000 11 none none false =
    vargaMethodSign 0 16000 11 1 := by decide
example : customVargaSign 1 10000 13 2 (some 1) true =
    customVargaSign 1 10000 13 2 (some 1) true := by decide
example : customVargaSign 0 10000 13 1 none false = (0 + segIdx 10000 13) % 12 := by
  decide

-- Synthetic D2 method-5 Kashinatha sample from the Rust test: Lagna and
-- planets in signs 0..8 at 10° map to [7,7,1,5,3,4,2,6,4,11].
def synthKashinathaLons : List Nat :=
  [10000, 40000, 70000, 100000, 130000, 160000, 190000, 220000, 250000, 10000]

example :
    [d2KashinathaProjectSign synthKashinathaLons 9,
     d2KashinathaProjectSign synthKashinathaLons 0,
     d2KashinathaProjectSign synthKashinathaLons 1,
     d2KashinathaProjectSign synthKashinathaLons 2,
     d2KashinathaProjectSign synthKashinathaLons 3,
     d2KashinathaProjectSign synthKashinathaLons 4,
     d2KashinathaProjectSign synthKashinathaLons 5,
     d2KashinathaProjectSign synthKashinathaLons 6,
     d2KashinathaProjectSign synthKashinathaLons 7,
     d2KashinathaProjectSign synthKashinathaLons 8] =
    [7, 7, 1, 5, 3, 4, 2, 6, 4, 11] := by decide


/-! ## 20. Bounded rational ephemeris model and JD-anchored dasha rows

This section is an *abstract exact-rational model*, NOT a proof of Swiss
Ephemeris values and not a model of IEEE-754 f64 evaluation. Rational JD
instants are stored as integer ticks at a fixed denominator
`jdTicksPerDay = 1e9` (1 tick = 1e-9 day, matching the nano-day scale
already used in §16); the decimal/conversion is exact in `RationalJd.toRat`.
The ephemeris is an arbitrary integer-milli-degree function of rational JD
together with explicit hypotheses (monotonicity, upper Lipschitz rate,
lower slope bound, and an error bound against a true function). Conditional
theorems establish threshold-crossing existence and bracketing, exact
crossing uniqueness under strict monotonicity, error-bound value/order
statements, and crossing-time sensitivity under a positive lower slope.
JD-anchored row/boundary arithmetic mirrors the mean/savana `years * days`
boundary offsets in `crates/jyotish-dashas/src/lib.rs` in exact ticks;
true-sidereal Sun-arc crossing, sunrise-dependent savana years, f64
rounding, and actual Swiss/True ephemeris outputs remain unmodeled. -/

/-- Fixed rational denominator for JD instants: nano-days per day. -/
def jdTicksPerDay : Nat := nanoScale

/-- A rational JD instant `ticks / jdTicksPerDay` (exact rational day). -/
structure RationalJd where
  ticks : Int
  deriving DecidableEq, Repr

theorem RationalJd.ext {a b : RationalJd} (h : a.ticks = b.ticks) : a = b := by
  cases a
  cases b
  simp_all

/-- Exact rational day representation of a tick instant (definitional
witness that the model is rational, not floating point). -/
def RationalJd.toRat (t : RationalJd) : Rat :=
  Rat.divInt t.ticks (Int.ofNat jdTicksPerDay)

def RationalJd.le (a b : RationalJd) : Prop := a.ticks ≤ b.ticks
def RationalJd.lt (a b : RationalJd) : Prop := a.ticks < b.ticks

def RationalJd.addTicks (t : RationalJd) (k : Int) : RationalJd :=
  ⟨t.ticks + k⟩

def RationalJd.addNanoTicks (t : RationalJd) (k : Nat) : RationalJd :=
  ⟨t.ticks + (k : Int)⟩

def RationalJd.subNanoTicks (t : RationalJd) (k : Nat) : RationalJd :=
  ⟨t.ticks - (k : Int)⟩

theorem intCast_nonneg_nat (n : Nat) : (0 : Int) ≤ (n : Int) :=
  Int.natCast_nonneg n

theorem RationalJd.addNanoTicks_ticks (t : RationalJd) (k : Nat) :
    (t.addNanoTicks k).ticks = t.ticks + (k : Int) := rfl

theorem RationalJd.addNanoTicks_zero (t : RationalJd) :
    t.addNanoTicks 0 = t := by
  apply RationalJd.ext
  unfold RationalJd.addNanoTicks
  simp

theorem RationalJd.le_addNanoTicks (t : RationalJd) (k : Nat) :
    t.ticks ≤ (t.addNanoTicks k).ticks := by
  unfold RationalJd.addNanoTicks
  dsimp only
  have hk : (0 : Int) ≤ (k : Int) := intCast_nonneg_nat k
  omega

theorem RationalJd.addTicks_subTicks (t : RationalJd) (k : Int) :
    (t.addTicks k).addTicks (-k) = t := by
  apply RationalJd.ext
  unfold RationalJd.addTicks
  dsimp only
  omega

/-- Mean/savana seed-start anchor in exact JD ticks:
`birth - boundaryOffsetNano(yearsNano)` (unfloored rational value is
truncated to nano-day ticks by the §16 offset function). -/
def DashaYearMode.startJdNano (m : DashaYearMode) (birth : RationalJd)
    (yearsNano : Nat) : RationalJd :=
  ⟨birth.ticks - (m.boundaryOffsetNano yearsNano : Int)⟩

/-- Mean/savana period-end anchor: `start + boundaryOffsetNano(yearsNano)`. -/
def DashaYearMode.endJdNano (m : DashaYearMode) (start : RationalJd)
    (yearsNano : Nat) : RationalJd :=
  ⟨start.ticks + (m.boundaryOffsetNano yearsNano : Int)⟩

theorem DashaYearMode.startJdNano_le_birth (m : DashaYearMode)
    (birth : RationalJd) (yearsNano : Nat) :
    (m.startJdNano birth yearsNano).ticks ≤ birth.ticks := by
  unfold startJdNano
  dsimp only
  have hoff : (0 : Int) ≤ (m.boundaryOffsetNano yearsNano : Int) :=
    intCast_nonneg_nat _
  omega

theorem DashaYearMode.endJdNano_ge_start (m : DashaYearMode)
    (start : RationalJd) (yearsNano : Nat) :
    start.ticks ≤ (m.endJdNano start yearsNano).ticks := by
  unfold endJdNano
  dsimp only
  have hoff : (0 : Int) ≤ (m.boundaryOffsetNano yearsNano : Int) :=
    intCast_nonneg_nat _
  omega

theorem DashaYearMode.endJdNano_startJdNano (m : DashaYearMode)
    (birth : RationalJd) (yearsNano : Nat) :
    m.endJdNano (m.startJdNano birth yearsNano) yearsNano = birth := by
  apply RationalJd.ext
  unfold endJdNano startJdNano
  dsimp only
  omega

theorem DashaYearMode.startJdNano_endJdNano (m : DashaYearMode)
    (start : RationalJd) (yearsNano : Nat) :
    m.startJdNano (m.endJdNano start yearsNano) yearsNano = start := by
  apply RationalJd.ext
  unfold startJdNano endJdNano
  dsimp only
  omega

theorem DashaYearMode.endJdNano_wholeYears_eq (m : DashaYearMode)
    (start : RationalJd) (k : Nat) :
    m.endJdNano start (k * nanoScale) =
      ⟨start.ticks + ((k * m.daysNano : Nat) : Int)⟩ := by
  unfold endJdNano
  rw [m.boundaryOffsetNano_wholeYears k]

theorem DashaYearMode.startJdNano_wholeYears_eq (m : DashaYearMode)
    (birth : RationalJd) (k : Nat) :
    m.startJdNano birth (k * nanoScale) =
      ⟨birth.ticks - ((k * m.daysNano : Nat) : Int)⟩ := by
  unfold startJdNano
  rw [m.boundaryOffsetNano_wholeYears k]

theorem DashaYearMode.endJdNano_wholeYears_lt (m : DashaYearMode)
    (start : RationalJd) {k : Nat} (hk : 0 < k) :
    start.ticks < (m.endJdNano start (k * nanoScale)).ticks := by
  rw [m.endJdNano_wholeYears_eq]
  have hdays := m.daysNano_pos
  have hpos : 0 < k * m.daysNano := Nat.mul_pos hk hdays
  dsimp only
  have hc : (0 : Int) < ((k * m.daysNano : Nat) : Int) := by
    exact_mod_cast hpos
  omega

theorem DashaYearMode.startJdNano_anti_mono (m : DashaYearMode)
    (birth : RationalJd) {a b : Nat} (h : a ≤ b) :
    (m.startJdNano birth b).ticks ≤ (m.startJdNano birth a).ticks := by
  unfold startJdNano
  dsimp only
  have hm := m.boundaryOffsetNano_mono h
  have hmI : (m.boundaryOffsetNano a : Int) ≤
      (m.boundaryOffsetNano b : Int) := by
    exact_mod_cast hm
  omega

theorem DashaYearMode.endJdNano_mono (m : DashaYearMode)
    (start : RationalJd) {a b : Nat} (h : a ≤ b) :
    (m.endJdNano start a).ticks ≤ (m.endJdNano start b).ticks := by
  unfold endJdNano
  dsimp only
  have hm := m.boundaryOffsetNano_mono h
  have hmI : (m.boundaryOffsetNano a : Int) ≤
      (m.boundaryOffsetNano b : Int) := by
    exact_mod_cast hm
  omega

/-- A JD-anchored dasha row span. -/
structure JdDashaRow where
  startJd : RationalJd
  endJd : RationalJd
  deriving DecidableEq, Repr

/-- Successive rows generated by advancing a cursor through `endJdNano`
for each duration in nano-years (the abstract mean/savana row chain). -/
def DashaYearMode.dashaRows (m : DashaYearMode) (start : RationalJd) :
    List Nat → List JdDashaRow
  | [] => []
  | d :: ds =>
      { startJd := start, endJd := m.endJdNano start d } ::
        m.dashaRows (m.endJdNano start d) ds

/-- Adjacent row boundary equality. -/
def JdRowsContiguous : List JdDashaRow → Prop
  | [] => True
  | [_] => True
  | a :: b :: rest => a.endJd = b.startJd ∧ JdRowsContiguous (b :: rest)

/-- No later row starts before an earlier row ends. -/
def JdRowsNonOverlapping : List JdDashaRow → Prop
  | [] => True
  | r :: rest =>
      (∀ s ∈ rest, r.endJd.ticks ≤ s.startJd.ticks) ∧
        JdRowsNonOverlapping rest

theorem DashaYearMode.dashaRows_length (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat) :
    (m.dashaRows start ds).length = ds.length := by
  induction ds generalizing start with
  | nil => rfl
  | cons d ds ih =>
      simp [DashaYearMode.dashaRows, ih]

theorem DashaYearMode.dashaRows_contiguous (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat) :
    JdRowsContiguous (m.dashaRows start ds) := by
  induction ds generalizing start with
  | nil => simp [DashaYearMode.dashaRows, JdRowsContiguous]
  | cons d ds ih =>
      cases ds with
      | nil => simp [DashaYearMode.dashaRows, JdRowsContiguous]
      | cons d2 ds2 =>
          simp only [DashaYearMode.dashaRows, JdRowsContiguous]
          exact ⟨trivial, ih (m.endJdNano start d)⟩

theorem DashaYearMode.dashaRows_start_le_end (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat) :
    ∀ r ∈ m.dashaRows start ds,
      r.startJd.ticks ≤ r.endJd.ticks := by
  induction ds generalizing start with
  | nil => simp [DashaYearMode.dashaRows]
  | cons d ds ih =>
      intro r hr
      simp only [DashaYearMode.dashaRows, List.mem_cons] at hr
      rcases hr with rfl | hr
      · exact m.endJdNano_ge_start start d
      · exact ih (m.endJdNano start d) r hr

theorem DashaYearMode.dashaRows_start_ge_initial (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat) :
    ∀ r ∈ m.dashaRows start ds,
      start.ticks ≤ r.startJd.ticks := by
  induction ds generalizing start with
  | nil => simp [DashaYearMode.dashaRows]
  | cons d ds ih =>
      intro r hr
      simp only [DashaYearMode.dashaRows, List.mem_cons] at hr
      rcases hr with rfl | hr
      · exact Int.le_refl start.ticks
      · have h1 := m.endJdNano_ge_start start d
        have h2 := ih (m.endJdNano start d) r hr
        omega

theorem DashaYearMode.dashaRows_nonoverlapping (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat) :
    JdRowsNonOverlapping (m.dashaRows start ds) := by
  induction ds generalizing start with
  | nil => simp [DashaYearMode.dashaRows, JdRowsNonOverlapping]
  | cons d ds ih =>
      cases ds with
      | nil => simp [DashaYearMode.dashaRows, JdRowsNonOverlapping]
      | cons d2 ds2 =>
          simp only [DashaYearMode.dashaRows, JdRowsNonOverlapping]
          constructor
          · intro s hs
            exact m.dashaRows_start_ge_initial (m.endJdNano start d)
              (d2 :: ds2) s hs
          · exact ih (m.endJdNano start d)

theorem DashaYearMode.dashaRows_positive_lengths (m : DashaYearMode)
    (start : RationalJd) (ds : List Nat)
    (hpos : ∀ d ∈ ds, 0 < m.boundaryOffsetNano d) :
    ∀ r ∈ m.dashaRows start ds,
      r.startJd.ticks < r.endJd.ticks := by
  induction ds generalizing start with
  | nil => simp [DashaYearMode.dashaRows]
  | cons d ds ih =>
      intro r hr
      simp only [DashaYearMode.dashaRows, List.mem_cons] at hr
      rcases hr with rfl | hr
      · unfold JdDashaRow.endJd DashaYearMode.endJdNano
        -- structure projection / let; need unfold? try
        dsimp only [DashaYearMode.endJdNano]
        have hd : 0 < m.boundaryOffsetNano d := hpos d (by simp)
        have : (0 : Int) < (m.boundaryOffsetNano d : Int) := by
          exact_mod_cast hd
        omega
      · exact ih (m.endJdNano start d)
          (fun x hx => hpos x (by simp [hx])) r hr

/-- Row arithmetic: a row's duration in ticks is exactly its boundary
offset converted to `Int`. -/
def JdDashaRow.durationTicks (r : JdDashaRow) : Int :=
  r.endJd.ticks - r.startJd.ticks

theorem DashaYearMode.dashaRows_duration_eq_offset (m : DashaYearMode)
    (start : RationalJd) (d : Nat) (ds : List Nat) :
    (m.dashaRows start (d :: ds)).head?.map JdDashaRow.durationTicks =
      some ((m.boundaryOffsetNano d : Int)) := by
  simp [DashaYearMode.dashaRows, JdDashaRow.durationTicks,
    DashaYearMode.endJdNano]
  omega

/-- A row contains an instant when the instant lies in its closed
`[start, end]` tick interval. -/
def JdDashaRow.contains (r : JdDashaRow) (t : RationalJd) : Prop :=
  r.startJd.ticks ≤ t.ticks ∧ t.ticks ≤ r.endJd.ticks

theorem JdDashaRow.contains_start {r : JdDashaRow}
    (h : r.startJd.ticks ≤ r.endJd.ticks) : r.contains r.startJd :=
  ⟨Int.le_refl _, h⟩

theorem JdDashaRow.contains_end {r : JdDashaRow}
    (h : r.startJd.ticks ≤ r.endJd.ticks) : r.contains r.endJd :=
  ⟨h, Int.le_refl _⟩

/-- Clamp a period start to birth (birth-inclusive visualization/timeline
clamp; the runtime Vimshottari rows themselves preserve a pre-birth first
start, documented in `crates/jyotish-dashas/src/lib.rs`). -/
def clampJdStart (birth start : RationalJd) : RationalJd :=
  if start.ticks ≤ birth.ticks then birth else start

theorem clampJdStart_ge_birth (birth start : RationalJd) :
    birth.ticks ≤ (clampJdStart birth start).ticks := by
  unfold clampJdStart
  by_cases h : start.ticks ≤ birth.ticks
  · rw [ite_eq_left h]
    exact Int.le_refl _
  · rw [ite_eq_right h]
    omega

theorem clampJdStart_eq_birth {birth start : RationalJd}
    (h : start.ticks ≤ birth.ticks) :
    clampJdStart birth start = birth := by
  unfold clampJdStart
  rw [ite_eq_left h]

theorem clampJdStart_eq_start {birth start : RationalJd}
    (h : ¬ start.ticks ≤ birth.ticks) :
    clampJdStart birth start = start := by
  unfold clampJdStart
  rw [ite_eq_right h]

theorem clampJdStart_le_end {birth start end_ : RationalJd}
    (hstart : start.ticks ≤ end_.ticks) (hbirth : birth.ticks ≤ end_.ticks) :
    (clampJdStart birth start).ticks ≤ end_.ticks := by
  unfold clampJdStart
  by_cases h : start.ticks ≤ birth.ticks
  · rw [ite_eq_left h]; exact hbirth
  · rw [ite_eq_right h]; exact hstart

theorem clampJdStart_lt_end {birth start end_ : RationalJd}
    (hstart : start.ticks < end_.ticks) (hbirth : birth.ticks < end_.ticks) :
    (clampJdStart birth start).ticks < end_.ticks := by
  unfold clampJdStart
  by_cases h : start.ticks ≤ birth.ticks
  · rw [ite_eq_left h]; exact hbirth
  · rw [ite_eq_right h]; exact hstart

theorem clampJdStart_preserves_row_nonempty {birth : RationalJd}
    {r : JdDashaRow}
    (hstart : r.startJd.ticks < r.endJd.ticks)
    (hbirth : birth.ticks < r.endJd.ticks) :
    birth.ticks ≤ (clampJdStart birth r.startJd).ticks ∧
      (clampJdStart birth r.startJd).ticks < r.endJd.ticks := by
  constructor
  · exact clampJdStart_ge_birth birth r.startJd
  · exact clampJdStart_lt_end hstart hbirth

/-- Child rows built from sorted starts and a parent end: every child
except the last ends at the next child's start; the last ends at the
parent end (Rust `emit_children_from_starts` / last-child clamp shape). -/
def childRowsWithParentEnd (starts : List RationalJd) (parentEnd : RationalJd) :
    List JdDashaRow :=
  match starts with
  | [] => []
  | [s] => [{ startJd := s, endJd := parentEnd }]
  | s1 :: s2 :: rest =>
      { startJd := s1, endJd := s2 } ::
        childRowsWithParentEnd (s2 :: rest) parentEnd

/-- All rows end at the same parent end (trivially true for the empty
list; for nonempty lists the last row's end is forced to `parentEnd`). -/
def JdRowsEndAt : List JdDashaRow → RationalJd → Prop
  | [], _ => True
  | [r], parentEnd => r.endJd = parentEnd
  | _ :: rest, parentEnd => JdRowsEndAt rest parentEnd

theorem childRowsWithParentEnd_length (starts : List RationalJd)
    (parentEnd : RationalJd) :
    (childRowsWithParentEnd starts parentEnd).length = starts.length := by
  induction starts with
  | nil => rfl
  | cons s rest ih =>
      cases rest with
      | nil => rfl
      | cons s2 rest2 =>
          simp [childRowsWithParentEnd, ih]

theorem childRowsWithParentEnd_head (s : RationalJd) (rest : List RationalJd)
    (parentEnd : RationalJd) :
    ∃ h t, childRowsWithParentEnd (s :: rest) parentEnd = h :: t ∧
      h.startJd = s := by
  cases rest with
  | nil =>
      exact ⟨{ startJd := s, endJd := parentEnd }, [], rfl, rfl⟩
  | cons s2 rest2 =>
      exact ⟨{ startJd := s, endJd := s2 },
        childRowsWithParentEnd (s2 :: rest2) parentEnd, rfl, rfl⟩

theorem childRowsWithParentEnd_contiguous (starts : List RationalJd)
    (parentEnd : RationalJd) :
    JdRowsContiguous (childRowsWithParentEnd starts parentEnd) := by
  induction starts with
  | nil => simp [childRowsWithParentEnd, JdRowsContiguous]
  | cons s rest ih =>
      cases rest with
      | nil => simp [childRowsWithParentEnd, JdRowsContiguous]
      | cons s2 rest2 =>
          rcases childRowsWithParentEnd_head s2 rest2 parentEnd with
            ⟨h, t, heq, hstart⟩
          rw [show childRowsWithParentEnd (s :: s2 :: rest2) parentEnd =
            { startJd := s, endJd := s2 } ::
              childRowsWithParentEnd (s2 :: rest2) parentEnd from rfl]
          rw [heq]
          unfold JdRowsContiguous
          constructor
          · rw [hstart]
          · rw [← heq]
            exact ih

theorem childRowsWithParentEnd_endAt (starts : List RationalJd)
    (parentEnd : RationalJd) (hne : starts ≠ []) :
    JdRowsEndAt (childRowsWithParentEnd starts parentEnd) parentEnd := by
  induction starts with
  | nil => contradiction
  | cons s rest ih =>
      cases rest with
      | nil => simp [childRowsWithParentEnd, JdRowsEndAt]
      | cons s2 rest2 =>
          rcases childRowsWithParentEnd_head s2 rest2 parentEnd with
            ⟨h, t, heq, _⟩
          rw [show childRowsWithParentEnd (s :: s2 :: rest2) parentEnd =
            { startJd := s, endJd := s2 } ::
              childRowsWithParentEnd (s2 :: rest2) parentEnd from rfl]
          rw [heq]
          unfold JdRowsEndAt
          rw [← heq]
          exact ih (by simp)

theorem childRowsWithParentEnd_first_start (s : RationalJd)
    (rest : List RationalJd) (parentEnd : RationalJd) :
    (childRowsWithParentEnd (s :: rest) parentEnd).head?.map JdDashaRow.startJd =
      some s := by
  cases rest <;> rfl

/-- A bounded abstract ephemeris: the function `lon` maps rational JD
ticks to integer milli-degrees on `[a,b]`, with explicit monotonicity,
upper Lipschitz rate, lower slope bound, and a target longitude. This is
a hypothesis-carrying abstract model, not an implementation of Swiss
Ephemeris. -/
structure BoundedEphemeris where
  a : RationalJd
  b : RationalJd
  lon : RationalJd → Int
  target : Int
  lipRate : Nat
  minSlope : Nat
  a_le_b : a.ticks ≤ b.ticks
  mono : ∀ t1 t2, a.ticks ≤ t1.ticks → t1.ticks ≤ t2.ticks →
    t2.ticks ≤ b.ticks → lon t1 ≤ lon t2
  lipschitz : ∀ t1 t2, a.ticks ≤ t1.ticks → t1.ticks ≤ t2.ticks →
    t2.ticks ≤ b.ticks →
    lon t2 - lon t1 ≤ ((lipRate : Int)) * (t2.ticks - t1.ticks)
  lowerSlope : ∀ t1 t2, a.ticks ≤ t1.ticks → t1.ticks ≤ t2.ticks →
    t2.ticks ≤ b.ticks →
    ((minSlope : Int)) * (t2.ticks - t1.ticks) ≤ lon t2 - lon t1

def StrictlyIncreasingOn (f : RationalJd → Int)
    (a b : RationalJd) : Prop :=
  ∀ t1 t2, a.ticks ≤ t1.ticks → t1.ticks < t2.ticks →
    t2.ticks ≤ b.ticks → f t1 < f t2

theorem BoundedEphemeris.monotone_interval (e : BoundedEphemeris)
    {t1 t2 : RationalJd}
    (h1 : e.a.ticks ≤ t1.ticks) (h12 : t1.ticks ≤ t2.ticks)
    (h2 : t2.ticks ≤ e.b.ticks) :
    e.lon t1 ≤ e.lon t2 :=
  e.mono t1 t2 h1 h12 h2

theorem BoundedEphemeris.lipschitz_bound (e : BoundedEphemeris)
    {t1 t2 : RationalJd}
    (h1 : e.a.ticks ≤ t1.ticks) (h12 : t1.ticks ≤ t2.ticks)
    (h2 : t2.ticks ≤ e.b.ticks) :
    e.lon t2 - e.lon t1 ≤
      ((e.lipRate : Int)) * (t2.ticks - t1.ticks) :=
  e.lipschitz t1 t2 h1 h12 h2

theorem BoundedEphemeris.lowerSlope_bound (e : BoundedEphemeris)
    {t1 t2 : RationalJd}
    (h1 : e.a.ticks ≤ t1.ticks) (h12 : t1.ticks ≤ t2.ticks)
    (h2 : t2.ticks ≤ e.b.ticks) :
    ((e.minSlope : Int)) * (t2.ticks - t1.ticks) ≤
      e.lon t2 - e.lon t1 :=
  e.lowerSlope t1 t2 h1 h12 h2

/-- Predicate for the first threshold crossing of `target` in the discrete
tick grid starting at `a`: the first offset `k` whose longitude reaches
`target`, with all earlier offsets strictly below. -/
def IsFirstThresholdCrossing (f : RationalJd → Int) (a : RationalJd)
    (target : Int) (k : Nat) : Prop :=
  target ≤ f (a.addNanoTicks k) ∧
    ∀ j, j < k → f (a.addNanoTicks j) < target

/-- Discrete threshold-crossing existence: if any sampled tick in
`a, a+1, ..., a+n` has reached `target`, there is a first such offset. -/
theorem exists_first_threshold_crossing (f : RationalJd → Int)
    (a : RationalJd) (target : Int) :
    ∀ n, (∃ k, k ≤ n ∧ target ≤ f (a.addNanoTicks k)) →
      ∃ k, k ≤ n ∧ IsFirstThresholdCrossing f a target k := by
  intro n
  induction n with
  | zero =>
      intro h
      rcases h with ⟨k, hk, hpred⟩
      have hk0 : k = 0 := by omega
      subst hk0
      refine ⟨0, by omega, hpred, ?_⟩
      intro j hj
      omega
  | succ n ih =>
      intro h
      by_cases hprev : ∃ k, k ≤ n ∧ target ≤ f (a.addNanoTicks k)
      · rcases ih hprev with ⟨k, hkn, hpred, hfirst⟩
        exact ⟨k, by omega, hpred, hfirst⟩
      · rcases h with ⟨k, hk, hpred⟩
        have hk_eq : k = n + 1 := by
          by_cases hle : k ≤ n
          · exact absurd ⟨k, hle, hpred⟩ hprev
          · omega
        subst hk_eq
        refine ⟨n + 1, by omega, hpred, ?_⟩
        intro j hj
        have hj_le : j ≤ n := by omega
        have hnot : ¬ target ≤ f (a.addNanoTicks j) := by
          intro hle
          exact hprev ⟨j, hj_le, hle⟩
        exact Int.not_le.mp hnot

theorem BoundedEphemeris.threshold_crossing_exists (e : BoundedEphemeris)
    (hhi : e.target ≤ e.lon e.b) :
    ∃ k : Nat, (e.a.addNanoTicks k).ticks ≤ e.b.ticks ∧
      IsFirstThresholdCrossing e.lon e.a e.target k := by
  let n := (e.b.ticks - e.a.ticks).toNat
  have hdiff_nonneg : 0 ≤ e.b.ticks - e.a.ticks := by
    have h := e.a_le_b
    omega
  have hcast : (n : Int) = e.b.ticks - e.a.ticks :=
    Int.toNat_of_nonneg hdiff_nonneg
  have hb_eq : e.a.addNanoTicks n = e.b := by
    apply RationalJd.ext
    unfold RationalJd.addNanoTicks
    dsimp only
    omega
  have hex : ∃ k, k ≤ n ∧ e.target ≤ e.lon (e.a.addNanoTicks k) := by
    refine ⟨n, Nat.le_refl n, ?_⟩
    rw [hb_eq]
    exact hhi
  rcases exists_first_threshold_crossing e.lon e.a e.target n hex with
    ⟨k, hk, hpred, hfirst⟩
  refine ⟨k, ?_, hpred, hfirst⟩
  have hkcast : (k : Int) ≤ (n : Int) := Int.ofNat_le.mpr hk
  unfold RationalJd.addNanoTicks
  dsimp only
  omega

theorem BoundedEphemeris.threshold_crossing_bracket (e : BoundedEphemeris)
    (hhi : e.target ≤ e.lon e.b) :
    ∃ t : RationalJd, e.a.ticks ≤ t.ticks ∧ t.ticks ≤ e.b.ticks ∧
      e.target ≤ e.lon t ∧
      (t.ticks = e.a.ticks ∨
        e.lon (t.addTicks (-1)) < e.target) := by
  rcases e.threshold_crossing_exists hhi with ⟨k, hkb, hpred, hfirst⟩
  refine ⟨e.a.addNanoTicks k, ?_, hkb, hpred, ?_⟩
  · exact RationalJd.le_addNanoTicks e.a k
  · by_cases hk0 : k = 0
    · left
      subst hk0
      unfold RationalJd.addNanoTicks
      simp
    · right
      have hpos : 0 < k := by omega
      have hlt := hfirst (k - 1) (by omega)
      have hk1 : k - 1 + 1 = k := by omega
      have hcast : ((k - 1 : Nat) : Int) = (k : Int) - 1 := by omega
      have heq : (e.a.addNanoTicks k).addTicks (-1) =
          e.a.addNanoTicks (k - 1) := by
        apply RationalJd.ext
        unfold RationalJd.addTicks RationalJd.addNanoTicks
        dsimp only
        rw [hcast]
        omega
      rw [heq]
      exact hlt

theorem BoundedEphemeris.exact_crossing_unique (e : BoundedEphemeris)
    (hstrict : StrictlyIncreasingOn e.lon e.a e.b)
    {t1 t2 : RationalJd}
    (h1a : e.a.ticks ≤ t1.ticks) (h1b : t1.ticks ≤ e.b.ticks)
    (h2a : e.a.ticks ≤ t2.ticks) (h2b : t2.ticks ≤ e.b.ticks)
    (hc1 : e.lon t1 = e.target) (hc2 : e.lon t2 = e.target) :
    t1.ticks = t2.ticks := by
  by_cases h : t1.ticks = t2.ticks
  · exact h
  · by_cases hlt : t1.ticks < t2.ticks
    · have hs := hstrict t1 t2 h1a hlt h2b
      omega
    · have hgt : t2.ticks < t1.ticks := by omega
      have hs := hstrict t2 t1 h2a hgt h1b
      omega

theorem BoundedEphemeris.bracket_rate_bound (e : BoundedEphemeris)
    {l r : RationalJd}
    (hl1 : e.a.ticks ≤ l.ticks) (hlr : l.ticks ≤ r.ticks)
    (hrb : r.ticks ≤ e.b.ticks)
    (habove : e.target ≤ e.lon r) :
    e.target - e.lon l ≤
      ((e.lipRate : Int)) * (r.ticks - l.ticks) := by
  have hlip := e.lipschitz l r hl1 hlr hrb
  omega

/-- Pointwise error bound between an approximate ephemeris and a true
ephemeris on `[a,b]`, in integer milli-degrees. -/
def WithinError (eps : Nat) (x y : Int) : Prop :=
  -((eps : Int)) ≤ x - y ∧ x - y ≤ (eps : Int)

def EphemerisErrorBounds (approx truth : RationalJd → Int)
    (a b : RationalJd) (eps : Nat) : Prop :=
  ∀ t, a.ticks ≤ t.ticks → t.ticks ≤ b.ticks →
    WithinError eps (approx t) (truth t)

theorem ephemerisError_true_bounds {approx truth : RationalJd → Int}
    {a b : RationalJd} {eps : Nat} {t : RationalJd}
    (h : EphemerisErrorBounds approx truth a b eps)
    (h1 : a.ticks ≤ t.ticks) (h2 : t.ticks ≤ b.ticks) :
    -((eps : Int)) ≤ truth t - approx t ∧
      truth t - approx t ≤ (eps : Int) := by
  have hh := h t h1 h2
  unfold WithinError at hh
  omega

theorem BoundedEphemeris.error_at_crossing (e : BoundedEphemeris)
    (truth : RationalJd → Int) (eps : Nat)
    (herr : EphemerisErrorBounds e.lon truth e.a e.b eps)
    {t : RationalJd} (ht1 : e.a.ticks ≤ t.ticks)
    (ht2 : t.ticks ≤ e.b.ticks) (hcross : e.lon t = e.target) :
    -((eps : Int)) ≤ truth t - e.target ∧
      truth t - e.target ≤ (eps : Int) := by
  have hh := herr t ht1 ht2
  unfold WithinError at hh
  omega

theorem BoundedEphemeris.error_crossing_below (e : BoundedEphemeris)
    (truth : RationalJd → Int)
    (hstrict : StrictlyIncreasingOn truth e.a e.b)
    {tStar tG : RationalJd}
    (hs2 : tStar.ticks ≤ e.b.ticks)
    (hg1 : e.a.ticks ≤ tG.ticks)
    (hG : truth tG = e.target)
    (hbelow : truth tStar < e.target) :
    tStar.ticks < tG.ticks := by
  by_cases hlt : tStar.ticks < tG.ticks
  · exact hlt
  · by_cases heq : tG.ticks = tStar.ticks
    · have htEq : tStar = tG := RationalJd.ext (by omega)
      rw [htEq, hG] at hbelow
      omega
    · have hgt : tG.ticks < tStar.ticks := by omega
      have hs := hstrict tG tStar hg1 hgt hs2
      omega

theorem BoundedEphemeris.error_crossing_above (e : BoundedEphemeris)
    (truth : RationalJd → Int)
    (hstrict : StrictlyIncreasingOn truth e.a e.b)
    {tStar tG : RationalJd}
    (hs1 : e.a.ticks ≤ tStar.ticks)
    (hg2 : tG.ticks ≤ e.b.ticks)
    (hG : truth tG = e.target)
    (habove : e.target < truth tStar) :
    tG.ticks < tStar.ticks := by
  by_cases hlt : tG.ticks < tStar.ticks
  · exact hlt
  · by_cases heq : tG.ticks = tStar.ticks
    · have htEq : tStar = tG := RationalJd.ext (by omega)
      rw [htEq, hG] at habove
      omega
    · have hgt : tStar.ticks < tG.ticks := by omega
      have hs := hstrict tStar tG hs1 hgt hg2
      omega

theorem BoundedEphemeris.crossing_time_error (e : BoundedEphemeris)
    (truth : RationalJd → Int) (eps : Nat)
    (herr : EphemerisErrorBounds e.lon truth e.a e.b eps)
    {tStar tG : RationalJd}
    (hs1 : e.a.ticks ≤ tStar.ticks) (hs2 : tStar.ticks ≤ e.b.ticks)
    (hstar : e.lon tStar = e.target)
    (hg1 : e.a.ticks ≤ tG.ticks) (hg2 : tG.ticks ≤ e.b.ticks)
    (hG : truth tG = e.target) :
    (tStar.ticks = tG.ticks) ∨
      (tStar.ticks < tG.ticks ∧
        (e.minSlope : Int) * (tG.ticks - tStar.ticks) ≤
          (eps : Int)) ∨
      (tG.ticks < tStar.ticks ∧
        (e.minSlope : Int) * (tStar.ticks - tG.ticks) ≤
          (eps : Int)) := by
  by_cases heq : tStar.ticks = tG.ticks
  · exact Or.inl heq
  · by_cases hlt : tStar.ticks < tG.ticks
    · refine Or.inr (Or.inl ⟨hlt, ?_⟩)
      have hlow := e.lowerSlope tStar tG hs1 (Int.le_of_lt hlt) hg2
      have herrG := herr tG hg1 hg2
      unfold WithinError at herrG
      rw [hstar] at hlow
      rw [hG] at herrG
      omega
    · have hgt : tG.ticks < tStar.ticks := by omega
      refine Or.inr (Or.inr ⟨hgt, ?_⟩)
      have hlow := e.lowerSlope tG tStar hg1 (Int.le_of_lt hgt) hs2
      have herrG := herr tG hg1 hg2
      unfold WithinError at herrG
      rw [hstar] at hlow
      rw [hG] at herrG
      omega

/-- Concrete sample tick quantities and a non-vacuous linear ephemeris
instance illustrating the abstract hypotheses. -/
example :
    DashaYearMode.savana360.endJdNano ⟨100⟩ (19 * nanoScale) =
      ⟨100 + 6840000000000⟩ := by decide

example :
    DashaYearMode.tropical.endJdNano ⟨0⟩ (19 * nanoScale) =
      ⟨6939601610000⟩ := by decide

example :
    (DashaYearMode.savana360.dashaRows ⟨0⟩ [nanoScale, 2 * nanoScale]).length = 2 := by
  rw [DashaYearMode.dashaRows_length]
  rfl

def linearExampleEphemeris : BoundedEphemeris :=
  { a := ⟨0⟩
    b := ⟨10⟩
    lon := fun t => t.ticks
    target := 5
    lipRate := 1
    minSlope := 1
    a_le_b := by decide
    mono := by
      intro t1 t2 h1 h12 h2
      exact h12
    lipschitz := by
      intro t1 t2 h1 h12 h2
      show t2.ticks - t1.ticks ≤ (1 : Int) * (t2.ticks - t1.ticks)
      omega
    lowerSlope := by
      intro t1 t2 h1 h12 h2
      show (1 : Int) * (t2.ticks - t1.ticks) ≤ t2.ticks - t1.ticks
      omega }

example : linearExampleEphemeris.target = 5 ∧
    linearExampleEphemeris.lon ⟨5⟩ = 5 := by decide


/-! ## 21. Partial IEEE-754 binary64 bit-layout and classification model

This section is deliberately a *bit-layout and classification subset* of
IEEE-754 binary64, **not** a proof of floating-point arithmetic
correctness. It models the three binary64 fields (1-bit sign, 11-bit
biased exponent, 52-bit trailing significand) transparently, classifies
every bit pattern as zero/subnormal/normal/infinity/NaN, and checks basic
layout/range/canonical/sign/quantization facts. Binary arithmetic
(addition, multiplication, fused multiply-add), real rounding with
exponent overflow/underflow, tininess/inexact flags, payload propagation,
and any equivalence to Rust/Swift/CPU f64 operations remain unmodeled. -/

structure Binary64Bits where
  signBit : Bool
  exponentField : Fin 2048
  fractionField : Fin (2 ^ 52)
  deriving DecidableEq, Repr

inductive Binary64Kind where
  | zero
  | subnormal
  | normal
  | infinity
  | nan
  deriving DecidableEq, Repr

def Binary64Bits.kind (b : Binary64Bits) : Binary64Kind :=
  if b.exponentField.val = 2047 then
    if b.fractionField.val = 0 then .infinity else .nan
  else if b.exponentField.val = 0 then
    if b.fractionField.val = 0 then .zero else .subnormal
  else .normal

def Binary64Bits.isFinite (b : Binary64Bits) : Prop :=
  b.kind = .normal ∨ b.kind = .subnormal ∨ b.kind = .zero

def Binary64Bits.isNaN (b : Binary64Bits) : Prop := b.kind = .nan
def Binary64Bits.isInf (b : Binary64Bits) : Prop := b.kind = .infinity

def binary64ZeroPos : Binary64Bits :=
  { signBit := false, exponentField := ⟨0, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64ZeroNeg : Binary64Bits :=
  { signBit := true, exponentField := ⟨0, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64InfPos : Binary64Bits :=
  { signBit := false, exponentField := ⟨2047, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64InfNeg : Binary64Bits :=
  { signBit := true, exponentField := ⟨2047, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64QuietNaN : Binary64Bits :=
  { signBit := false, exponentField := ⟨2047, by decide⟩,
    fractionField := ⟨2 ^ 51, by decide⟩ }

def binary64One : Binary64Bits :=
  { signBit := false, exponentField := ⟨1023, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64MinNormal : Binary64Bits :=
  { signBit := false, exponentField := ⟨1, by decide⟩,
    fractionField := ⟨0, by decide⟩ }

def binary64MaxFinite : Binary64Bits :=
  { signBit := false, exponentField := ⟨2046, by decide⟩,
    fractionField := ⟨2 ^ 52 - 1, by decide⟩ }

def binary64MinSubnormal : Binary64Bits :=
  { signBit := false, exponentField := ⟨0, by decide⟩,
    fractionField := ⟨1, by decide⟩ }

def binary64MaxSubnormal : Binary64Bits :=
  { signBit := false, exponentField := ⟨0, by decide⟩,
    fractionField := ⟨2 ^ 52 - 1, by decide⟩ }

theorem binary64_kind_zero_iff (b : Binary64Bits) :
    b.kind = .zero ↔ b.exponentField.val = 0 ∧ b.fractionField.val = 0 := by
  unfold Binary64Bits.kind
  split
  · rename_i hE
    split
    · rename_i hF
      simp_all
    · rename_i hF
      simp_all
  · rename_i hE
    split
    · rename_i hF
      simp_all
    · rename_i hF
      simp_all

theorem binary64_kind_subnormal_iff (b : Binary64Bits) :
    b.kind = .subnormal ↔
      b.exponentField.val = 0 ∧ b.fractionField.val ≠ 0 := by
  unfold Binary64Bits.kind
  by_cases hInf : b.exponentField.val = 2047
  · rw [ite_eq_left hInf]
    by_cases hF : b.fractionField.val = 0
    · rw [ite_eq_left hF]; simp_all
    · rw [ite_eq_right hF]; simp_all
  · rw [ite_eq_right hInf]
    by_cases hE : b.exponentField.val = 0
    · rw [ite_eq_left hE]
      by_cases hF : b.fractionField.val = 0
      · rw [ite_eq_left hF]; simp_all
      · rw [ite_eq_right hF]; simp_all
    · rw [ite_eq_right hE]; simp_all

theorem binary64_kind_normal_iff (b : Binary64Bits) :
    b.kind = .normal ↔
      b.exponentField.val ≠ 0 ∧ b.exponentField.val ≠ 2047 := by
  unfold Binary64Bits.kind
  by_cases hInf : b.exponentField.val = 2047
  · rw [ite_eq_left hInf]
    by_cases hF : b.fractionField.val = 0
    · rw [ite_eq_left hF]; simp_all
    · rw [ite_eq_right hF]; simp_all
  · rw [ite_eq_right hInf]
    by_cases hE : b.exponentField.val = 0
    · rw [ite_eq_left hE]
      by_cases hF : b.fractionField.val = 0
      · rw [ite_eq_left hF]; simp_all
      · rw [ite_eq_right hF]; simp_all
    · rw [ite_eq_right hE]; simp_all

theorem binary64_kind_inf_iff (b : Binary64Bits) :
    b.kind = .infinity ↔
      b.exponentField.val = 2047 ∧ b.fractionField.val = 0 := by
  unfold Binary64Bits.kind
  by_cases hInf : b.exponentField.val = 2047
  · rw [ite_eq_left hInf]
    by_cases hF : b.fractionField.val = 0
    · rw [ite_eq_left hF]; simp_all
    · rw [ite_eq_right hF]; simp_all
  · rw [ite_eq_right hInf]
    by_cases hE : b.exponentField.val = 0
    · rw [ite_eq_left hE]
      by_cases hF : b.fractionField.val = 0
      · rw [ite_eq_left hF]; simp_all
      · rw [ite_eq_right hF]; simp_all
    · rw [ite_eq_right hE]; simp_all

theorem binary64_kind_nan_iff (b : Binary64Bits) :
    b.kind = .nan ↔
      b.exponentField.val = 2047 ∧ b.fractionField.val ≠ 0 := by
  unfold Binary64Bits.kind
  by_cases hInf : b.exponentField.val = 2047
  · rw [ite_eq_left hInf]
    by_cases hF : b.fractionField.val = 0
    · rw [ite_eq_left hF]; simp_all
    · rw [ite_eq_right hF]; simp_all
  · rw [ite_eq_right hInf]
    by_cases hE : b.exponentField.val = 0
    · rw [ite_eq_left hE]
      by_cases hF : b.fractionField.val = 0
      · rw [ite_eq_left hF]; simp_all
      · rw [ite_eq_right hF]; simp_all
    · rw [ite_eq_right hE]; simp_all

theorem binary64_kind_cases (b : Binary64Bits) :
    b.kind = .zero ∨ b.kind = .subnormal ∨ b.kind = .normal ∨
      b.kind = .infinity ∨ b.kind = .nan := by
  unfold Binary64Bits.kind
  by_cases hInf : b.exponentField.val = 2047
  · rw [ite_eq_left hInf]
    by_cases hF : b.fractionField.val = 0
    · rw [ite_eq_left hF]; simp_all
    · rw [ite_eq_right hF]; simp_all
  · rw [ite_eq_right hInf]
    by_cases hE : b.exponentField.val = 0
    · rw [ite_eq_left hE]
      by_cases hF : b.fractionField.val = 0
      · rw [ite_eq_left hF]; simp_all
      · rw [ite_eq_right hF]; simp_all
    · rw [ite_eq_right hE]; simp_all

theorem binary64_normal_exp_bounds {b : Binary64Bits} (h : b.kind = .normal) :
    1 ≤ b.exponentField.val ∧ b.exponentField.val ≤ 2046 := by
  have hf := (binary64_kind_normal_iff b).mp h
  have hlt := b.exponentField.isLt
  omega

theorem binary64_subnormal_exp_eq_zero {b : Binary64Bits}
    (h : b.kind = .subnormal) : b.exponentField.val = 0 :=
  ((binary64_kind_subnormal_iff b).mp h).1

theorem binary64_zero_fields {b : Binary64Bits} (h : b.kind = .zero) :
    b.exponentField.val = 0 ∧ b.fractionField.val = 0 :=
  (binary64_kind_zero_iff b).mp h

theorem binary64_inf_fields {b : Binary64Bits} (h : b.kind = .infinity) :
    b.exponentField.val = 2047 ∧ b.fractionField.val = 0 :=
  (binary64_kind_inf_iff b).mp h

theorem binary64_nan_fields {b : Binary64Bits} (h : b.kind = .nan) :
    b.exponentField.val = 2047 ∧ b.fractionField.val ≠ 0 :=
  (binary64_kind_nan_iff b).mp h

theorem binary64_finite_exp_lt_2047 {b : Binary64Bits} (h : b.isFinite) :
    b.exponentField.val < 2047 := by
  unfold Binary64Bits.isFinite at h
  rcases h with h | h | h
  · have := (binary64_kind_normal_iff b).mp h
    have hlt := b.exponentField.isLt
    omega
  · have h0 := ((binary64_kind_subnormal_iff b).mp h).1
    omega
  · have h0 := (binary64_kind_zero_iff b).mp h
    omega

theorem binary64_finite_kind_iff (b : Binary64Bits) :
    b.isFinite ↔ b.kind ≠ .infinity ∧ b.kind ≠ .nan := by
  unfold Binary64Bits.isFinite
  constructor
  · intro h
    rcases h with h | h | h <;> rw [h] <;> decide
  · intro h
    have hc := binary64_kind_cases b
    rcases hc with h0 | h0 | h0 | h0 | h0
    · exact Or.inr (Or.inr h0)
    · exact Or.inr (Or.inl h0)
    · exact Or.inl h0
    · exact absurd h0 h.1
    · exact absurd h0 h.2

theorem binary64_zero_not_normal {b : Binary64Bits}
    (h : b.kind = .zero) : b.kind ≠ .normal := by
  intro hn
  have h0 := (binary64_kind_zero_iff b).mp h
  have h1 := (binary64_kind_normal_iff b).mp hn
  exact h1.1 h0.1

theorem binary64_zero_not_subnormal {b : Binary64Bits}
    (h : b.kind = .zero) : b.kind ≠ .subnormal := by
  intro hs
  have h0 := (binary64_kind_zero_iff b).mp h
  have h1 := (binary64_kind_subnormal_iff b).mp hs
  exact h1.2 h0.2

theorem binary64_normal_not_subnormal {b : Binary64Bits}
    (h : b.kind = .normal) : b.kind ≠ .subnormal := by
  intro hs
  have h1 := (binary64_kind_normal_iff b).mp h
  have h2 := (binary64_kind_subnormal_iff b).mp hs
  exact h1.1 h2.1

theorem binary64_zero_not_inf {b : Binary64Bits}
    (h : b.kind = .zero) : b.kind ≠ .infinity := by
  intro hi
  have h0 := (binary64_kind_zero_iff b).mp h
  have h1 := (binary64_kind_inf_iff b).mp hi
  omega

theorem binary64_zero_not_nan {b : Binary64Bits}
    (h : b.kind = .zero) : b.kind ≠ .nan := by
  intro hn
  have h0 := (binary64_kind_zero_iff b).mp h
  have h1 := (binary64_kind_nan_iff b).mp hn
  exact h1.2 h0.2

theorem binary64_inf_not_nan {b : Binary64Bits}
    (h : b.kind = .infinity) : b.kind ≠ .nan := by
  intro hn
  have h1 := (binary64_kind_inf_iff b).mp h
  have h2 := (binary64_kind_nan_iff b).mp hn
  exact h2.2 h1.2

theorem binary64Bits_ext {a b : Binary64Bits}
    (hs : a.signBit = b.signBit)
    (he : a.exponentField = b.exponentField)
    (hf : a.fractionField = b.fractionField) : a = b := by
  cases a
  cases b
  simp_all

theorem binary64_zero_canonical (b : Binary64Bits) (h : b.kind = .zero) :
    b = binary64ZeroPos ∨ b = binary64ZeroNeg := by
  have hf := (binary64_kind_zero_iff b).mp h
  cases b with
  | mk s e f =>
      have he : e = (⟨0, by decide⟩ : Fin 2048) := Fin.ext hf.1
      have hfr : f = (⟨0, by decide⟩ : Fin (2 ^ 52)) := Fin.ext hf.2
      subst he
      subst hfr
      cases s <;> simp [binary64ZeroPos, binary64ZeroNeg]

theorem binary64_inf_canonical (b : Binary64Bits) (h : b.kind = .infinity) :
    b = binary64InfPos ∨ b = binary64InfNeg := by
  have hf := (binary64_kind_inf_iff b).mp h
  cases b with
  | mk s e f =>
      have he : e = (⟨2047, by decide⟩ : Fin 2048) := Fin.ext hf.1
      have hfr : f = (⟨0, by decide⟩ : Fin (2 ^ 52)) := Fin.ext hf.2
      subst he
      subst hfr
      cases s <;> simp [binary64InfPos, binary64InfNeg]

theorem binary64_nan_noncanonical_payload (b : Binary64Bits)
    (h : b.kind = .nan) :
    b = { signBit := b.signBit, exponentField := ⟨2047, by decide⟩,
          fractionField := b.fractionField } ∧ b.fractionField.val ≠ 0 := by
  have hf := (binary64_kind_nan_iff b).mp h
  constructor
  · cases b with
    | mk s e f =>
        have he : e = (⟨2047, by decide⟩ : Fin 2048) := Fin.ext hf.1
        subst he
        rfl
  · exact hf.2

def Binary64Bits.neg (b : Binary64Bits) : Binary64Bits :=
  { signBit := !b.signBit, exponentField := b.exponentField,
    fractionField := b.fractionField }

theorem Binary64Bits.neg_kind (b : Binary64Bits) : b.neg.kind = b.kind := by
  unfold Binary64Bits.neg Binary64Bits.kind
  rfl

theorem Binary64Bits.neg_neg (b : Binary64Bits) : b.neg.neg = b := by
  cases b
  simp [Binary64Bits.neg]

theorem Binary64Bits.neg_signBit (b : Binary64Bits) :
    b.neg.signBit = !b.signBit := rfl

theorem binary64_negZero_kind :
    binary64ZeroNeg.kind = .zero := by decide

def Binary64Bits.toBits (b : Binary64Bits) : Nat :=
  (if b.signBit then 2 ^ 63 else 0) +
    b.exponentField.val * 2 ^ 52 + b.fractionField.val

theorem binary64_zeroPos_toBits : binary64ZeroPos.toBits = 0 := by
  unfold Binary64Bits.toBits
  simp [binary64ZeroPos]

theorem binary64_zeroNeg_toBits : binary64ZeroNeg.toBits = 2 ^ 63 := by
  unfold Binary64Bits.toBits
  simp [binary64ZeroNeg]

theorem binary64_toBits_lt_two_pow_64 (b : Binary64Bits) :
    b.toBits < 2 ^ 64 := by
  unfold Binary64Bits.toBits
  have he := b.exponentField.isLt
  have hf := b.fractionField.isLt
  cases b.signBit <;> simp <;> omega


def Binary64Bits.significand (b : Binary64Bits) : Nat :=
  if b.exponentField.val = 0 then b.fractionField.val
  else if b.exponentField.val = 2047 then 0
  else 2 ^ 52 + b.fractionField.val

def Binary64Bits.exponent2 (b : Binary64Bits) : Int :=
  if b.exponentField.val = 0 then -1074
  else (b.exponentField.val : Int) - 1075

theorem binary64_normal_significand_bounds {b : Binary64Bits}
    (h : b.kind = .normal) :
    2 ^ 52 ≤ b.significand ∧ b.significand < 2 ^ 53 := by
  have hf := (binary64_kind_normal_iff b).mp h
  have hfrac := b.fractionField.isLt
  unfold Binary64Bits.significand
  rw [ite_eq_right hf.1]
  have hnot : ¬ b.exponentField.val = 2047 := hf.2
  rw [ite_eq_right hnot]
  omega

theorem binary64_subnormal_significand_bounds {b : Binary64Bits}
    (h : b.kind = .subnormal) :
    1 ≤ b.significand ∧ b.significand < 2 ^ 52 := by
  have hf := (binary64_kind_subnormal_iff b).mp h
  have hfrac := b.fractionField.isLt
  unfold Binary64Bits.significand
  rw [ite_eq_left hf.1]
  omega

theorem binary64_zero_significand {b : Binary64Bits} (h : b.kind = .zero) :
    b.significand = 0 := by
  have hf := (binary64_kind_zero_iff b).mp h
  unfold Binary64Bits.significand
  rw [ite_eq_left hf.1, hf.2]

theorem binary64_normal_exponent2 {b : Binary64Bits} (h : b.kind = .normal) :
    b.exponent2 = (b.exponentField.val : Int) - 1075 ∧
      -1074 ≤ b.exponent2 ∧ b.exponent2 ≤ 971 := by
  have hf := (binary64_kind_normal_iff b).mp h
  have hb := binary64_normal_exp_bounds h
  unfold Binary64Bits.exponent2
  rw [ite_eq_right hf.1]
  constructor
  · rfl
  · omega

theorem binary64_subnormal_exponent2 {b : Binary64Bits}
    (h : b.kind = .subnormal) : b.exponent2 = -1074 := by
  have hf := (binary64_kind_subnormal_iff b).mp h
  unfold Binary64Bits.exponent2
  rw [ite_eq_left hf.1]

def Binary64Bits.isPositive (b : Binary64Bits) : Prop := b.signBit = false
def Binary64Bits.isNegative (b : Binary64Bits) : Prop := b.signBit = true

theorem binary64_sign_cases (b : Binary64Bits) :
    b.isPositive ∨ b.isNegative := by
  unfold Binary64Bits.isPositive Binary64Bits.isNegative
  cases b.signBit <;> simp

theorem binary64_sign_exclusive (b : Binary64Bits) :
    ¬(b.isPositive ∧ b.isNegative) := by
  unfold Binary64Bits.isPositive Binary64Bits.isNegative
  simp

theorem binary64_neg_sign_flips (b : Binary64Bits) :
    b.neg.isPositive ↔ b.isNegative := by
  unfold Binary64Bits.neg Binary64Bits.isPositive Binary64Bits.isNegative
  cases b.signBit <;> simp

def binary64RoundShift (m k : Nat) : Nat :=
  roundHalfEvenNat m (2 ^ k)

theorem binary64_roundShift_error_bound (m k : Nat) :
    2 * m ≤ (2 * binary64RoundShift m k + 1) * (2 ^ k) ∧
      2 * binary64RoundShift m k * (2 ^ k) ≤ 2 * m + (2 ^ k) := by
  unfold binary64RoundShift
  have hpos : 0 < 2 ^ k := Nat.pow_pos (by decide : 0 < 2)
  exact roundHalfEvenNat_spec hpos

theorem binary64_roundShift_zero (k : Nat) :
    binary64RoundShift 0 k = 0 := by
  unfold binary64RoundShift roundHalfEvenNat roundQuotRem
  have hpos : 0 < 2 ^ k := Nat.pow_pos (by decide : 0 < 2)
  have hmod : 0 % 2 ^ k = 0 := Nat.zero_mod _
  have hdiv : 0 / 2 ^ k = 0 := Nat.zero_div _
  rw [hmod, hdiv]
  simp [hpos]

-- Canonical binary64 bit-pattern classification samples.
example : binary64ZeroPos.kind = .zero := by decide
example : binary64ZeroNeg.kind = .zero := by decide
example : binary64InfPos.kind = .infinity := by decide
example : binary64QuietNaN.kind = .nan := by decide
example : binary64One.kind = .normal := by decide
example : binary64MinNormal.kind = .normal := by decide
example : binary64MaxFinite.kind = .normal := by decide
example : binary64MinSubnormal.kind = .subnormal := by decide
example : binary64MaxSubnormal.kind = .subnormal := by decide
example : binary64ZeroPos.toBits = 0 := by decide
example : binary64ZeroNeg.toBits = 2 ^ 63 := by decide
example : binary64RoundShift 5 1 = 2 := by decide
example : binary64RoundShift 7 1 = 4 := by decide


/-! ## 22. Exact nominal row emission, cursor, clamping and cycle behavior

Pure natural-number mirror of the nominal row-emission arithmetic in
`crates/jyotish-dashas/src/lib.rs` (`emit_recursive_nominal`,
`emit_children_from_starts`, `vimshottari_rows_with_options`) and the
clone emission engine in `crates/jyotish-dashas/src/graha.rs`
(`emit_clone`), with no JD and no floating point.  Durations are in
milli-years, starts/offsets are exact Nat offsets from the root start.

What is modeled:
* `cursorEntries` advances a child cursor by accumulated nominal child
  durations and records each child's offset; `emitNominalRows` recursively
  expands a parent into `depth` levels of flattened rows with a path,
  start offset and nominal duration.  Depth 1 is a single leaf; depths
  `d+1` have exact row count `n^d` for constant branching `n`.
* Vimshottari uses the existing `nominalChildMilli` / `mdYearsMilli`
  definitions and the existing `antardhasaPos` rotations for options 1..6:
  `vimTreeRows` emits one root subtree, `vimRootCycleRows` emits the nine
  Mahadashas with cumulative root starts plus their descendant rows, and
  `vimEmissionRows` applies the Rust `_dhasa_cycles` multiplicity through
  the existing `emittedRows` helper (normal 1, tribhagi 3, duplicating the
  same root cycle verbatim with the same starts, matching the runtime
  quirk).  Proved: row counts equal `9^depth` / `3 * 9^depth`
  (`vimNominalRowCount`), paths have length `depth`, every row lies within
  its root interval, leaf sums are bounded by the parent, starts are
  nondecreasing, and one cycle's rows total at most 120,000 milli-years.
* `vimClampedChildRows` models the `emit_children_from_starts` last-child
  clamp in Nat offsets: all non-last children end at the next child start
  and the last child ends at `parentStart + parentMilli`, so the nine
  clamped rows tile the parent interval exactly (`NominalRowsTile`),
  preserve order, and sum to the parent duration even when floored
  nominal children fall short.
* All eleven `DashaKind` families get a unified `mdYearsAtPos`,
  `seedCyclePos`, `cycleSumMilli`, and `emissionRows`: Vimshottari uses
  the nominal-product recursion above; the ten clone families use the
  Rust equal-split recursion `parent / cycleLen` with children rotated
  from the parent in cycle order and the root cursor advancing across
  `emissionCycles * cycleLen` Mahadashas.  Proved for every kind:
  emitted row count equals the existing `DashaKind.nominalRowCount`,
  rows total at most `emissionCycles * cycleSumMilli`, starts are ordered,
  and every row ends within that bound.  The per-cycle period sums for
  all eleven period tables are proved by rotation lemmas.

Model boundary (intentionally not claimed): Rust runtime boundaries use
true Sun-arc/mean/savana JD crossings, f64 arithmetic and per-leaf Python
rounding; this section proves the exact integer nominal arithmetic only.
For depths 4..6 Rust leaf rows carry nominal durations (not an interval
clamp); the clamp model here is the depth-2 `emit_children_from_starts`
shape.  JSON/HTTP plumbing and ephemeris values are outside this model. -/
structure NominalRow where
  lords : List Nat
  startMilli : Nat
  durationMilli : Nat
  deriving DecidableEq, Repr

def NominalRow.endMilli (r : NominalRow) : Nat :=
  r.startMilli + r.durationMilli

def NominalRowsOrdered : List NominalRow → Prop
  | [] => True
  | [_] => True
  | a :: b :: rest => a.startMilli ≤ b.startMilli ∧ NominalRowsOrdered (b :: rest)

structure ChildCursorEntry where
  pos : Nat
  offset : Nat
  duration : Nat
  deriving DecidableEq, Repr

def cursorEntries (durOf : Nat → Nat) : List Nat → List ChildCursorEntry
  | [] => []
  | c :: cs =>
      let d := durOf c
      { pos := c, offset := 0, duration := d } ::
        (cursorEntries durOf cs).map (fun e => { e with offset := e.offset + d })

theorem cursorEntries_length (durOf : Nat → Nat) (l : List Nat) :
    (cursorEntries durOf l).length = l.length := by
  induction l with
  | nil => rfl
  | cons c cs ih =>
      simp [cursorEntries, ih]

theorem map_update_offset_duration (es : List ChildCursorEntry) (d : Nat) :
    ((es.map (fun e => { e with offset := e.offset + d })).map
      (fun e => e.duration)) = es.map (fun e => e.duration) := by
  induction es with
  | nil => rfl
  | cons a as ih =>
      simp [ih]

theorem cursorEntries_duration_sum (durOf : Nat → Nat) (l : List Nat) :
    ((cursorEntries durOf l).map (fun e => e.duration)).sum =
      (l.map durOf).sum := by
  induction l with
  | nil => rfl
  | cons c cs ih =>
      simp only [cursorEntries, List.map_cons, List.sum_cons]
      rw [map_update_offset_duration]
      rw [ih]

def EntriesContiguous : List ChildCursorEntry → Prop
  | [] => True
  | [_] => True
  | a :: b :: rest => b.offset = a.offset + a.duration ∧ EntriesContiguous (b :: rest)

theorem entriesContiguous_map_offset (es : List ChildCursorEntry) (k : Nat)
    (h : EntriesContiguous es) :
    EntriesContiguous (es.map (fun e => { e with offset := e.offset + k })) := by
  induction es with
  | nil => trivial
  | cons a as ih =>
      cases as with
      | nil => trivial
      | cons b bs =>
          simp only [EntriesContiguous] at h ⊢
          constructor
          · dsimp only
            omega
          · exact ih h.2

theorem cursorEntries_contiguous (durOf : Nat → Nat) (l : List Nat) :
    EntriesContiguous (cursorEntries durOf l) := by
  induction l with
  | nil => trivial
  | cons c cs ih =>
      cases cs with
      | nil => simp [cursorEntries, EntriesContiguous]
      | cons c2 cs2 =>
          simp only [cursorEntries]
          constructor
          · simp
          · exact entriesContiguous_map_offset _ _ ih

theorem cursorEntries_offset_add_duration_le_sum (durOf : Nat → Nat)
    (l : List Nat) :
    ∀ e ∈ cursorEntries durOf l,
      e.offset + e.duration ≤ (l.map durOf).sum := by
  induction l with
  | nil => intro e he; simp [cursorEntries] at he
  | cons c cs ih =>
      intro e he
      simp only [cursorEntries, List.mem_cons] at he
      rcases he with rfl | he
      · simp
      · rw [List.map_cons, List.sum_cons]
        rw [List.mem_map] at he
        obtain ⟨e0, he0, rfl⟩ := he
        have h := ih e0 he0
        dsimp only
        omega

theorem entriesContiguous_head_le_of_mem_rest :
    ∀ (es : List ChildCursorEntry), EntriesContiguous es →
      ∀ (a : ChildCursorEntry) (rest : List ChildCursorEntry),
        es = a :: rest → ∀ b ∈ rest, a.offset ≤ b.offset := by
  intro es
  induction es with
  | nil => intro h a rest hes; cases hes
  | cons x xs ih =>
      intro h a rest hes b hb
      simp only [List.cons.injEq] at hes
      obtain ⟨rfl, rfl⟩ := hes
      cases xs with
      | nil => simp at hb
      | cons y ys =>
          simp only [EntriesContiguous] at h
          rw [List.mem_cons] at hb
          rcases hb with rfl | hb
          · omega
          · have hge := ih h.2 y ys rfl b hb
            omega

theorem entriesContiguous_head_end_le_of_mem_rest :
    ∀ (es : List ChildCursorEntry), EntriesContiguous es →
      ∀ (a : ChildCursorEntry) (rest : List ChildCursorEntry),
        es = a :: rest → ∀ b ∈ rest,
          a.offset + a.duration ≤ b.offset := by
  intro es
  induction es with
  | nil => intro h a rest hes; cases hes
  | cons x xs ih =>
      intro h a rest hes b hb
      simp only [List.cons.injEq] at hes
      obtain ⟨rfl, rfl⟩ := hes
      cases xs with
      | nil => simp at hb
      | cons y ys =>
          simp only [EntriesContiguous] at h
          rw [List.mem_cons] at hb
          rcases hb with rfl | hb
          · omega
          · have hge := ih h.2 y ys rfl b hb
            omega

theorem cursorEntries_pos_mem (durOf : Nat → Nat) (l : List Nat) :
    ∀ e ∈ cursorEntries durOf l, e.pos ∈ l := by
  induction l with
  | nil => intro e he; simp [cursorEntries] at he
  | cons c cs ih =>
      intro e he
      simp only [cursorEntries, List.mem_cons] at he
      rcases he with rfl | he
      · simp
      · rw [List.mem_map] at he
        obtain ⟨e0, he0, rfl⟩ := he
        simp [ih e0 he0]

def emitNominalRows (childrenOf : Nat → List Nat)
    (childDur : Nat → Nat → Nat) :
    Nat → Nat → List Nat → Nat → Nat → List NominalRow
  | 0, _, _, _, _ => []
  | 1, _, pref, startMilli, parentMilli =>
      [{ lords := pref, startMilli := startMilli, durationMilli := parentMilli }]
  | d + 2, pos, pref, startMilli, parentMilli =>
      let entries := cursorEntries (childDur parentMilli) (childrenOf pos)
      entries.flatMap (fun e =>
        emitNominalRows childrenOf childDur (d + 1) e.pos
          (pref ++ [e.pos]) (startMilli + e.offset) e.duration)

theorem list_sum_map_const_nat_gen {α : Type} (l : List α) (a : Nat) :
    (l.map (fun _ => a)).sum = l.length * a := by
  induction l with
  | nil => simp
  | cons x xs ih =>
      simp only [List.map_cons, List.sum_cons, List.length_cons, ih]
      rw [Nat.add_comm a (xs.length * a), Nat.succ_mul]

theorem emitNominalRows_length {childrenOf : Nat → List Nat}
    {childDur : Nat → Nat → Nat} {n : Nat}
    (hlen : ∀ pos, (childrenOf pos).length = n) :
    ∀ (d pos : Nat) (pref : List Nat) (start parentMilli : Nat),
      (emitNominalRows childrenOf childDur (d + 1) pos pref start
        parentMilli).length = n ^ d := by
  intro d
  induction d with
  | zero =>
      intro pos pref start parentMilli
      simp [emitNominalRows]
  | succ d ih =>
      intro pos pref start parentMilli
      rw [show d + 1 + 1 = d + 2 by omega]
      simp only [emitNominalRows]
      rw [List.length_flatMap]
      have hmap : List.map
          (fun e => (emitNominalRows childrenOf childDur (d + 1) e.pos
            (pref ++ [e.pos]) (start + e.offset) e.duration).length)
          (cursorEntries (childDur parentMilli) (childrenOf pos)) =
          List.map (fun _ => n ^ d)
            (cursorEntries (childDur parentMilli) (childrenOf pos)) := by
        apply List.map_congr_left
        intro e _
        exact ih e.pos (pref ++ [e.pos]) (start + e.offset) e.duration
      rw [hmap, list_sum_map_const_nat_gen, cursorEntries_length, hlen pos]
      rw [Nat.mul_comm, ← Nat.pow_succ]

theorem emitNominalRows_lords_length {childrenOf : Nat → List Nat}
    {childDur : Nat → Nat → Nat} :
    ∀ (d pos : Nat) (pref : List Nat) (start parentMilli : Nat),
      ∀ r ∈ emitNominalRows childrenOf childDur (d + 1) pos pref
        start parentMilli,
        r.lords.length = pref.length + d := by
  intro d
  induction d with
  | zero =>
      intro pos pref start parentMilli r hr
      simp only [emitNominalRows, List.mem_singleton] at hr
      subst hr
      simp
  | succ d ih =>
      intro pos pref start parentMilli r hr
      rw [show d + 1 + 1 = d + 2 by omega] at hr
      simp only [emitNominalRows, List.mem_flatMap] at hr
      obtain ⟨e, he, hmem⟩ := hr
      have h := ih e.pos (pref ++ [e.pos]) (start + e.offset) e.duration r hmem
      rw [h]
      simp
      omega

theorem list_sum_map_flatMap_nominal {α : Type} (l : List α)
    (f : α → List NominalRow) :
    ((l.flatMap f).map (fun r => r.durationMilli)).sum =
      (l.map (fun x => ((f x).map (fun r => r.durationMilli)).sum)).sum := by
  induction l with
  | nil => rfl
  | cons a as ih =>
      simp only [List.flatMap_cons, List.map_append, List.sum_append,
        List.map_cons, List.sum_cons, ih]

theorem list_sum_map_le_sum_nat {α : Type} (l : List α) (f g : α → Nat)
    (h : ∀ x ∈ l, f x ≤ g x) :
    (l.map f).sum ≤ (l.map g).sum := by
  induction l with
  | nil => simp
  | cons a as ih =>
      simp only [List.map_cons, List.sum_cons]
      exact Nat.add_le_add (h a (by simp))
        (ih (fun x hx => h x (by simp [hx])))

theorem emitNominalRows_sum_le {childrenOf : Nat → List Nat}
    {childDur : Nat → Nat → Nat}
    (hSum : ∀ pos p, ((childrenOf pos).map (childDur p)).sum ≤ p) :
    ∀ (d pos : Nat) (pref : List Nat) (start parentMilli : Nat),
      ((emitNominalRows childrenOf childDur (d + 1) pos pref start
        parentMilli).map (fun r => r.durationMilli)).sum ≤ parentMilli := by
  intro d
  induction d with
  | zero =>
      intro pos pref start parentMilli
      simp [emitNominalRows]
  | succ d ih =>
      intro pos pref start parentMilli
      rw [show d + 1 + 1 = d + 2 by omega]
      simp only [emitNominalRows]
      rw [list_sum_map_flatMap_nominal]
      have hmap := list_sum_map_le_sum_nat
        (cursorEntries (childDur parentMilli) (childrenOf pos))
        (fun e => ((emitNominalRows childrenOf childDur (d + 1) e.pos
          (pref ++ [e.pos]) (start + e.offset) e.duration).map
            (fun r => r.durationMilli)).sum)
        (fun e => e.duration)
        (by
          intro e _
          exact ih e.pos (pref ++ [e.pos]) (start + e.offset) e.duration)
      have hdur : ((cursorEntries (childDur parentMilli) (childrenOf pos)).map
          (fun e => e.duration)).sum =
          ((childrenOf pos).map (childDur parentMilli)).sum :=
        cursorEntries_duration_sum _ _
      have hsum := hSum pos parentMilli
      exact Nat.le_trans hmap (by rw [hdur]; exact hsum)

theorem emitNominalRows_bounds {childrenOf : Nat → List Nat}
    {childDur : Nat → Nat → Nat}
    (hSum : ∀ pos p, ((childrenOf pos).map (childDur p)).sum ≤ p) :
    ∀ (d pos : Nat) (pref : List Nat) (start parentMilli : Nat),
      ∀ r ∈ emitNominalRows childrenOf childDur (d + 1) pos pref
        start parentMilli,
        start ≤ r.startMilli ∧
          r.startMilli + r.durationMilli ≤ start + parentMilli ∧
          r.durationMilli ≤ parentMilli := by
  intro d
  induction d with
  | zero =>
      intro pos pref start parentMilli r hr
      simp only [emitNominalRows, List.mem_singleton] at hr
      subst hr
      simp
  | succ d ih =>
      intro pos pref start parentMilli r hr
      rw [show d + 1 + 1 = d + 2 by omega] at hr
      simp only [emitNominalRows, List.mem_flatMap] at hr
      obtain ⟨e, he, hmem⟩ := hr
      have hb := ih e.pos (pref ++ [e.pos]) (start + e.offset) e.duration r hmem
      have heBound := cursorEntries_offset_add_duration_le_sum
        (childDur parentMilli) (childrenOf pos) e he
      have hEntriesSum : ((cursorEntries (childDur parentMilli)
          (childrenOf pos)).map (fun e => e.duration)).sum =
          ((childrenOf pos).map (childDur parentMilli)).sum :=
        cursorEntries_duration_sum _ _
      have hle : e.offset + e.duration ≤ parentMilli := by
        have h1 := hSum pos parentMilli
        omega
      have hdurLe : e.duration ≤ parentMilli := by omega
      constructor
      · omega
      · constructor <;> omega

theorem NominalRowsOrdered_append_of_cross {a b : List NominalRow}
    (ha : NominalRowsOrdered a) (hb : NominalRowsOrdered b)
    (hcross : ∀ x ∈ a, ∀ y ∈ b, x.startMilli ≤ y.startMilli) :
    NominalRowsOrdered (a ++ b) := by
  induction a with
  | nil => simpa using hb
  | cons x xs ih =>
      cases xs with
      | nil =>
          cases b with
          | nil => trivial
          | cons y ys =>
              simp only [List.singleton_append, NominalRowsOrdered]
              exact ⟨hcross x (by simp) y (by simp), hb⟩
      | cons y ys =>
          simp only [List.cons_append, NominalRowsOrdered] at ha ⊢
          exact ⟨ha.1, ih ha.2 (fun u hu v hv => hcross u (by simp [hu]) v hv)⟩

theorem ordered_flatMap_entries (F : ChildCursorEntry → List NominalRow)
    (base : Nat) :
    ∀ (entries : List ChildCursorEntry),
      EntriesContiguous entries →
      (∀ e ∈ entries, NominalRowsOrdered (F e)) →
      (∀ e ∈ entries, ∀ r ∈ F e,
        base + e.offset ≤ r.startMilli ∧
          r.startMilli + r.durationMilli ≤ base + e.offset + e.duration) →
      NominalRowsOrdered (entries.flatMap F) := by
  intro entries
  induction entries with
  | nil => intro _ _ _; trivial
  | cons e rest ih =>
      intro hcontig hord hbounds
      cases rest with
      | nil =>
          simpa using hord e (by simp)
      | cons e2 rest2 =>
          simp only [List.flatMap_cons]
          have htailContig : EntriesContiguous (e2 :: rest2) := by
            simp only [EntriesContiguous] at hcontig
            exact hcontig.2
          have htailOrd :
              NominalRowsOrdered ((e2 :: rest2).flatMap F) :=
            ih htailContig
              (fun e' he' => hord e' (by simp [he']))
              (fun e' he' => hbounds e' (by simp [he']))
          have hheadOrd : NominalRowsOrdered (F e) := hord e (by simp)
          have hcross : ∀ x ∈ F e, ∀ y ∈ (e2 :: rest2).flatMap F,
              x.startMilli ≤ y.startMilli := by
            intro x hx y hy
            rw [List.mem_flatMap] at hy
            obtain ⟨e', he', hy'⟩ := hy
            have heq : (e :: e2 :: rest2) = e :: (e2 :: rest2) := rfl
            have hoff := entriesContiguous_head_end_le_of_mem_rest
              (e :: e2 :: rest2) hcontig e (e2 :: rest2) rfl e' he'
            have hb1 := hbounds e (by simp) x hx
            have hb2 := hbounds e' (by simp [he']) y hy'
            omega
          exact NominalRowsOrdered_append_of_cross hheadOrd htailOrd hcross

theorem emitNominalRows_ordered {childrenOf : Nat → List Nat}
    {childDur : Nat → Nat → Nat}
    (hSum : ∀ pos p, ((childrenOf pos).map (childDur p)).sum ≤ p) :
    ∀ (d pos : Nat) (pref : List Nat) (start parentMilli : Nat),
      NominalRowsOrdered (emitNominalRows childrenOf childDur (d + 1)
        pos pref start parentMilli) := by
  intro d
  induction d with
  | zero =>
      intro pos pref start parentMilli
      simp [emitNominalRows, NominalRowsOrdered]
  | succ d ih =>
      intro pos pref start parentMilli
      rw [show d + 1 + 1 = d + 2 by omega]
      simp only [emitNominalRows]
      apply ordered_flatMap_entries
        (fun e => emitNominalRows childrenOf childDur (d + 1) e.pos
          (pref ++ [e.pos]) (start + e.offset) e.duration) start
      · exact cursorEntries_contiguous _ _
      · intro e _
        exact ih e.pos (pref ++ [e.pos]) (start + e.offset) e.duration
      · intro e _ r hr
        have hb := emitNominalRows_bounds hSum d e.pos (pref ++ [e.pos])
          (start + e.offset) e.duration r hr
        exact ⟨hb.1, hb.2.1⟩




def vimChildPositions (opt base : Nat) : List Nat :=
  (List.range 9).map (fun i => antardhasaPos opt base i)

theorem mdYearsMilli_antardhasa_sum (opt base : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimChildPositions opt base).map mdYearsMilli).sum = 120000 := by
  have hb : base % 9 = 0 ∨ base % 9 = 1 ∨ base % 9 = 2 ∨ base % 9 = 3 ∨
      base % 9 = 4 ∨ base % 9 = 5 ∨ base % 9 = 6 ∨ base % 9 = 7 ∨ base % 9 = 8 := by omega
  have ho : opt = 1 ∨ opt = 2 ∨ opt = 3 ∨ opt = 4 ∨ opt = 5 ∨ opt = 6 := by omega
  rcases ho with rfl | rfl | rfl | rfl | rfl | rfl <;>
    rcases hb with h | h | h | h | h | h | h | h | h <;>
    simp only [vimChildPositions, antardhasaPos, antardhasaShift, antardhasaStep, h,
      Nat.add_mod, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem mdYearsMilli_range_sum (start : Nat) :
    ((List.range 9).map (fun i => mdYearsMilli (start + i))).sum = 120000 := by
  have hb : start % 9 = 0 ∨ start % 9 = 1 ∨ start % 9 = 2 ∨ start % 9 = 3 ∨
      start % 9 = 4 ∨ start % 9 = 5 ∨ start % 9 = 6 ∨ start % 9 = 7 ∨ start % 9 = 8 := by omega
  rcases hb with h | h | h | h | h | h | h | h | h <;>
    simp only [mdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem list_sum_div_mul_le (l : List Nat) (parent : Nat) :
    120000 * (l.map (fun c => (parent * c) / 120000)).sum ≤
      parent * l.sum := by
  induction l with
  | nil => simp
  | cons a as ih =>
      simp only [List.map_cons, List.sum_cons]
      have hdiv : 120000 * ((parent * a) / 120000) ≤ parent * a :=
        Nat.mul_div_le (parent * a) 120000
      rw [Nat.mul_add, Nat.mul_add]
      exact Nat.add_le_add hdiv ih

theorem nominalChildMilli_vimChildPositions_sum_le (parent opt base : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimChildPositions opt base).map (fun c => nominalChildMilli parent c)).sum ≤
      parent := by
  have hweights := mdYearsMilli_antardhasa_sum opt base hopt1 hopt6
  have hdiv := list_sum_div_mul_le ((vimChildPositions opt base).map mdYearsMilli)
    parent
  have hmap : (((vimChildPositions opt base).map mdYearsMilli).map
      (fun w => (parent * w) / 120000)) =
      ((vimChildPositions opt base).map (fun c => nominalChildMilli parent c)) := by
    rw [List.map_map]
    rfl
  have hsum : (((vimChildPositions opt base).map mdYearsMilli).sum) = 120000 :=
    hweights
  rw [hmap] at hdiv
  rw [hsum] at hdiv
  rw [Nat.mul_comm parent 120000] at hdiv
  exact Nat.le_of_mul_le_mul_left hdiv (by decide)

def vimTreeRows (opt depth seedPos : Nat) : List NominalRow :=
  emitNominalRows (vimChildPositions opt) nominalChildMilli depth seedPos
    [seedPos] 0 (mdYearsMilli seedPos)

theorem vimTreeRows_length (opt d seedPos : Nat) :
    (vimTreeRows opt (d + 1) seedPos).length = 9 ^ d := by
  unfold vimTreeRows
  apply emitNominalRows_length
  intro pos
  simp [vimChildPositions]

theorem vimTreeRows_lords_length (opt d seedPos : Nat) :
    ∀ r ∈ vimTreeRows opt (d + 1) seedPos, r.lords.length = 1 + d := by
  unfold vimTreeRows
  intro r hr
  have h := emitNominalRows_lords_length d seedPos [seedPos] 0
    (mdYearsMilli seedPos) r hr
  simpa using h

theorem vimTreeRows_sum_le (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimTreeRows opt (d + 1) seedPos).map (fun r => r.durationMilli)).sum ≤
      mdYearsMilli seedPos := by
  unfold vimTreeRows
  exact emitNominalRows_sum_le
    (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos hopt1 hopt6)
    d seedPos [seedPos] 0 (mdYearsMilli seedPos)

theorem vimTreeRows_bounds (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ∀ r ∈ vimTreeRows opt (d + 1) seedPos,
      0 ≤ r.startMilli ∧
        r.startMilli + r.durationMilli ≤ mdYearsMilli seedPos ∧
        r.durationMilli ≤ mdYearsMilli seedPos := by
  unfold vimTreeRows
  simpa using emitNominalRows_bounds
    (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos hopt1 hopt6)
    d seedPos [seedPos] 0 (mdYearsMilli seedPos)

theorem vimTreeRows_ordered (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    NominalRowsOrdered (vimTreeRows opt (d + 1) seedPos) := by
  unfold vimTreeRows
  exact emitNominalRows_ordered
    (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos hopt1 hopt6)
    d seedPos [seedPos] 0 (mdYearsMilli seedPos)

def vimRootEntries (seedPos : Nat) : List ChildCursorEntry :=
  cursorEntries mdYearsMilli ((List.range 9).map (fun i => (seedPos + i) % 9))

theorem mdYearsMilli_mod (pos : Nat) :
    mdYearsMilli (pos % 9) = mdYearsMilli pos := by
  unfold mdYearsMilli
  rw [Nat.mod_mod]

theorem vimRootEntries_sum (seedPos : Nat) :
    ((vimRootEntries seedPos).map (fun e => e.duration)).sum = 120000 := by
  unfold vimRootEntries
  rw [cursorEntries_duration_sum]
  rw [List.map_map]
  have hmap : ((List.range 9).map
      (mdYearsMilli ∘ fun i => (seedPos + i) % 9)) =
      ((List.range 9).map (fun i => mdYearsMilli (seedPos + i))) := by
    apply List.map_congr_left
    intro i _
    exact mdYearsMilli_mod (seedPos + i)
  rw [hmap]
  exact mdYearsMilli_range_sum seedPos

def vimRootCycleRows (opt depth seedPos : Nat) : List NominalRow :=
  (vimRootEntries seedPos).flatMap (fun e =>
    emitNominalRows (vimChildPositions opt) nominalChildMilli depth e.pos
      [e.pos] e.offset e.duration)

theorem vimRootCycleRows_length (opt d seedPos : Nat) :
    (vimRootCycleRows opt (d + 1) seedPos).length = 9 ^ (d + 1) := by
  unfold vimRootCycleRows
  rw [List.length_flatMap]
  have hlenChildren : ∀ pos, (vimChildPositions opt pos).length = 9 := by
    intro pos
    simp [vimChildPositions]
  have hmap : List.map
      (fun e => (emitNominalRows (vimChildPositions opt) nominalChildMilli
        (d + 1) e.pos [e.pos] e.offset e.duration).length)
      (vimRootEntries seedPos) =
      List.map (fun _ => 9 ^ d) (vimRootEntries seedPos) := by
    apply List.map_congr_left
    intro e _
    exact emitNominalRows_length hlenChildren d e.pos [e.pos] e.offset e.duration
  rw [hmap, list_sum_map_const_nat_gen]
  have hlenRoot : (vimRootEntries seedPos).length = 9 := by
    unfold vimRootEntries
    rw [cursorEntries_length]
    simp
  rw [hlenRoot, Nat.mul_comm, ← Nat.pow_succ]

theorem vimRootCycleRows_sum_le (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimRootCycleRows opt (d + 1) seedPos).map
      (fun r => r.durationMilli)).sum ≤ 120000 := by
  unfold vimRootCycleRows
  rw [list_sum_map_flatMap_nominal]
  have hbound := list_sum_map_le_sum_nat (vimRootEntries seedPos)
    (fun e => ((emitNominalRows (vimChildPositions opt) nominalChildMilli
      (d + 1) e.pos [e.pos] e.offset e.duration).map
        (fun r => r.durationMilli)).sum)
    (fun e => e.duration)
    (by
      intro e _
      exact emitNominalRows_sum_le
        (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos
          hopt1 hopt6)
        d e.pos [e.pos] e.offset e.duration)
  have hsum := vimRootEntries_sum seedPos
  rw [hsum] at hbound
  exact hbound

theorem vimRootCycleRows_ordered (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    NominalRowsOrdered (vimRootCycleRows opt (d + 1) seedPos) := by
  unfold vimRootCycleRows
  apply ordered_flatMap_entries
    (fun e => emitNominalRows (vimChildPositions opt) nominalChildMilli
      (d + 1) e.pos [e.pos] e.offset e.duration) 0
  · exact cursorEntries_contiguous _ _
  · intro e _
    exact emitNominalRows_ordered
      (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos
        hopt1 hopt6)
      d e.pos [e.pos] e.offset e.duration
  · intro e _ r hr
    have hb := emitNominalRows_bounds
      (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos
        hopt1 hopt6)
      d e.pos [e.pos] e.offset e.duration r hr
    exact ⟨by simpa using hb.1, by simpa using hb.2.1⟩

theorem emittedRows_map_sum {α : Type} (cycles : Nat) (rows : List α)
    (f : α → Nat) :
    ((emittedRows cycles rows).map f).sum = cycles * (rows.map f).sum := by
  induction cycles with
  | zero => simp [emittedRows]
  | succ c ih =>
      simp only [emittedRows] at ih ⊢
      rw [List.replicate_succ, List.flatten_cons, List.map_append, List.sum_append]
      rw [ih]
      rw [Nat.succ_mul, Nat.add_comm]

def vimEmissionRows (opt depth seedPos : Nat) (tribhagi : Bool) :
    List NominalRow :=
  emittedRows (vimEmissionCycles tribhagi) (vimRootCycleRows opt depth seedPos)

theorem vimEmissionRows_length (opt d seedPos : Nat) (tribhagi : Bool) :
    (vimEmissionRows opt (d + 1) seedPos tribhagi).length =
      vimNominalRowCount tribhagi (d + 1) := by
  unfold vimEmissionRows vimNominalRowCount
  rw [emittedRows_length, vimRootCycleRows_length]

theorem vimEmissionRows_sum_le (opt d seedPos : Nat) (tribhagi : Bool)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimEmissionRows opt (d + 1) seedPos tribhagi).map
      (fun r => r.durationMilli)).sum ≤
      vimEmissionCycles tribhagi * 120000 := by
  unfold vimEmissionRows
  rw [emittedRows_map_sum]
  have h := vimRootCycleRows_sum_le opt d seedPos hopt1 hopt6
  exact Nat.mul_le_mul_left _ h




def NominalRowsTile (s e : Nat) : List NominalRow → Prop
  | [] => s = e
  | r :: rest => r.startMilli = s ∧ NominalRowsTile (r.startMilli + r.durationMilli) e rest

def NominalRowsLastEnd (e : Nat) : List NominalRow → Prop
  | [] => True
  | [r] => r.startMilli + r.durationMilli = e
  | _ :: rest => NominalRowsLastEnd e rest

theorem NominalRowsTile.start_le_end : ∀ (rows : List NominalRow) (s e : Nat),
    NominalRowsTile s e rows → s ≤ e := by
  intro rows
  induction rows with
  | nil =>
      intro s e h
      simp only [NominalRowsTile] at h
      omega
  | cons r rest ih =>
      intro s e h
      cases rest with
      | nil =>
          simp only [NominalRowsTile] at h
          have hend := h.2
          omega
      | cons r2 rest2 =>
          simp only [NominalRowsTile] at h
          have htail := ih (r.startMilli + r.durationMilli) e h.2
          omega

theorem NominalRowsTile.lastEnd : ∀ (rows : List NominalRow) (s e : Nat),
    NominalRowsTile s e rows → NominalRowsLastEnd e rows := by
  intro rows
  induction rows with
  | nil => intro s e _; trivial
  | cons r rest ih =>
      intro s e h
      cases rest with
      | nil =>
          simp only [NominalRowsTile] at h
          simp only [NominalRowsLastEnd]
          exact h.2
      | cons r2 rest2 =>
          simp only [NominalRowsTile] at h
          simp only [NominalRowsLastEnd]
          exact ih (r.startMilli + r.durationMilli) e h.2

theorem NominalRowsTile.sum_durations : ∀ (rows : List NominalRow) (s e : Nat),
    NominalRowsTile s e rows →
    (rows.map (fun r => r.durationMilli)).sum = e - s := by
  intro rows
  induction rows with
  | nil =>
      intro s e h
      simp only [NominalRowsTile] at h
      subst h
      simp
  | cons r rest ih =>
      intro s e h
      simp only [NominalRowsTile] at h
      obtain ⟨hs, hrest⟩ := h
      have hle := NominalRowsTile.start_le_end rest
        (r.startMilli + r.durationMilli) e hrest
      rw [List.map_cons, List.sum_cons]
      rw [ih (r.startMilli + r.durationMilli) e hrest]
      omega

def clampedEntriesRows (pref : List Nat) (base parentEnd : Nat) :
    List ChildCursorEntry → List NominalRow
  | [] => []
  | [e] =>
      [{ lords := pref ++ [e.pos], startMilli := base + e.offset,
         durationMilli := parentEnd - (base + e.offset) }]
  | e :: e2 :: rest =>
      { lords := pref ++ [e.pos], startMilli := base + e.offset,
        durationMilli := e.duration } ::
      clampedEntriesRows pref base parentEnd (e2 :: rest)

theorem clampedEntriesRows_length (pref : List Nat) (base parentEnd : Nat)
    (entries : List ChildCursorEntry) :
    (clampedEntriesRows pref base parentEnd entries).length = entries.length := by
  induction entries with
  | nil => rfl
  | cons e rest ih =>
      cases rest with
      | nil => rfl
      | cons e2 rest2 =>
          simp only [clampedEntriesRows, List.length_cons]
          rw [ih]
          simp

theorem clampedEntriesRows_tile (pref : List Nat) (base parentEnd : Nat) :
    ∀ (entries : List ChildCursorEntry),
      EntriesContiguous entries →
      (∀ e ∈ entries, base + e.offset ≤ parentEnd) →
      ∀ h, entries.head? = some h →
        NominalRowsTile (base + h.offset) parentEnd
          (clampedEntriesRows pref base parentEnd entries) := by
  intro entries
  induction entries with
  | nil =>
      intro _ _ h hh
      simp at hh
  | cons e rest ih =>
      intro hcontig hleAll h hh
      simp only [List.head?_cons, Option.some.injEq] at hh
      subst h
      cases rest with
      | nil =>
          simp only [clampedEntriesRows, NominalRowsTile]
          have hbound := hleAll e (by simp)
          have heq : base + e.offset + (parentEnd - (base + e.offset)) = parentEnd := by
            omega
          exact ⟨trivial, heq⟩
      | cons e2 rest2 =>
          simp only [clampedEntriesRows, NominalRowsTile]
          refine ⟨trivial, ?_⟩
          have htail := ih hcontig.2
            (fun x hx => hleAll x (by simp [hx])) e2 rfl
          have hs : base + e.offset + e.duration = base + e2.offset := by
            have hc := hcontig.1
            omega
          rw [hs]
          exact htail

theorem cursorEntries_head?_some (durOf : Nat → Nat) (l : List Nat)
    (hne : l ≠ []) :
    ∃ h, (cursorEntries durOf l).head? = some h ∧ h.offset = 0 := by
  cases l with
  | nil => contradiction
  | cons c cs =>
      refine ⟨{ pos := c, offset := 0, duration := durOf c }, ?_, rfl⟩
      simp [cursorEntries]

def vimClampedChildRows (opt parentPos parentStart parentMilli : Nat) :
    List NominalRow :=
  clampedEntriesRows [parentPos] parentStart (parentStart + parentMilli)
    (cursorEntries (nominalChildMilli parentMilli)
      (vimChildPositions opt parentPos))

theorem vimClampedChildRows_length (opt parentPos parentStart parentMilli : Nat) :
    (vimClampedChildRows opt parentPos parentStart parentMilli).length = 9 := by
  unfold vimClampedChildRows
  rw [clampedEntriesRows_length, cursorEntries_length]
  simp [vimChildPositions]

theorem vimClampedChildRows_entries_le (opt parentPos parentStart parentMilli : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ∀ e ∈ cursorEntries (nominalChildMilli parentMilli)
        (vimChildPositions opt parentPos),
      parentStart + e.offset ≤ parentStart + parentMilli := by
  intro e he
  have heBound := cursorEntries_offset_add_duration_le_sum
    (nominalChildMilli parentMilli) (vimChildPositions opt parentPos) e he
  have hsum := nominalChildMilli_vimChildPositions_sum_le parentMilli opt
    parentPos hopt1 hopt6
  have hle : e.offset + e.duration ≤ parentMilli :=
    Nat.le_trans heBound hsum
  omega

theorem vimClampedChildRows_tile (opt parentPos parentStart parentMilli : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    NominalRowsTile parentStart (parentStart + parentMilli)
      (vimClampedChildRows opt parentPos parentStart parentMilli) := by
  unfold vimClampedChildRows
  have hcontig := cursorEntries_contiguous (nominalChildMilli parentMilli)
    (vimChildPositions opt parentPos)
  have hleAll := vimClampedChildRows_entries_le opt parentPos parentStart
    parentMilli hopt1 hopt6
  have hne : vimChildPositions opt parentPos ≠ [] := by
    intro h
    have hlen : (vimChildPositions opt parentPos).length = 9 := by
      simp [vimChildPositions]
    rw [h] at hlen
    simp at hlen
  obtain ⟨h, hh, hoff⟩ := cursorEntries_head?_some
    (nominalChildMilli parentMilli) (vimChildPositions opt parentPos) hne
  have ht := clampedEntriesRows_tile [parentPos] parentStart
    (parentStart + parentMilli) _ hcontig hleAll h hh
  rw [hoff] at ht
  simpa using ht

theorem vimClampedChildRows_lastEnd (opt parentPos parentStart parentMilli : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    NominalRowsLastEnd (parentStart + parentMilli)
      (vimClampedChildRows opt parentPos parentStart parentMilli) :=
  NominalRowsTile.lastEnd _ _ _
    (vimClampedChildRows_tile opt parentPos parentStart parentMilli hopt1 hopt6)

theorem vimClampedChildRows_sum (opt parentPos parentStart parentMilli : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ((vimClampedChildRows opt parentPos parentStart parentMilli).map
      (fun r => r.durationMilli)).sum = parentMilli := by
  have ht := vimClampedChildRows_tile opt parentPos parentStart parentMilli
    hopt1 hopt6
  have hs := NominalRowsTile.sum_durations _ _ _ ht
  omega




theorem yoginiMdYearsMilli_mod (pos : Nat) :
    yoginiMdYearsMilli (pos % 8) = yoginiMdYearsMilli pos := by
  unfold yoginiMdYearsMilli
  rw [Nat.mod_mod]

theorem yoginiMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => yoginiMdYearsMilli (start + i))).sum = 36000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [yoginiMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem ashtottariMdYearsMilli_mod (pos : Nat) :
    ashtottariMdYearsMilli (pos % 8) = ashtottariMdYearsMilli pos := by
  unfold ashtottariMdYearsMilli
  rw [Nat.mod_mod]

theorem ashtottariMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => ashtottariMdYearsMilli (start + i))).sum = 108000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [ashtottariMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem shodasottariMdYearsMilli_mod (pos : Nat) :
    shodasottariMdYearsMilli (pos % 8) = shodasottariMdYearsMilli pos := by
  unfold shodasottariMdYearsMilli
  rw [Nat.mod_mod]

theorem shodasottariMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => shodasottariMdYearsMilli (start + i))).sum = 116000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [shodasottariMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem dwadasottariMdYearsMilli_mod (pos : Nat) :
    dwadasottariMdYearsMilli (pos % 8) = dwadasottariMdYearsMilli pos := by
  unfold dwadasottariMdYearsMilli
  rw [Nat.mod_mod]

theorem dwadasottariMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => dwadasottariMdYearsMilli (start + i))).sum = 112000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [dwadasottariMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem panchottariMdYearsMilli_mod (pos : Nat) :
    panchottariMdYearsMilli (pos % 7) = panchottariMdYearsMilli pos := by
  unfold panchottariMdYearsMilli
  rw [Nat.mod_mod]

theorem panchottariMdYearsMilli_range_sum (start : Nat) :
    ((List.range 7).map (fun i => panchottariMdYearsMilli (start + i))).sum = 105000 := by
  have hb : start % 7 = 0 ∨ start % 7 = 1 ∨ start % 7 = 2 ∨
      start % 7 = 3 ∨ start % 7 = 4 ∨ start % 7 = 5 ∨
      start % 7 = 6 := by omega
  rcases hb with h | h | h | h | h | h | h <;>
    simp only [panchottariMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem chathuraaseethiMdYearsMilli_mod (pos : Nat) :
    chathuraaseethiMdYearsMilli (pos % 7) = chathuraaseethiMdYearsMilli pos := by
  unfold chathuraaseethiMdYearsMilli
  rw [Nat.mod_mod]

theorem chathuraaseethiMdYearsMilli_range_sum (start : Nat) :
    ((List.range 7).map (fun i => chathuraaseethiMdYearsMilli (start + i))).sum = 84000 := by
  have hb : start % 7 = 0 ∨ start % 7 = 1 ∨ start % 7 = 2 ∨
      start % 7 = 3 ∨ start % 7 = 4 ∨ start % 7 = 5 ∨
      start % 7 = 6 := by omega
  rcases hb with h | h | h | h | h | h | h <;>
    simp only [chathuraaseethiMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem shastihayaniMdYearsMilli_mod (pos : Nat) :
    shastihayaniMdYearsMilli (pos % 8) = shastihayaniMdYearsMilli pos := by
  unfold shastihayaniMdYearsMilli
  rw [Nat.mod_mod]

theorem shastihayaniMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => shastihayaniMdYearsMilli (start + i))).sum = 60000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [shastihayaniMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem sataatbikaMdYearsMilli_mod (pos : Nat) :
    sataatbikaMdYearsMilli (pos % 7) = sataatbikaMdYearsMilli pos := by
  unfold sataatbikaMdYearsMilli
  rw [Nat.mod_mod]

theorem sataatbikaMdYearsMilli_range_sum (start : Nat) :
    ((List.range 7).map (fun i => sataatbikaMdYearsMilli (start + i))).sum = 100000 := by
  have hb : start % 7 = 0 ∨ start % 7 = 1 ∨ start % 7 = 2 ∨
      start % 7 = 3 ∨ start % 7 = 4 ∨ start % 7 = 5 ∨
      start % 7 = 6 := by omega
  rcases hb with h | h | h | h | h | h | h <;>
    simp only [sataatbikaMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem dwisatpathiMdYearsMilli_mod (pos : Nat) :
    dwisatpathiMdYearsMilli (pos % 8) = dwisatpathiMdYearsMilli pos := by
  unfold dwisatpathiMdYearsMilli
  rw [Nat.mod_mod]

theorem dwisatpathiMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => dwisatpathiMdYearsMilli (start + i))).sum = 72000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [dwisatpathiMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide

theorem shattrimsaMdYearsMilli_mod (pos : Nat) :
    shattrimsaMdYearsMilli (pos % 8) = shattrimsaMdYearsMilli pos := by
  unfold shattrimsaMdYearsMilli
  rw [Nat.mod_mod]

theorem shattrimsaMdYearsMilli_range_sum (start : Nat) :
    ((List.range 8).map (fun i => shattrimsaMdYearsMilli (start + i))).sum = 36000 := by
  have hb : start % 8 = 0 ∨ start % 8 = 1 ∨ start % 8 = 2 ∨
      start % 8 = 3 ∨ start % 8 = 4 ∨ start % 8 = 5 ∨
      start % 8 = 6 ∨ start % 8 = 7 := by omega
  rcases hb with h | h | h | h | h | h | h | h <;>
    simp only [shattrimsaMdYearsMilli, Nat.add_mod, h, Nat.mod_mod, List.sum, List.range] <;>
    decide


def DashaKind.mdYearsAtPos (k : DashaKind) (pos : Nat) : Nat :=
  match k with
  | .vimshottari => mdYearsMilli pos
  | .yogini => yoginiMdYearsMilli pos
  | .ashtottari => ashtottariMdYearsMilli pos
  | .shodasottari => shodasottariMdYearsMilli pos
  | .dwadasottari => dwadasottariMdYearsMilli pos
  | .panchottari => panchottariMdYearsMilli pos
  | .chathuraaseethi => chathuraaseethiMdYearsMilli pos
  | .shastihayani => shastihayaniMdYearsMilli pos
  | .sataatbika => sataatbikaMdYearsMilli pos
  | .dwisatpathi => dwisatpathiMdYearsMilli pos
  | .shattrimsa => shattrimsaMdYearsMilli pos

def DashaKind.seedCyclePos (k : DashaKind) (nak : Nat) : Nat :=
  match k with
  | .vimshottari => lordPosOfNak nak
  | .yogini => yoginiLordPos nak
  | .ashtottari => ashtottariLordPos nak
  | .shodasottari => shodasottariLordPos nak
  | .dwadasottari => dwadasottariLordPos nak
  | .panchottari => panchottariLordPos nak
  | .chathuraaseethi => chathuraaseethiLordPos nak
  | .shastihayani => shastihayaniLordPos nak
  | .sataatbika => sataatbikaLordPos nak
  | .dwisatpathi => dwisatpathiLordPos nak
  | .shattrimsa => shattrimsaLordPos nak

def DashaKind.cycleSumMilli : DashaKind → Nat
  | .vimshottari => 120000
  | .yogini => 36000
  | .ashtottari => 108000
  | .shodasottari => 116000
  | .dwadasottari => 112000
  | .panchottari => 105000
  | .chathuraaseethi => 84000
  | .shastihayani => 60000
  | .sataatbika => 100000
  | .dwisatpathi => 72000
  | .shattrimsa => 36000

theorem DashaKind.mdYearsAtPos_mod (k : DashaKind) (pos : Nat) :
    k.mdYearsAtPos (pos % k.cycleLen) = k.mdYearsAtPos pos := by
  cases k <;>
    simp only [DashaKind.mdYearsAtPos, DashaKind.cycleLen]
  · exact mdYearsMilli_mod pos
  · exact yoginiMdYearsMilli_mod pos
  · exact ashtottariMdYearsMilli_mod pos
  · exact shodasottariMdYearsMilli_mod pos
  · exact dwadasottariMdYearsMilli_mod pos
  · exact panchottariMdYearsMilli_mod pos
  · exact chathuraaseethiMdYearsMilli_mod pos
  · exact shastihayaniMdYearsMilli_mod pos
  · exact sataatbikaMdYearsMilli_mod pos
  · exact dwisatpathiMdYearsMilli_mod pos
  · exact shattrimsaMdYearsMilli_mod pos

theorem DashaKind.mdYearsAtPos_range_sum (k : DashaKind) (start : Nat) :
    ((List.range k.cycleLen).map
      (fun i => k.mdYearsAtPos (start + i))).sum = k.cycleSumMilli := by
  cases k <;>
    simp only [DashaKind.mdYearsAtPos, DashaKind.cycleLen,
      DashaKind.cycleSumMilli]
  · exact mdYearsMilli_range_sum start
  · exact yoginiMdYearsMilli_range_sum start
  · exact ashtottariMdYearsMilli_range_sum start
  · exact shodasottariMdYearsMilli_range_sum start
  · exact dwadasottariMdYearsMilli_range_sum start
  · exact panchottariMdYearsMilli_range_sum start
  · exact chathuraaseethiMdYearsMilli_range_sum start
  · exact shastihayaniMdYearsMilli_range_sum start
  · exact sataatbikaMdYearsMilli_range_sum start
  · exact dwisatpathiMdYearsMilli_range_sum start
  · exact shattrimsaMdYearsMilli_range_sum start

def rotateCycle (n base : Nat) : List Nat :=
  (List.range n).map (fun i => (base + i) % n)

theorem rotateCycle_length (n base : Nat) :
    (rotateCycle n base).length = n := by
  simp [rotateCycle]

theorem rotateCycle_mdYearsAtPos_sum (k : DashaKind) (seedPos : Nat) :
    ((rotateCycle k.cycleLen seedPos).map k.mdYearsAtPos).sum =
      k.cycleSumMilli := by
  unfold rotateCycle
  rw [List.map_map]
  have hmap : List.map (k.mdYearsAtPos ∘ fun i => (seedPos + i) % k.cycleLen)
      (List.range k.cycleLen) =
      List.map (fun i => k.mdYearsAtPos (seedPos + i)) (List.range k.cycleLen) := by
    apply List.map_congr_left
    intro i _
    exact DashaKind.mdYearsAtPos_mod k (seedPos + i)
  rw [hmap]
  exact DashaKind.mdYearsAtPos_range_sum k seedPos

theorem cloneChildDur_sum_le (n base parent : Nat) :
    ((rotateCycle n base).map (fun _ => parent / n)).sum ≤ parent := by
  rw [list_sum_map_const_nat_gen, rotateCycle_length]
  exact Nat.mul_div_le parent n

def DashaKind.cloneRootPositions (k : DashaKind) (seedPos : Nat) : List Nat :=
  emittedRows k.emissionCycles (rotateCycle k.cycleLen seedPos)

def DashaKind.cloneRootEntries (k : DashaKind) (seedPos : Nat) :
    List ChildCursorEntry :=
  cursorEntries k.mdYearsAtPos (k.cloneRootPositions seedPos)

theorem DashaKind.cloneRootEntries_length (k : DashaKind) (seedPos : Nat) :
    (k.cloneRootEntries seedPos).length =
      k.emissionCycles * k.cycleLen := by
  unfold DashaKind.cloneRootEntries DashaKind.cloneRootPositions
  rw [cursorEntries_length, emittedRows_length, rotateCycle_length]

theorem DashaKind.cloneRootEntries_sum (k : DashaKind) (seedPos : Nat) :
    ((k.cloneRootEntries seedPos).map (fun e => e.duration)).sum =
      k.emissionCycles * k.cycleSumMilli := by
  unfold DashaKind.cloneRootEntries
  rw [cursorEntries_duration_sum]
  unfold DashaKind.cloneRootPositions
  rw [emittedRows_map_sum, rotateCycle_mdYearsAtPos_sum]

def DashaKind.cloneRows (k : DashaKind) (depth seedPos : Nat) :
    List NominalRow :=
  (k.cloneRootEntries seedPos).flatMap (fun e =>
    emitNominalRows (rotateCycle k.cycleLen)
      (fun parent _ => parent / k.cycleLen)
      depth e.pos [e.pos] e.offset e.duration)

theorem DashaKind.cloneRows_length (k : DashaKind) (d seedPos : Nat) :
    (k.cloneRows (d + 1) seedPos).length = k.nominalRowCount (d + 1) := by
  unfold DashaKind.cloneRows
  rw [List.length_flatMap]
  have hlenChildren : ∀ pos,
      (rotateCycle k.cycleLen pos).length = k.cycleLen := by
    intro pos
    exact rotateCycle_length _ _
  have hmap : List.map
      (fun e => (emitNominalRows (rotateCycle k.cycleLen)
        (fun parent _ => parent / k.cycleLen) (d + 1) e.pos
          [e.pos] e.offset e.duration).length)
      (k.cloneRootEntries seedPos) =
      List.map (fun _ => k.cycleLen ^ d)
        (k.cloneRootEntries seedPos) := by
    apply List.map_congr_left
    intro e _
    exact emitNominalRows_length hlenChildren d e.pos [e.pos]
      e.offset e.duration
  rw [hmap, list_sum_map_const_nat_gen, DashaKind.cloneRootEntries_length]
  unfold DashaKind.nominalRowCount
  rw [Nat.mul_assoc, Nat.mul_comm k.cycleLen (k.cycleLen ^ d), ← Nat.pow_succ]

theorem DashaKind.cloneRows_sum_le (k : DashaKind) (d seedPos : Nat) :
    ((k.cloneRows (d + 1) seedPos).map
      (fun r => r.durationMilli)).sum ≤
      k.emissionCycles * k.cycleSumMilli := by
  unfold DashaKind.cloneRows
  rw [list_sum_map_flatMap_nominal]
  have hbound := list_sum_map_le_sum_nat (k.cloneRootEntries seedPos)
    (fun e => ((emitNominalRows (rotateCycle k.cycleLen)
      (fun parent _ => parent / k.cycleLen) (d + 1) e.pos
        [e.pos] e.offset e.duration).map
          (fun r => r.durationMilli)).sum)
    (fun e => e.duration)
    (by
      intro e _
      exact emitNominalRows_sum_le
        (fun pos p => cloneChildDur_sum_le k.cycleLen pos p)
        d e.pos [e.pos] e.offset e.duration)
  have hsum := DashaKind.cloneRootEntries_sum k seedPos
  rw [hsum] at hbound
  exact hbound

theorem DashaKind.cloneRows_bounds (k : DashaKind) (d seedPos : Nat) :
    ∀ r ∈ k.cloneRows (d + 1) seedPos,
      r.startMilli + r.durationMilli ≤ k.emissionCycles * k.cycleSumMilli := by
  intro r hr
  unfold DashaKind.cloneRows at hr
  rw [List.mem_flatMap] at hr
  obtain ⟨e, he, hmem⟩ := hr
  have hb := emitNominalRows_bounds
    (fun pos p => cloneChildDur_sum_le k.cycleLen pos p)
    d e.pos [e.pos] e.offset e.duration r hmem
  have heBound := cursorEntries_offset_add_duration_le_sum
    k.mdYearsAtPos (k.cloneRootPositions seedPos) e he
  have hsum' : ((k.cloneRootPositions seedPos).map k.mdYearsAtPos).sum =
      k.emissionCycles * k.cycleSumMilli := by
    have h := DashaKind.cloneRootEntries_sum k seedPos
    unfold DashaKind.cloneRootEntries at h
    rw [cursorEntries_duration_sum] at h
    exact h
  rw [hsum'] at heBound
  exact Nat.le_trans hb.2.1 heBound

theorem DashaKind.cloneRows_ordered (k : DashaKind) (d seedPos : Nat) :
    NominalRowsOrdered (k.cloneRows (d + 1) seedPos) := by
  unfold DashaKind.cloneRows
  apply ordered_flatMap_entries
    (fun e => emitNominalRows (rotateCycle k.cycleLen)
      (fun parent _ => parent / k.cycleLen) (d + 1) e.pos
        [e.pos] e.offset e.duration) 0
  · exact cursorEntries_contiguous _ _
  · intro e _
    exact emitNominalRows_ordered
      (fun pos p => cloneChildDur_sum_le k.cycleLen pos p)
      d e.pos [e.pos] e.offset e.duration
  · intro e _ r hr
    have hb := emitNominalRows_bounds
      (fun pos p => cloneChildDur_sum_le k.cycleLen pos p)
      d e.pos [e.pos] e.offset e.duration r hr
    exact ⟨by simpa using hb.1, by simpa using hb.2.1⟩

def DashaKind.emissionRows (k : DashaKind) (depth nak : Nat) :
    List NominalRow :=
  match k with
  | .vimshottari =>
      vimEmissionRows 1 depth (k.seedCyclePos nak) false
  | _ => k.cloneRows depth (k.seedCyclePos nak)

theorem DashaKind.emissionRows_length (k : DashaKind) (d nak : Nat) :
    (k.emissionRows (d + 1) nak).length = k.nominalRowCount (d + 1) := by
  cases k with
  | vimshottari =>
      simp only [DashaKind.emissionRows]
      rw [vimEmissionRows_length]
      unfold DashaKind.nominalRowCount
      simp [vimNominalRowCount, vimEmissionCycles, DashaKind.emissionCycles,
        DashaKind.cycleLen]
      -- maybe arithmetic unfolded
  | yogini => exact DashaKind.cloneRows_length _ _ _
  | ashtottari => exact DashaKind.cloneRows_length _ _ _
  | shodasottari => exact DashaKind.cloneRows_length _ _ _
  | dwadasottari => exact DashaKind.cloneRows_length _ _ _
  | panchottari => exact DashaKind.cloneRows_length _ _ _
  | chathuraaseethi => exact DashaKind.cloneRows_length _ _ _
  | shastihayani => exact DashaKind.cloneRows_length _ _ _
  | sataatbika => exact DashaKind.cloneRows_length _ _ _
  | dwisatpathi => exact DashaKind.cloneRows_length _ _ _
  | shattrimsa => exact DashaKind.cloneRows_length _ _ _


theorem emittedRows_one {α : Type} (rows : List α) :
    emittedRows 1 rows = rows := by
  simp [emittedRows]

theorem vimRootCycleRows_bounds (opt d seedPos : Nat)
    (hopt1 : 1 ≤ opt) (hopt6 : opt ≤ 6) :
    ∀ r ∈ vimRootCycleRows opt (d + 1) seedPos,
      0 ≤ r.startMilli ∧
        r.startMilli + r.durationMilli ≤ 120000 ∧
        r.durationMilli ≤ 120000 := by
  intro r hr
  unfold vimRootCycleRows at hr
  rw [List.mem_flatMap] at hr
  obtain ⟨e, he, hmem⟩ := hr
  have hb := emitNominalRows_bounds
    (fun pos p => nominalChildMilli_vimChildPositions_sum_le p opt pos
      hopt1 hopt6)
    d e.pos [e.pos] e.offset e.duration r hmem
  unfold vimRootEntries at he
  have heBound := cursorEntries_offset_add_duration_le_sum mdYearsMilli
    ((List.range 9).map (fun i => (seedPos + i) % 9)) e he
  have hpossum : (((List.range 9).map
      (fun i => (seedPos + i) % 9)).map mdYearsMilli).sum = 120000 := by
    have h := vimRootEntries_sum seedPos
    unfold vimRootEntries at h
    rw [cursorEntries_duration_sum] at h
    exact h
  rw [hpossum] at heBound
  have htotal : e.offset + e.duration ≤ 120000 := heBound
  have hle : r.startMilli + r.durationMilli ≤ 120000 :=
    Nat.le_trans hb.2.1 htotal
  have hdur : r.durationMilli ≤ 120000 := by
    have hd := hb.2.2
    have hee : e.duration ≤ 120000 := by omega
    omega
  exact ⟨Nat.zero_le _, hle, hdur⟩

theorem DashaKind.emissionRows_sum_le (k : DashaKind) (d nak : Nat) :
    ((k.emissionRows (d + 1) nak).map
      (fun r => r.durationMilli)).sum ≤
      k.emissionCycles * k.cycleSumMilli := by
  cases k with
  | vimshottari =>
      simp only [DashaKind.emissionRows]
      have h := vimEmissionRows_sum_le 1 d
        (DashaKind.seedCyclePos .vimshottari nak) false
        (by decide) (by decide)
      simpa [vimEmissionCycles, DashaKind.emissionCycles,
        DashaKind.cycleSumMilli] using h
  | yogini => exact DashaKind.cloneRows_sum_le _ _ _
  | ashtottari => exact DashaKind.cloneRows_sum_le _ _ _
  | shodasottari => exact DashaKind.cloneRows_sum_le _ _ _
  | dwadasottari => exact DashaKind.cloneRows_sum_le _ _ _
  | panchottari => exact DashaKind.cloneRows_sum_le _ _ _
  | chathuraaseethi => exact DashaKind.cloneRows_sum_le _ _ _
  | shastihayani => exact DashaKind.cloneRows_sum_le _ _ _
  | sataatbika => exact DashaKind.cloneRows_sum_le _ _ _
  | dwisatpathi => exact DashaKind.cloneRows_sum_le _ _ _
  | shattrimsa => exact DashaKind.cloneRows_sum_le _ _ _

theorem DashaKind.emissionRows_bounds (k : DashaKind) (d nak : Nat) :
    ∀ r ∈ k.emissionRows (d + 1) nak,
      r.startMilli + r.durationMilli ≤ k.emissionCycles * k.cycleSumMilli := by
  cases k with
  | vimshottari =>
      intro r hr
      simp only [DashaKind.emissionRows] at hr
      unfold vimEmissionRows at hr
      rw [vimEmissionCycles_normal, emittedRows_one] at hr
      have h := vimRootCycleRows_bounds 1 d
        (DashaKind.seedCyclePos .vimshottari nak) (by decide) (by decide) r hr
      have hbound : r.startMilli + r.durationMilli ≤ 120000 := h.2.1
      simpa [DashaKind.emissionCycles, DashaKind.cycleSumMilli] using hbound
  | yogini => exact DashaKind.cloneRows_bounds _ _ _
  | ashtottari => exact DashaKind.cloneRows_bounds _ _ _
  | shodasottari => exact DashaKind.cloneRows_bounds _ _ _
  | dwadasottari => exact DashaKind.cloneRows_bounds _ _ _
  | panchottari => exact DashaKind.cloneRows_bounds _ _ _
  | chathuraaseethi => exact DashaKind.cloneRows_bounds _ _ _
  | shastihayani => exact DashaKind.cloneRows_bounds _ _ _
  | sataatbika => exact DashaKind.cloneRows_bounds _ _ _
  | dwisatpathi => exact DashaKind.cloneRows_bounds _ _ _
  | shattrimsa => exact DashaKind.cloneRows_bounds _ _ _

theorem DashaKind.emissionRows_ordered (k : DashaKind) (d nak : Nat) :
    NominalRowsOrdered (k.emissionRows (d + 1) nak) := by
  cases k with
  | vimshottari =>
      simp only [DashaKind.emissionRows]
      unfold vimEmissionRows
      rw [vimEmissionCycles_normal, emittedRows_one]
      exact vimRootCycleRows_ordered 1 d _ (by decide) (by decide)
  | yogini => exact DashaKind.cloneRows_ordered _ _ _
  | ashtottari => exact DashaKind.cloneRows_ordered _ _ _
  | shodasottari => exact DashaKind.cloneRows_ordered _ _ _
  | dwadasottari => exact DashaKind.cloneRows_ordered _ _ _
  | panchottari => exact DashaKind.cloneRows_ordered _ _ _
  | chathuraaseethi => exact DashaKind.cloneRows_ordered _ _ _
  | shastihayani => exact DashaKind.cloneRows_ordered _ _ _
  | sataatbika => exact DashaKind.cloneRows_ordered _ _ _
  | dwisatpathi => exact DashaKind.cloneRows_ordered _ _ _
  | shattrimsa => exact DashaKind.cloneRows_ordered _ _ _

-- Ujjain chart (Moon 306782 milli-degrees): nak 23 -> Vimshottari Rahu
-- (cycle position 5), start period 18 years; depth-1/2/6 counts and
-- multiplicities.
example : nakIdx 306782 = 23 := by decide
example : lordPosOfNak (nakIdx 306782) = 5 := by decide
example : vimTreeRows 1 1 5 =
    [{ lords := [5], startMilli := 0, durationMilli := 18000 }] := by decide
example : nominalChildMilli 18000 5 = 2700 := by decide
example : (vimRootCycleRows 1 2 5).length = 81 := by
  rw [vimRootCycleRows_length]
example : (vimEmissionRows 1 6 5 false).length = 531441 := by
  rw [vimEmissionRows_length]
  decide
example : (vimEmissionRows 1 6 5 true).length = 1594323 := by
  rw [vimEmissionRows_length]
  decide
example : ((vimRootCycleRows 1 3 5).map
    (fun r => r.durationMilli)).sum ≤ 120000 := by
  exact vimRootCycleRows_sum_le 1 2 5 (by decide) (by decide)
example : ((vimClampedChildRows 1 5 0 18000).map
    (fun r => r.durationMilli)).sum = 18000 := by
  rw [vimClampedChildRows_sum 1 5 0 18000 (by decide) (by decide)]
example : ((rotateCycle 9 5).map mdYearsMilli).sum = 120000 := by decide
example : DashaKind.vimshottari.cycleSumMilli = 120000 := rfl
example : DashaKind.yogini.cycleSumMilli = 36000 := rfl
example : (DashaKind.emissionRows .vimshottari 2 (nakIdx 306782)).length = 81 := by
  rw [DashaKind.emissionRows_length]
  decide
example : (DashaKind.emissionRows .yogini 1 (nakIdx 306782)).length = 24 := by
  rw [DashaKind.emissionRows_length]
  decide
example : (DashaKind.emissionRows .shastihayani 1 23).length = 16 := by
  rw [DashaKind.emissionRows_length]
  decide
example : (DashaKind.emissionRows .dwisatpathi 3 23).length = 1024 := by
  rw [DashaKind.emissionRows_length]
  decide
example : (DashaKind.emissionRows .shattrimsa 4 23).length = 12288 := by
  rw [DashaKind.emissionRows_length]
  decide
example : DashaKind.shattrimsa.emissionCycles = 3 := rfl
example : DashaKind.shastihayani.emissionCycles = 2 := rfl
example : DashaKind.dwisatpathi.emissionCycles = 2 := rfl
example : DashaKind.yogini.emissionCycles = 3 := rfl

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
