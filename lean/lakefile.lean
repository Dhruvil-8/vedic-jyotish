import Lake
open Lake DSL

package "lean-spec" where
  version := v!"0.1.0"

@[default_target]
lean_lib LeanSpec where
  globs := #[.one `LeanSpec]
