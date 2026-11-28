# solisa-probe.exe の起動確認。ci.yml と release.yml の両方から呼ぶ（同じ確認を2か所に書かないため）。
# 失敗したら例外を投げて、その手順を失敗にする。確認を弱めて通すことはしない。
param(
    [Parameter(Mandatory = $true)][string]$Exe
)
$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Exe)) { throw "実行ファイルがありません: $Exe" }

# 起動確認その1：バージョンの表示
$version = & $Exe --version
if ($LASTEXITCODE -ne 0) { throw "--version の終了コードが 0 ではありません: $LASTEXITCODE" }
$first = @($version)[0]
if (-not $first.StartsWith('solisa-probe ')) { throw "--version の出力が想定と違います: $first" }
Write-Output "== --version: $first"

# 起動確認その2・その3：排他を調べない／調べる
foreach ($case in @(
        @{ Flag = '--exclusive=no';  Out = 'probe-ci.txt' },
        @{ Flag = '--exclusive=yes'; Out = 'probe-ci-exclusive.txt' }
    )) {
    if (Test-Path $case.Out) { Remove-Item $case.Out }
    & $Exe --no-pause $case.Flag --out $case.Out
    if ($LASTEXITCODE -ne 0) { throw "$($case.Flag) の終了コードが 0 ではありません: $LASTEXITCODE" }
    if (-not (Test-Path $case.Out)) { throw "$($case.Out) が作られていません" }
    $text = Get-Content -Raw -Encoding utf8 $case.Out
    if (-not $text.Contains('SOLISA 下調べの結果')) { throw "$($case.Out) に報告書の見出しがありません" }
    Write-Output "== $($case.Out) の中身（$($case.Flag)）"
    Write-Output $text
}
