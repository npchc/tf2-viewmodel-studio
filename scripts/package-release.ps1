param(
  [string]$Version = '0.1.0'
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path $PSScriptRoot -Parent
$releaseDir = Join-Path $repoRoot 'src-tauri\target\release'
$bundleNsis = Join-Path $releaseDir "bundle\nsis\TF2 Viewmodel Studio_${Version}_x64-setup.exe"
$exePath = Join-Path $releaseDir 'tf2-viewmodel-studio.exe'
$preloadDir = Join-Path $releaseDir 'preload_files'
$outDir = Join-Path $repoRoot 'release'
$stageDir = Join-Path $outDir "TF2-Viewmodel-Studio-${Version}-win64-portable"
$zipPath = Join-Path $outDir "TF2-Viewmodel-Studio-${Version}-win64-portable.zip"
$setupOut = Join-Path $outDir "TF2 Viewmodel Studio_${Version}_x64-setup.exe"

foreach ($required in @($exePath, $bundleNsis, $preloadDir)) {
  if (-not (Test-Path -LiteralPath $required)) {
    throw "Missing build output: $required. Run 'npm run tauri:build' first."
  }
}

if (Test-Path -LiteralPath $stageDir) { Remove-Item -LiteralPath $stageDir -Recurse -Force }
if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

# Copy explicit safe allowlist only (never bundle dev launcher, Crowbar, or Valve SMDs).
Copy-Item -LiteralPath $exePath -Destination (Join-Path $stageDir 'tf2-viewmodel-studio.exe')
Copy-Item -LiteralPath $preloadDir -Destination (Join-Path $stageDir 'preload_files') -Recurse
foreach ($doc in @('LICENSE', 'THIRD_PARTY_NOTICES.md', 'README.md')) {
  Copy-Item -LiteralPath (Join-Path $repoRoot $doc) -Destination (Join-Path $stageDir $doc)
}

Compress-Archive -Path (Join-Path $stageDir '*') -DestinationPath $zipPath -CompressionLevel Optimal
Copy-Item -LiteralPath $bundleNsis -Destination $setupOut -Force
Remove-Item -LiteralPath $stageDir -Recurse -Force

$checksums = @()
foreach ($artifact in @($setupOut, $zipPath)) {
  $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
  $name = Split-Path $artifact -Leaf
  $checksums += "$hash  $name"
}
$checksumPath = Join-Path $outDir 'SHA256SUMS.txt'
[System.IO.File]::WriteAllText($checksumPath, ($checksums -join "`n") + "`n", (New-Object System.Text.UTF8Encoding($false)))

Write-Host "Staged release artifacts in: $outDir"
Get-Content -LiteralPath $checksumPath
