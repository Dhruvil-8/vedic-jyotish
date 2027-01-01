/-!
# Classical Yogas (Benefics, Pancha Mahapurusha, Gaja Kesari, Budhaditya, Neecha-Bhanga)

Pure-integer Lean 4 formalization of classical *BPHS* yoga rules.
Deliberately uses classical Vedic Jyotish (no PyJHora Lagna-in-Mercury bug!).
-/

namespace LeanSpecFull.Yogas

/-- Natural benefics (Jupiter=4, Venus=5) and malefics (Sun=0, Mars=2, Saturn=6, Rahu=7, Ketu=8). -/
def isNaturalBenefic (p : Nat) : Bool := p == 4 || p == 5
def isNaturalMalefic (p : Nat) : Bool := p == 0 || p == 2 || p == 6 || p == 7 || p == 8

/-- Moon beneficence by tithi (`1..=15` Shukla = benefic, `16..=30` Krishna = malefic). -/
def isMoonBenefic (tithi : Nat) : Bool := 1 ≤ tithi && tithi ≤ 15

/-- Is `sign` a kendra (1st, 4th, 7th, 10th) from `base` sign? -/
def isKendraFrom (base target : Nat) : Bool :=
  match (target % 12 + 12 - base % 12) % 12 with
  | 0 | 3 | 6 | 9 => true
  | _ => false

theorem isKendraFrom_refl (s : Nat) : isKendraFrom s s = true := by
  unfold isKendraFrom
  simp

theorem isKendraFrom_symm (a b : Nat) : isKendraFrom a b = isKendraFrom b a := by
  unfold isKendraFrom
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

/-- Is `sign` a trikona (1st, 5th, 9th) from `base` sign? -/
def isTrikonaFrom (base target : Nat) : Bool :=
  match (target % 12 + 12 - base % 12) % 12 with
  | 0 | 4 | 8 => true
  | _ => false

theorem isTrikonaFrom_symm (a b : Nat) : isTrikonaFrom a b = isTrikonaFrom b a := by
  unfold isTrikonaFrom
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

/-- Is planet `p` (Mars=2, Merc=3, Jup=4, Ven=5, Sat=6) in its own or exaltation sign? -/
def isOwnOrExalted (p sign : Nat) : Bool :=
  match p, sign % 12 with
  | 2, 0 | 2, 7 | 2, 9 => true   -- Mars: Aries, Scorpio, Capricorn
  | 3, 2 | 3, 5        => true   -- Mercury: Gemini, Virgo
  | 4, 3 | 4, 8 | 4, 11 => true  -- Jupiter: Cancer, Sagittarius, Pisces
  | 5, 1 | 5, 6 | 5, 11 => true  -- Venus: Taurus, Libra, Pisces
  | 6, 6 | 6, 9 | 6, 10 => true  -- Saturn: Libra, Capricorn, Aquarius
  | _, _ => false

/-- Pancha Mahapurusha Yoga (Ruchaka, Bhadra, Hamsa, Malavya, Sasa):
planet (2..=6) in own or exaltation sign AND in a kendra from Lagna. -/
def hasMahapurusha (p planetSign lagnaSign : Nat) : Bool :=
  p ≥ 2 && p ≤ 6 && isOwnOrExalted p planetSign && isKendraFrom lagnaSign planetSign

/-- Gaja Kesari Yoga (BPHS 36.3-4): Jupiter in a kendra (1st, 4th, 7th,
10th) from Lagna OR Moon, conjoined/aspected by another benefic
(`beneficSupport`), and not debilitated, combust, or in an enemy sign
(`jupiterStrong`). The last two chart-level conditions are supplied as
booleans by the evaluator. -/
def hasGajaKesari (lagnaSign moonSign jupiterSign : Nat)
    (beneficSupport jupiterStrong : Bool) : Bool :=
  (isKendraFrom lagnaSign jupiterSign || isKendraFrom moonSign jupiterSign) &&
    beneficSupport && jupiterStrong

theorem gajaKesari_implies_kendra (l m j : Nat) (s t : Bool)
    (h : hasGajaKesari l m j s t = true) :
    isKendraFrom l j = true ∨ isKendraFrom m j = true := by
  unfold hasGajaKesari at h
  have h1 : ((isKendraFrom l j || isKendraFrom m j) && s) = true :=
    (Bool.and_eq_true_iff.mp h).1
  have h2 : (isKendraFrom l j || isKendraFrom m j) = true :=
    (Bool.and_eq_true_iff.mp h1).1
  simpa [Bool.or_eq_true] using h2

/-- Budhaditya Yoga: Sun and Mercury in the same sign. -/
def hasBudhaditya (sunSign mercSign : Nat) : Bool :=
  sunSign % 12 == mercSign % 12

/-- Chandra Mangala Yoga: Moon and Mars in the same sign (classical primary
form) or in mutual 7th-house aspect (widely accepted extended form). -/
def hasChandraMangala (moonSign marsSign : Nat) : Bool :=
  let d := (marsSign % 12 + 12 - moonSign % 12) % 12
  d == 0 || d == 6

/-- Neecha-Bhanga cancellation rule: the debilitation lord OR the exaltation
lord of the debilitated sign is in a kendra from Lagna or Moon. This is a
partial necessary-condition model of the five classical cancellation rules. -/
def hasNeechaBhangaKendra (debilLordSign exaltLordSign lagnaSign moonSign : Nat) : Bool :=
  isKendraFrom lagnaSign debilLordSign ||
  isKendraFrom moonSign debilLordSign ||
  isKendraFrom lagnaSign exaltLordSign ||
  isKendraFrom moonSign exaltLordSign

/-- Concrete self-checks. -/
example : hasMahapurusha 4 3 0 = true := by decide   -- Jupiter exalted in Cancer, 4th from Aries = Hamsa!
example : hasMahapurusha 2 9 0 = true := by decide   -- Mars exalted in Capricorn, 10th from Aries = Ruchaka!
example : hasMahapurusha 6 6 3 = true := by decide   -- Saturn exalted in Libra, 4th from Cancer = Sasa!
example : hasGajaKesari 0 0 3 true true = true := by decide  -- Jupiter Cancer 4th from Aries/Moon
example : hasGajaKesari 0 0 9 true false = false := by decide -- debilitated Jupiter is not Gaja Kesari

end LeanSpecFull.Yogas
