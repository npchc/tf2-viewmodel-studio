param(
  [Parameter(Mandatory = $true)]
  [string]$Version,
  [switch]$BumpOnly,
  [switch]$SkipTests,
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'

if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
  throw "Invalid version '$Version'. Expected semver like 0.1.1 or 0.2.0-beta.1"
}

$repoRoot = Split-Path $PSScriptRoot -Parent
Set-Location $repoRoot

function Write-Utf8NoBom {
  param([string]$Path, [string]$Content)
  [System.IO.File]::WriteAllText($Path, $Content, (New-Object System.Text.UTF8Encoding($false)))
}

# Safety check: warn if local git uses non-sha1 object format
if (Test-Path (Join-Path $repoRoot '.git')) {
  $fmt = (git rev-parse --show-object-format 2>$null).Trim()
  if ($fmt -and $fmt -ne 'sha1') {
    Write-Warning "Local git object format is '$fmt' (GitHub standard is 'sha1')."
  }
}

# Update manifest versions while keeping original JSON/TOML formatting intact
$pkgPath = Join-Path $repoRoot 'package.json'
$pkgRaw = Get-Content -LiteralPath $pkgPath -Raw
$pkgNext = [regex]::Replace($pkgRaw, '("name"\s*:\s*"tf2-viewmodel-studio",\s*(?:"private"\s*:\s*true,\s*)?"version"\s*:\s*")[^"]+(")', "`${1}$Version`${2}", 1)
if ($pkgNext -eq $pkgRaw -and $pkgRaw -notmatch "`"version`"\s*:\s*`"$([regex]::Escape($Version))`"") {
  throw "Failed updating version in package.json"
}
Write-Utf8NoBom -Path $pkgPath -Content $pkgNext

$lockPath = Join-Path $repoRoot 'package-lock.json'
if (Test-Path -LiteralPath $lockPath) {
  $lockRaw = Get-Content -LiteralPath $lockPath -Raw
  $lockRegex = [regex]('("name"\s*:\s*"tf2-viewmodel-studio",\s*"version"\s*:\s*")[^"]+(")')
  $lockNext = $lockRegex.Replace($lockRaw, "`${1}$Version`${2}", 2)
  Write-Utf8NoBom -Path $lockPath -Content $lockNext
}

$tauriPath = Join-Path $repoRoot 'src-tauri\tauri.conf.json'
$tauriRaw = Get-Content -LiteralPath $tauriPath -Raw
$tauriNext = [regex]::Replace($tauriRaw, '("productName"\s*:\s*"TF2 Viewmodel Studio",\s*"version"\s*:\s*")[^"]+(")', "`${1}$Version`${2}", 1)
if ($tauriNext -eq $tauriRaw -and $tauriRaw -notmatch "`"version`"\s*:\s*`"$([regex]::Escape($Version))`"") {
  throw "Failed updating version in src-tauri/tauri.conf.json"
}
Write-Utf8NoBom -Path $tauriPath -Content $tauriNext

$cargoPath = Join-Path $repoRoot 'src-tauri\Cargo.toml'
$cargoRaw = Get-Content -LiteralPath $cargoPath -Raw
$cargoNext = [regex]::Replace($cargoRaw, '(?m)^(version\s*=\s*")[^"]+(")', "`${1}$Version`${2}", 1)
if ($cargoNext -eq $cargoRaw -and $cargoRaw -notmatch "(?m)^version\s*=\s*`"$([regex]::Escape($Version))`"") {
  throw "Failed updating version in src-tauri/Cargo.toml"
}
Write-Utf8NoBom -Path $cargoPath -Content $cargoNext

Write-Host "Synced version to $Version in package.json, package-lock.json, tauri.conf.json, Cargo.toml." -ForegroundColor Green

# Check CHANGELOG.md entry
$changelogPath = Join-Path $repoRoot 'CHANGELOG.md'
if (Test-Path -LiteralPath $changelogPath) {
  $cl = Get-Content -LiteralPath $changelogPath -Raw
  if ($cl -notmatch "(?m)^## \[$([regex]::Escape($Version))\]") {
    Write-Warning "CHANGELOG.md has no '## [$Version]' section yet. Add it before pushing the tag!"
  }
}

if (-not $BumpOnly -and -not $SkipTests) {
  Write-Host "`nRunning verification suite..." -ForegroundColor Cyan
  npm run typecheck;  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm run check:docs; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm test;           if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm run build;      if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  npm run test:rust;  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

if (-not $BumpOnly -and -not $SkipBuild) {
  $running = Get-Process -Name 'tf2-viewmodel-studio' -ErrorAction SilentlyContinue
  if ($running) {
    throw "Close running tf2-viewmodel-studio.exe before building (prevents Windows os error 5)."
  }
  Write-Host "`nBuilding Tauri release and staging portable zip..." -ForegroundColor Cyan
  npm run tauri:build; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  & (Join-Path $PSScriptRoot 'package-release.ps1') -Version $Version
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

Write-Host "`nNext steps (manual review — nothing was pushed automatically):" -ForegroundColor Cyan
Write-Host "  git status"
Write-Host "  git add -A"
Write-Host "  git commit -m `"Release v$Version`""
Write-Host "  git tag v$Version"
Write-Host "  git push origin main"
Write-Host "  git push origin v$Version   # triggers .github/workflows/release.yml (draft release)"
