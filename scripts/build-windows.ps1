$ErrorActionPreference = "Stop"
Push-Location (Join-Path $PSScriptRoot "..")
try {
    cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- check-sdk windows
    if ($LASTEXITCODE -ne 0) { throw "Expected the Windows x64 Jackdaw SDK" }
    jd build
    if ($LASTEXITCODE -ne 0) { throw "Jackdaw build failed" }
} finally {
    Pop-Location
}
