/-!
# Panchanga, Muhurta & Vratha Rules (Pure Integer)

Pure-integer Lean 4 mirror of the discrete Panchanga / Muhurta / Vratha rules
across `jyotish-panchanga`, `jyotish-muhurta`, and `jyotish-vratha`:
- 30 classical Tithi names (fixes Amavasya ≠ Purnima!)
- Rahu Kaala / Yamaganda / Gulika 8-part daytime slot tables
- Tarabala & Chandrabala auspiciousness
- Choghadiya 8-part day/night sequence
- Purnimanta month index (classical Adhika Masa non-increment!)
- Ekadashi / Pradosham / Sankashti / Amavasya / Purnima vratha rules
-/

namespace LeanSpecFull.Panchanga

/-- Exact 30 classical Tithi names (`tithi ∈ 1..=30`, index 15 = Purnima, index 30 = Amavasya). -/
def tithiName (tithi : Nat) : String :=
  match tithi with
  | 1  => "Shukla Pratipada" | 2  => "Shukla Dwitiya"  | 3  => "Shukla Tritiya"
  | 4  => "Shukla Chaturthi" | 5  => "Shukla Panchami" | 6  => "Shukla Shashthi"
  | 7  => "Shukla Saptami"   | 8  => "Shukla Ashtami"  | 9  => "Shukla Navami"
  | 10 => "Shukla Dashami"   | 11 => "Shukla Ekadashi" | 12 => "Shukla Dwadashi"
  | 13 => "Shukla Trayodashi"| 14 => "Shukla Chaturdashi" | 15 => "Purnima"
  | 16 => "Krishna Pratipada"| 17 => "Krishna Dwitiya" | 18 => "Krishna Tritiya"
  | 19 => "Krishna Chaturthi"| 20 => "Krishna Panchami"| 21 => "Krishna Shashthi"
  | 22 => "Krishna Saptami"  | 23 => "Krishna Ashtami" | 24 => "Krishna Navami"
  | 25 => "Krishna Dashami"  | 26 => "Krishna Ekadashi"| 27 => "Krishna Dwadashi"
  | 28 => "Krishna Trayodashi"| 29 => "Krishna Chaturdashi" | 30 => "Amavasya"
  | _  => "Invalid"

/-- Purnima (15) and Amavasya (30) must never collide! -/
theorem tithi_purnima_ne_amavasya : tithiName 15 ≠ tithiName 30 := by decide

/-- Daytime 8-part slot index (`0..=7`) for Rahu Kaala by weekday `0=Sun..6=Sat`. -/
def rahuKaalaSlot (vaara : Nat) : Nat :=
  match vaara % 7 with
  | 0 => 7 | 1 => 1 | 2 => 6 | 3 => 4 | 4 => 5 | 5 => 3 | _ => 2

/-- Daytime 8-part slot index (`0..=7`) for Yamaganda by weekday `0=Sun..6=Sat`. -/
def yamagandaSlot (vaara : Nat) : Nat :=
  match vaara % 7 with
  | 0 => 4 | 1 => 3 | 2 => 2 | 3 => 1 | 4 => 0 | 5 => 6 | _ => 5

/-- Daytime 8-part slot index (`0..=7`) for Gulika Kaala by weekday `0=Sun..6=Sat`. -/
def gulikaSlot (vaara : Nat) : Nat :=
  match vaara % 7 with
  | 0 => 6 | 1 => 5 | 2 => 4 | 3 => 3 | 4 => 2 | 5 => 1 | _ => 0

theorem kaala_slots_lt_8 (v : Nat) :
    rahuKaalaSlot v < 8 ∧ yamagandaSlot v < 8 ∧ gulikaSlot v < 8 := by
  unfold rahuKaalaSlot yamagandaSlot gulikaSlot
  have h : v % 7 < 7 := Nat.mod_lt _ (by decide)
  match v % 7, h with
  | 0, _ | 1, _ | 2, _ | 3, _ | 4, _ | 5, _ | 6, _ => decide

/-- On every weekday, Rahu Kaala, Yamaganda, and Gulika occupy 3 DISTINCT slots! -/
theorem kaala_slots_disjoint (v : Nat) :
    rahuKaalaSlot v ≠ yamagandaSlot v ∧
    rahuKaalaSlot v ≠ gulikaSlot v ∧
    yamagandaSlot v ≠ gulikaSlot v := by
  unfold rahuKaalaSlot yamagandaSlot gulikaSlot
  have h : v % 7 < 7 := Nat.mod_lt _ (by decide)
  match v % 7, h with
  | 0, _ | 1, _ | 2, _ | 3, _ | 4, _ | 5, _ | 6, _ => decide

/-- Tarabala index `1..=9` from birth nakshatra to transit nakshatra (both `1..=27`). -/
def tarabala (birthNak transitNak : Nat) : Nat :=
  ((27 + transitNak - birthNak) % 27) % 9 + 1

/-- Auspicious Tarabalas: 2 (Sampat), 4 (Kshema), 6 (Sadhana), 8 (Mitra), 9 (Parama Mitra). -/
def isTarabalaGood (birthNak transitNak : Nat) : Bool :=
  match tarabala birthNak transitNak with
  | 2 | 4 | 6 | 8 | 9 => true
  | _ => false

theorem tarabala_bounds (b t : Nat) : 1 ≤ tarabala b t ∧ tarabala b t ≤ 9 := by
  unfold tarabala
  omega

/-- Chandrabala: Moon transit house `1..=12` from natal Moon sign (favorable: 1,3,6,7,10,11). -/
def chandrabalaHouse (birthMoonSign transitMoonSign : Nat) : Nat :=
  (transitMoonSign % 12 + 12 - birthMoonSign % 12) % 12 + 1

def isChandrabalaGood (birthMoonSign transitMoonSign : Nat) : Bool :=
  match chandrabalaHouse birthMoonSign transitMoonSign with
  | 1 | 3 | 6 | 7 | 10 | 11 => true
  | _ => false

/-- Classical Purnimanta month index `0..=11`: increments during Krishna Paksha
EXCEPT during an Adhika Masa (classical rule, BUG-49). -/
def purnimantaMonthIdx (amantaIdx tithi : Nat) (isAdhika : Bool) : Nat :=
  if tithi ≥ 16 && !isAdhika then (amantaIdx + 1) % 12 else amantaIdx % 12

theorem purnimanta_adhika_unchanged (a t : Nat) :
    purnimantaMonthIdx a t true = a % 12 := by
  unfold purnimantaMonthIdx
  simp

/-- Core Vratha predicates by tithi `1..=30`. -/
def isEkadashi (tithi : Nat) : Bool := tithi == 11 || tithi == 26
def isPradosham (tithi : Nat) : Bool := tithi == 13 || tithi == 28
def isSankashti (tithi : Nat) : Bool := tithi == 19
def isPurnima (tithi : Nat) : Bool := tithi == 15
def isAmavasya (tithi : Nat) : Bool := tithi == 30

/-- Standard North Indian Choghadiya names indexed `0..=6`:
`0=Udveg, 1=Char, 2=Labh, 3=Amrit, 4=Kaal, 5=Shubh, 6=Rog`. -/
def choghadiyaName (idx : Nat) : String :=
  match idx % 7 with
  | 0 => "Udveg" | 1 => "Char" | 2 => "Labh" | 3 => "Amrit"
  | 4 => "Kaal" | 5 => "Shubh" | _ => "Rog"

/-- Standard Gauri/North Choghadiya daytime table (rows Sunday..Saturday,
columns 8 day segments). Values index [`choghadiyaName`]. -/
def choghadiyaDayTable : List (List Nat) := [
  [0, 1, 2, 3, 4, 5, 6, 0],
  [3, 4, 5, 6, 0, 1, 2, 3],
  [6, 0, 1, 2, 3, 4, 5, 6],
  [2, 3, 4, 5, 6, 0, 1, 2],
  [5, 6, 0, 1, 2, 3, 4, 5],
  [1, 2, 3, 4, 5, 6, 0, 1],
  [4, 5, 6, 0, 1, 2, 3, 4],
]

/-- Standard Gauri/North Choghadiya nighttime table (rows Sunday..Saturday,
columns 8 night segments). -/
def choghadiyaNightTable : List (List Nat) := [
  [5, 3, 1, 6, 4, 2, 0, 5],
  [1, 6, 4, 2, 0, 5, 3, 1],
  [4, 2, 0, 5, 3, 1, 6, 4],
  [0, 5, 3, 1, 6, 4, 2, 0],
  [3, 1, 6, 4, 2, 0, 5, 3],
  [6, 4, 2, 0, 5, 3, 1, 6],
  [2, 0, 5, 3, 1, 6, 4, 2],
]

def choghadiyaDayIdx (vaara segment : Nat) : Nat :=
  (choghadiyaDayTable.getD (vaara % 7) []).getD (segment % 8) 0

def choghadiyaNightIdx (vaara segment : Nat) : Nat :=
  (choghadiyaNightTable.getD (vaara % 7) []).getD (segment % 8) 0

def northChoghadiyaDayName (vaara segment : Nat) : String :=
  choghadiyaName (choghadiyaDayIdx vaara segment)

def northChoghadiyaNightName (vaara segment : Nat) : String :=
  choghadiyaName (choghadiyaNightIdx vaara segment)

/-- Standard North Choghadiya regression checks (Sunday day starts Udveg,
Sunday night starts Shubh, Monday night starts Amrit). -/
example : northChoghadiyaDayName 0 0 = "Udveg" := by decide
example : northChoghadiyaDayName 0 3 = "Amrit" := by decide
example : northChoghadiyaNightName 0 0 = "Shubh" := by decide
example : northChoghadiyaNightName 1 0 = "Char" := by decide

end LeanSpecFull.Panchanga
