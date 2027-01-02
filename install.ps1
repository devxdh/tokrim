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
    $InstalledBin = Join-Path $InstallDir $BinName
    $OldBin = "$InstalledBin.old"
    if (Test-Path $OldBin) {
        Remove-Item -Path $OldBin -Force -ErrorAction SilentlyContinue
    }
    $MovedOld = $false
    if (Test-Path $InstalledBin) {
        # Rename running binary aside before copying so `tkr update` succeeds on Windows.
        Move-Item -Path $InstalledBin -Destination $OldBin -Force
        $MovedOld = $true
    }
    try {
        Copy-Item -Path (Join-Path $TmpDir $BinName) -Destination $InstalledBin -Force
    } catch {
        if ($MovedOld -and (Test-Path $OldBin)) {
            Move-Item -Path $OldBin -Destination $InstalledBin -Force -ErrorAction SilentlyContinue
        }
        throw
    }
    if (Test-Path $OldBin) {
        Remove-Item -Path $OldBin -Force -ErrorAction SilentlyContinue
    }

    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $UserPath) { $UserPath = '' }
    $NormInstall = $InstallDir.TrimEnd('\')
    $PathEntries = $UserPath -split ';' | ForEach-Object { $_.TrimEnd('\') }
    if ($PathEntries -notcontains $NormInstall) {
        $TrimmedUserPath = $UserPath.TrimEnd(';')
        $NewPath = if ($TrimmedUserPath) { "$TrimmedUserPath;$InstallDir" } else { $InstallDir }
        $RegKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        if ($RegKey) {
            $RegKey.SetValue('Path', $NewPath, [Microsoft.Win32.RegistryValueKind]::ExpandString)
            $RegKey.Close()
        } else {
            [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
        }
        Write-Host "Added $InstallDir to your User PATH (restart your shell to pick it up)."
    }

    Write-Host "Installed $BinName to $InstalledBin"

    # Install user-level PowerShell Tab completions only (agent configs stay opt-in via `tkr init`).
    if ($env:TOKRIM_NO_COMPLETIONS -ne '1') {
        try {
            $PrevEap = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            $PrevProfile = $env:PROFILE
            $env:PROFILE = $PROFILE
            & $InstalledBin completions --install powershell 2>$null | Out-Null
            $env:PROFILE = $PrevProfile
        } catch {} finally {
            $ErrorActionPreference = $PrevEap
        }
    }

    if ($env:TOKRIM_INIT -eq '1') {
        & $InstalledBin init --yes
    } else {
        Write-Host "Next steps:"
        Write-Host "  tkr audit        # see how much output tkr cuts on your repo"
        Write-Host "  tkr init --hook  # connect tkr to your AI agents"
    }
}
finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
