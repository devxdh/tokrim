$ErrorActionPreference = 'Stop'

$Repo = 'devxdh/tokrim'
$BinName = 'tkr.exe'
$Target = 'x86_64-pc-windows-msvc'
$Archive = "tkr-$Target.zip"
$Version = if ($env:TOKRIM_VERSION) { $env:TOKRIM_VERSION } else { 'latest' }
$InstallDir = if ($env:TOKRIM_INSTALL_DIR) { $env:TOKRIM_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'tokrim\bin' }

if ($Version -eq 'latest') {
    $BaseUrl = "https://github.com/$Repo/releases/latest/download"
} else {
    $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("tokrim-install-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ArchivePath = Join-Path $TmpDir $Archive
    $SumsPath = Join-Path $TmpDir 'SHA256SUMS.txt'

    Write-Host "Downloading $Archive..."
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath
    Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath

    Write-Host 'Verifying SHA-256 checksum...'
    $Expected = $null
    foreach ($Line in Get-Content $SumsPath) {
        if ($Line -match '^([0-9a-fA-F]{64})\s+(.+)$') {
            if ($Matches[2].Trim() -eq $Archive) {
                $Expected = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $Expected) {
        throw "Checksum entry for $Archive not found in SHA256SUMS.txt"
    }

    $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($Actual -ne $Expected) {
        throw "SHA-256 mismatch! expected=$Expected actual=$Actual"
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Expand-Archive -Path $ArchivePath -DestinationPath $TmpDir -Force
    Copy-Item -Path (Join-Path $TmpDir $BinName) -Destination (Join-Path $InstallDir $BinName) -Force

    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $UserPath) { $UserPath = '' }
    if ($UserPath -split ';' -notcontains $InstallDir) {
        $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
        [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
        Write-Host "Added $InstallDir to your User PATH (restart your shell to pick it up)."
    }

    Write-Host "Installed $BinName to $(Join-Path $InstallDir $BinName)"

    if ($env:TOKRIM_INIT_GEMINI -eq '1') {
        $GeminiDir = Join-Path $HOME '.gemini'
        $GeminiFile = Join-Path $GeminiDir 'GEMINI.md'
        $RuleBlock = @(
            '- **TKR for GitHub & HTTP:** Prefix `gh` (`pr view`, `issue view`, `run view --log*`, `api`) and `curl` commands with `tkr` (`tkr gh ...`, `tkr curl ...`). Never chain `rtk` and `tkr` together.'
            '- **TKR Raw Recovery:** When `tkr` prints `[tkr: compacted ... | raw: /path/to/file.raw]`, inspect that `.raw` file locally with `grep` or `head` instead of re-running the command.'
        )
        New-Item -ItemType Directory -Force -Path $GeminiDir | Out-Null
        if (-not (Test-Path $GeminiFile)) {
            @('## Token-Saving CLI & Web Rules') + $RuleBlock | Set-Content -Path $GeminiFile -Encoding UTF8
            Write-Host "Created $GeminiFile with tkr rules"
        } elseif (-not (Select-String -Path $GeminiFile -Pattern 'tkr gh' -SimpleMatch -Quiet)) {
            $RuleBlock | Add-Content -Path $GeminiFile -Encoding UTF8
            Write-Host "Appended tkr rules to $GeminiFile"
        }
    } else {
        Write-Host 'Tip: set $env:TOKRIM_INIT_GEMINI = "1" before running to add tkr rules to ~/.gemini/GEMINI.md'
    }
}
finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
