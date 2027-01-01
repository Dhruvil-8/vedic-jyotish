import Lake
open Lake DSL

package "lean-spec" where
  version := v!"0.1.0"

@[default_target]
lean_lib LeanSpec where
  globs := #[.one `LeanSpec]

@[default_target]
lean_exe leanSpecCli where
  root := `LeanSpec

@[default_target]
lean_lib LeanSpecFull where
  globs := #[.andSubmodules `LeanSpecFull]

@[default_target]
lean_exe leanSpecFullCli where
  root := `LeanSpecFull
