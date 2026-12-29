import Lake
open Lake DSL

package "jyotish-aeneas" where
  version := v!"0.1.0"

/-- Local Aeneas Lean backend checkout. Override with `AENEAS_BACKEND_DIR` in CI or
    other machines; defaults to the installed user-local path on this machine. -/
def aeneasBackendDir : String :=
  run_io do
    pure ((← IO.getEnv "AENEAS_BACKEND_DIR").getD "/home/delta/.local/aeneas/backends/lean")

require aeneas from aeneasBackendDir

@[default_target]
lean_lib JyotishAeneas where
  globs := #[.one `LeanSpec, .one `JyotishCore, .one `Refinement,
    .one `RefinementCore, .one `RefinementDasha, .one `RefinementVarga]
