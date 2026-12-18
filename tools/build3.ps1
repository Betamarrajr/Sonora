# Build di Sonora con il setup portable: una sola barra di avanzamento, niente warning a schermo.
$ErrorActionPreference = "Stop"
$base = $PSScriptRoot
$tp = Join-Path $base "tool portable"
$env:RUSTUP_HOME = Join-Path $tp "rustup"
$env:CARGO_HOME = Join-Path $tp "cargo"
$env:PATH = (Join-Path $base "tools\mingw64\bin") + ";" + (Join-Path $env:CARGO_HOME "bin") + ";" + $env:PATH
$env:CARGO_INCREMENTAL = "0"
# Stack piu' grande per rustc: su Windows i file molto grandi (app.rs) possono mandarlo in crash
# con STATUS_ACCESS_VIOLATION (stack overflow del compilatore).
$env:RUST_MIN_STACK = "268435456"
$log = Join-Path $tp "build-release.log"
$totFile = Join-Path $tp "build-totale.txt"
# Numero di componenti dell'ultima build (per la percentuale); la prima volta una stima.
$total = 337
if (Test-Path $totFile) { $total = [int](Get-Content $totFile) }
Set-Location (Join-Path $base "sonora")
$start = Get-Date
Write-Host "Compilazione di Sonora (release) iniziata alle $($start.ToString('HH:mm:ss'))"
"" | Set-Content $log
$done = 0; $errors = @()
# Lo stderr di cargo va nel log: con "Stop" PowerShell 5 lo tratterebbe come errore.
$ErrorActionPreference = "Continue"
cargo build --release -p sonora --message-format=json 2>>$log | ForEach-Object {
    try { $m = $_ | ConvertFrom-Json } catch { return }
    if ($m.reason -eq "compiler-artifact") {
        $done++
        $name = $m.target.name
        $pct = [math]::Min(99, [int](100 * $done / [math]::Max($total, $done + 1)))
        $stato = if ($done + 1 -ge $total) { "Collegamento e ottimizzazione finale di Sonora (puo' richiedere alcuni minuti)..." } else { "$done/$total  $name" }
        Write-Progress -Activity "Build di Sonora" -Status $stato -PercentComplete $pct
    } elseif ($m.reason -eq "compiler-message" -and $m.message.level -eq "error") {
        $errors += $m.message.rendered
        Add-Content $log $m.message.rendered
    }
}
$ok = ($LASTEXITCODE -eq 0)
Write-Progress -Activity "Build di Sonora" -Completed
if (-not $ok) {
    Write-Host "`nERRORE: la build non e' riuscita." -ForegroundColor Red
    $errors | ForEach-Object { Write-Host $_ }
    Write-Host "Dettagli in: $log"
    exit 1
}
$done | Set-Content $totFile
Write-Host "Preparazione dell'eseguibile e dello zip..."
Copy-Item "target\release\sonora.exe" (Join-Path $base "Sonora.exe") -Force
try { & strip (Join-Path $base "Sonora.exe") 2>$null } catch {}
$zip = Join-Path $base "Sonora-build.zip"
$files = @((Join-Path $base "Sonora.exe"))
foreach ($f in @("..\Demo.sonora", "..\Demo.wav")) { $p = Join-Path $base $f; if (Test-Path $p) { $files += $p } }
Compress-Archive -Path $files -DestinationPath $zip -Force
# Zip del sorgente (senza target e file di prova), con la versione nel nome.
$ver = (Select-String -Path "app\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$src = Join-Path $base "Sonora-src-$ver.zip"
if (Test-Path $src) { Remove-Item $src -Force }
& tar.exe -a -c -f $src --exclude=target --exclude="*Project Data*" --exclude="*.sonora~" -C (Join-Path $base "sonora") .
if ($LASTEXITCODE -ne 0) { Write-Host "Attenzione: zip del sorgente non riuscito." -ForegroundColor Yellow }
$min = [math]::Round(((Get-Date) - $start).TotalMinutes, 1)
Write-Host "`nFatto in $min minuti: $(Join-Path $base 'Sonora.exe'), $zip e $src" -ForegroundColor Green
