import LeanSpecFull.Match
import LeanSpecFull.Chart
import LeanSpecFull.Sphuta
import LeanSpecFull.RasiDashas
import LeanSpecFull.Strengths
import LeanSpecFull.Longevity
import LeanSpecFull.Yogas
import LeanSpecFull.Tajaka
import LeanSpecFull.Panchanga

/-!
# LeanSpecFull — Complete Pure Vedic Jyotish Formula Suite

Umbrella module importing all 9 pure-integer Jyotish domain modules and
exposing `leanSpecFullCli` for automated differential checking against
the Rust crates.
-/

namespace LeanSpecFull

private def parseNat (s : String) : Option Nat := s.toNat?

private def handleLine (line : String) : String :=
  let toks := line.trimAscii.toString.splitOn " "
  match toks with
  | ["M", bn, bp, gn, gp] =>
    match parseNat bn, parseNat bp, parseNat gn, parseNat gp with
    | some bn, some bp, some gn, some gp =>
      let r := Match.computeNorth bn bp gn gp false
      s!"{r.varna2} {r.vashya2} {r.gana2} {r.tara2} {r.yoni2} {r.maitri2} {r.bhakoot2} {r.nadi2} {r.total2}"
    | _, _, _, _ => "ERR bad_args"
  | ["ARUDHA", h, l] =>
    match parseNat h, parseNat l with
    | some h, some l => toString (Chart.arudhaSign h l)
    | _, _ => "ERR bad_args"
  | ["RASI_DRISHTI", a, b] =>
    match parseNat a, parseNat b with
    | some a, some b => if Chart.rasiAspects a b then "1" else "0"
    | _, _ => "ERR bad_args"
  | ["COMBUST", p, retro, sun, pl] =>
    match parseNat p, parseNat retro, parseNat sun, parseNat pl with
    | some p, some retro, some sun, some pl =>
      if Tajaka.isCombust p (retro != 0) sun pl then "1" else "0"
    | _, _, _, _ => "ERR bad_args"
  | ["DIG", pl, cusp] =>
    match parseNat pl, parseNat cusp with
    | some pl, some cusp => toString (Strengths.digBalaMilli pl cusp)
    | _, _ => "ERR bad_args"
  | ["PAKSHA", sun, moon, ben, isM] =>
    match parseNat sun, parseNat moon, parseNat ben, parseNat isM with
    | some sun, some moon, some ben, some isM =>
      toString (Strengths.pakshaBalaMilli sun moon (ben != 0) (isM != 0))
    | _, _, _, _ => "ERR bad_args"
  | ["SPHUTA_TRI", m, l, g] =>
    match parseNat m, parseNat l, parseNat g with
    | some m, some l, some g => toString (Sphuta.triSphuta m l g)
    | _, _, _ => "ERR bad_args"
  | ["CHARA_DUR", s, l] =>
    match parseNat s, parseNat l with
    | some s, some l => toString (RasiDashas.charaDurationYears s l)
    | _, _ => "ERR bad_args"
  | ["PAIR_LONG", a, b] =>
    match parseNat a, parseNat b with
    | some a, some b => toString (Longevity.pairLongevity a b)
    | _, _ => "ERR bad_args"
  | ["PURNIMANTA", a, t, adh] =>
    match parseNat a, parseNat t, parseNat adh with
    | some a, some t, some adh => toString (Panchanga.purnimantaMonthIdx a t (adh != 0))
    | _, _, _ => "ERR bad_args"
  | ["TITHI_NAME", t] =>
    match parseNat t with
    | some t => Panchanga.tithiName t
    | none => "ERR bad_args"
  | ["TARABALA", b, t] =>
    match parseNat b, parseNat t with
    | some b, some t => toString (Panchanga.tarabala b t)
    | _, _ => "ERR bad_args"
  | ["MUNTHA", l, y] =>
    match parseNat l, parseNat y with
    | some l, some y => toString (Tajaka.munthaSign l y)
    | _, _ => "ERR bad_args"
  | ["MAHAPURUSHA", p, ps, ls] =>
    match parseNat p, parseNat ps, parseNat ls with
    | some p, some ps, some ls =>
      if Yogas.hasMahapurusha p ps ls then "1" else "0"
    | _, _, _ => "ERR bad_args"
  | ["ARGALA", oS] =>
    match parseNat oS with
    | some o => if Chart.isPrimaryArgala o then "1" else "0"
    | none => "ERR bad_args"
  | ["EKADHIPATYA", a, b, o1, o2] =>
    match parseNat a, parseNat b, parseNat o1, parseNat o2 with
    | some a, some b, some o1, some o2 =>
      let (x, y) := Chart.ekadhipatyaPair a b (o1 != 0) (o2 != 0)
      s!"{x} {y}"
    | _, _, _, _ => "ERR bad_args"
  | ["NARAYANA", s, p, l] =>
    match parseNat s, parseNat p, parseNat l with
    | some s, some p, some l => toString (RasiDashas.narayanaDuration s p l)
    | _, _, _ => "ERR bad_args"
  | ["MANDOOKA", s, f, i] =>
    match parseNat s, parseNat f, parseNat i with
    | some s, some f, some i =>
      toString (RasiDashas.mandookaSignAt s i (f != 0))
    | _, _, _ => "ERR bad_args"
  | ["SAHAM_PUNYA", s, m, l, d] =>
    match parseNat s, parseNat m, parseNat l, parseNat d with
    | some s, some m, some l, some d =>
      toString (Tajaka.punyaSaham s m l (d != 0))
    | _, _, _, _ => "ERR bad_args"
  | ["SAHAM_VIDYA", s, m, l, d] =>
    match parseNat s, parseNat m, parseNat l, parseNat d with
    | some s, some m, some l, some d =>
      toString (Tajaka.vidyaSaham s m l (d != 0))
    | _, _, _, _ => "ERR bad_args"
  | ["GAJA", lg, m, j, sup, strong] =>
    match parseNat lg, parseNat m, parseNat j, parseNat sup, parseNat strong with
    | some lg, some m, some j, some sup, some strong =>
      if Yogas.hasGajaKesari lg m j (sup != 0) (strong != 0) then "1" else "0"
    | _, _, _, _, _ => "ERR bad_args"
  | ["CHOGHADIYA_DAY", v, seg] =>
    match parseNat v, parseNat seg with
    | some v, some seg => Panchanga.northChoghadiyaDayName v seg
    | _, _ => "ERR bad_args"
  | ["CHOGHADIYA_NIGHT", v, seg] =>
    match parseNat v, parseNat seg with
    | some v, some seg => Panchanga.northChoghadiyaNightName v seg
    | _, _ => "ERR bad_args"
  | ["LONG_TIE", a, b, c, m] =>
    match parseNat a, parseNat b, parseNat c, parseNat m with
    | some a, some b, some c, some m =>
      toString (Longevity.classifyLifeSpan a b c (m != 0))
    | _, _, _, _ => "ERR bad_args"
  | ["SHODASA_WEIGHT", i] =>
    match parseNat i with
    | some i => toString (Strengths.shodasavargaWeights2.getD (i % 16) 0)
    | none => "ERR bad_args"
  | ["MATCH_VEDHA", b, g] =>
    match parseNat b, parseNat g with
    | some b, some g => if Match.vedhaFlag b g then "1" else "0"
    | _, _ => "ERR bad_args"
  | ["NIGHT_RULER", v, part] =>
    match parseNat v, parseNat part with
    | some v, some part => toString (Sphuta.nightRulerAt v part)
    | _, _ => "ERR bad_args"
  | ["GULIKA_NIGHT", v] =>
    match parseNat v with
    | some v => toString (Sphuta.gulikaNightPart v)
    | none => "ERR bad_args"
  | [""] => ""
  | _ => "ERR unknown_cmd"

partial def mainLoop : IO Unit := do
  let stdin ← IO.getStdin
  let line ← stdin.getLine
  if line.isEmpty then
    return ()
  let out := handleLine line
  if !out.isEmpty then
    IO.println out
    (← IO.getStdout).flush
  mainLoop

end LeanSpecFull

def main : IO Unit := LeanSpecFull.mainLoop
