/-!
# Sphutas & Upagrahas (Pure Milli-Degree Arithmetic)

Exact `Nat` mirror of all 14 sphuta formulas in `crates/jyotish-sphuta/src/sphuta.rs`
modulo `circleMilli = 360000` (`0.001°` resolution), plus classical 8-part
day/night ruler schedules for Gulika/Maandi and other Upagrahas.
-/

namespace LeanSpecFull.Sphuta

def circleMilli : Nat := 360000

def modCircle (x : Nat) : Nat := x % circleMilli

theorem modCircle_lt (x : Nat) : modCircle x < circleMilli :=
  Nat.mod_lt x (by decide : 0 < circleMilli)

/-- `yogi` offset: `93°20' = 93333` milli-degrees (exact third `280000/3`). -/
def yogiOffsetMilli : Nat := 93333
/-- `avayogi` offset from yogi: `186°40' = 186667` milli-degrees (exact `560000/3`). -/
def avayogiOffsetMilli : Nat := 186667

def triSphuta (moon lagna gulika : Nat) : Nat := modCircle (moon + lagna + gulika)
def chaturSphuta (sun moon lagna gulika : Nat) : Nat := modCircle (sun + triSphuta moon lagna gulika)
def panchaSphuta (rahu sun moon lagna gulika : Nat) : Nat := modCircle (rahu + chaturSphuta sun moon lagna gulika)
def pranaSphuta (lagna gulika : Nat) : Nat := modCircle (5 * lagna + gulika)
def dehaSphuta (moon gulika : Nat) : Nat := modCircle (8 * moon + gulika)
def mrityuSphuta (gulika sun : Nat) : Nat := modCircle (7 * gulika + sun)
def sookshmaTriSphuta (sun moon lagna gulika : Nat) : Nat :=
  modCircle (pranaSphuta lagna gulika + dehaSphuta moon gulika + mrityuSphuta gulika sun)
def beejaSphuta (sun jupiter venus : Nat) : Nat := modCircle (sun + jupiter + venus)
def kshetraSphuta (moon jupiter mars : Nat) : Nat := modCircle (moon + jupiter + mars)
def tithiSphuta (sun moon : Nat) : Nat := (moon + circleMilli - (sun % circleMilli)) % circleMilli
def yogaSphuta (sun moon : Nat) : Nat := modCircle (moon + sun)
def rahuTithiSphuta (sun rahu : Nat) : Nat := (rahu + circleMilli - (sun % circleMilli)) % circleMilli
def yogiSphuta (sun moon : Nat) : Nat := modCircle (moon + sun + yogiOffsetMilli)
def avayogiSphuta (sun moon : Nat) : Nat := modCircle (yogiSphuta sun moon + avayogiOffsetMilli)

/-- Algebraic identity: `chatur = Sun + Moon + Lagna + Gulika (mod 360°)`. -/
theorem chaturSphuta_eq (s m l g : Nat) :
    chaturSphuta s m l g = modCircle (s + m + l + g) := by
  unfold chaturSphuta triSphuta modCircle circleMilli
  omega

/-- Algebraic identity: `pancha = Rahu + Sun + Moon + Lagna + Gulika (mod 360°)`. -/
theorem panchaSphuta_eq (r s m l g : Nat) :
    panchaSphuta r s m l g = modCircle (r + s + m + l + g) := by
  unfold panchaSphuta chaturSphuta triSphuta modCircle circleMilli
  omega

/-- Algebraic identity: `sookshma_tri = Sun + 8*Moon + 5*Lagna + 9*Gulika (mod 360°)`. -/
theorem sookshmaTriSphuta_eq (s m l g : Nat) :
    sookshmaTriSphuta s m l g = modCircle (s + 8 * m + 5 * l + 9 * g) := by
  unfold sookshmaTriSphuta pranaSphuta dehaSphuta mrityuSphuta modCircle circleMilli
  omega

/-- Every sphuta longitude lies strictly in `[0, 360000)`. -/
theorem all_sphutas_lt_circle (r s m l g j v ma : Nat) :
    triSphuta m l g < circleMilli ∧
    chaturSphuta s m l g < circleMilli ∧
    panchaSphuta r s m l g < circleMilli ∧
    pranaSphuta l g < circleMilli ∧
    dehaSphuta m g < circleMilli ∧
    mrityuSphuta g s < circleMilli ∧
    sookshmaTriSphuta s m l g < circleMilli ∧
    beejaSphuta s j v < circleMilli ∧
    kshetraSphuta m j ma < circleMilli ∧
    tithiSphuta s m < circleMilli ∧
    yogaSphuta s m < circleMilli ∧
    rahuTithiSphuta s r < circleMilli ∧
    yogiSphuta s m < circleMilli ∧
    avayogiSphuta s m < circleMilli := by
  refine ⟨modCircle_lt _, modCircle_lt _, modCircle_lt _, modCircle_lt _, modCircle_lt _,
          modCircle_lt _, modCircle_lt _, modCircle_lt _, modCircle_lt _,
          Nat.mod_lt _ (by decide), modCircle_lt _, Nat.mod_lt _ (by decide),
          modCircle_lt _, modCircle_lt _⟩

/-- Exact classical daytime 8-part ruler index (`0..=6` = Sun..Saturn, `7` = lordless)
for weekday `vaara ∈ 0..=6` (0=Sunday..6=Saturday), rotating `[0,1,2,3,4,5,6,7]`. -/
def dayRulerAt (vaara part : Nat) : Nat :=
  (vaara % 7 + part % 8) % 8

/-- Exact classical nighttime 8-part ruler index (`0..=6` = Sun..Saturn, `7` = lordless).
Starts at the 5th weekday from `vaara` (`(vaara + 4) % 7`, never the lordless
slot), then rotates the 8-slot cycle `[0,1,2,3,4,5,6,7]`. -/
def nightRulerAt (vaara part : Nat) : Nat :=
  ((vaara % 7 + 4) % 7 + part % 8) % 8

/-- Gulika (Saturn's) daytime 8th-part index `0..=6` (Saturday=0..Sunday=6). -/
def gulikaDayPart (vaara : Nat) : Nat := (6 + 8 - (vaara % 7)) % 8

/-- Gulika (Saturn's) nighttime 8th-part index `0..=6`. -/
def gulikaNightPart (vaara : Nat) : Nat := (6 + 8 - (vaara % 7 + 4) % 7) % 8

theorem gulikaDayPart_correct (vaara : Nat) :
    dayRulerAt vaara (gulikaDayPart vaara) = 6 := by
  unfold dayRulerAt gulikaDayPart
  omega

theorem gulikaNightPart_correct (vaara : Nat) :
    nightRulerAt vaara (gulikaNightPart vaara) = 6 := by
  unfold nightRulerAt gulikaNightPart
  omega

theorem gulikaNightPart_lt_7 (vaara : Nat) : gulikaNightPart vaara < 7 := by
  unfold gulikaNightPart
  omega

example : gulikaNightPart 3 = 6 := by decide  -- Wednesday night
example : gulikaNightPart 4 = 5 := by decide  -- Thursday night
example : gulikaNightPart 5 = 4 := by decide  -- Friday night
example : gulikaNightPart 6 = 3 := by decide  -- Saturday night

theorem gulikaDayPart_lt_7 (vaara : Nat) : gulikaDayPart vaara < 7 := by
  unfold gulikaDayPart
  omega

/-- Classical night Gulika/Maandi interval: `sunset → nextSunrise`, part duration = `span / 8`. -/
def nightPartStart (sunset nextSunrise part : Nat) : Nat :=
  sunset + part * (nextSunrise - sunset) / 8

theorem nightPartStart_in_night {sunset nextSunrise part : Nat}
    (h : sunset ≤ nextSunrise) (hp : part ≤ 8) :
    sunset ≤ nightPartStart sunset nextSunrise part ∧
    nightPartStart sunset nextSunrise part ≤ nextSunrise := by
  unfold nightPartStart
  constructor
  · omega
  · have hmul : part * (nextSunrise - sunset) ≤ (nextSunrise - sunset) * 8 := by
      have h1 := Nat.mul_le_mul_right (nextSunrise - sunset) hp
      omega
    have hdiv : part * (nextSunrise - sunset) / 8 ≤ nextSunrise - sunset :=
      Nat.div_le_of_le_mul (by omega)
    omega

end LeanSpecFull.Sphuta
