# Used by Play.cmd: says so, and exits 1, when game sources are newer than the exported build.
$root = Split-Path $PSScriptRoot
$built = (Get-Item "$root\target\export\CitySim.pck", "$root\target\export\CitySim.exe" -ErrorAction SilentlyContinue |
  Sort-Object LastWriteTime | Select-Object -First 1).LastWriteTime
# Editor caches and development scenes do not change the game.
$sources = @(Get-ChildItem "$root\godot" -Exclude '.godot', 'dev') + @(Get-Item "$root\crates", "$root\bridge" -ErrorAction SilentlyContinue)
$newer = @($sources | Get-ChildItem -Recurse -File | Where-Object { $_.LastWriteTime -gt $built } | Sort-Object LastWriteTime -Descending)
if ($newer.Count -eq 0) { exit 0 }
Write-Host ""
Write-Host "This build is older than the source: built $($built.ToString('yyyy-MM-dd HH:mm')), $($newer.Count) files changed since" -ForegroundColor Yellow
Write-Host "(latest: $($newer[0].FullName.Substring($root.Length + 1)), $($newer[0].LastWriteTime.ToString('yyyy-MM-dd HH:mm')))." -ForegroundColor Yellow
Write-Host "Recent changes are missing from it. To rebuild: tools/dev.sh export"
exit 1
