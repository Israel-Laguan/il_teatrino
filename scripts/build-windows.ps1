$ErrorActionPreference = "Stop"
Push-Location (Join-Path $PSScriptRoot "..")
try {
    python scripts/release.py check-sdk windows
    if ($LASTEXITCODE -ne 0) { throw "Expected the Windows x64 Jackdaw SDK" }
    jd build
    if ($LASTEXITCODE -ne 0) { throw "Jackdaw build failed" }
} finally {
    Pop-Location
}
