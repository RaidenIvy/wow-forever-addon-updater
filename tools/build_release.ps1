param([string]$OutDir, [switch]$Offline)
$ErrorActionPreference = 'Stop'
$root = (Get-Item -LiteralPath $PSScriptRoot).Parent.FullName
if (-not $OutDir) { $OutDir = Join-Path $root 'dist' }
$null = New-Item -ItemType Directory -Force $OutDir
$dest = (Resolve-Path -LiteralPath $OutDir).Path
if (Get-ChildItem -LiteralPath $dest -Force | Select-Object -First 1) {
    throw 'The release output directory must be empty'
}
$platform = ((rustc -vV | Select-String '^host: ').Line -replace '^host: ', '').Trim()
if ($platform -notlike 'x86_64-pc-windows-*') { throw 'Windows x64 host required' }
$oldEncodedFlags = $env:CARGO_ENCODED_RUSTFLAGS
# Cargo recognises encoded flags on all target crates, including dependencies.
if (-not $oldEncodedFlags -and $env:RUSTFLAGS) {
    throw 'Set compiler flags in CARGO_ENCODED_RUSTFLAGS before preparing a release'
}
$flags = @()
if ($oldEncodedFlags) { $flags += $oldEncodedFlags.Split([char]31) }
$remaps = @(
    @{ Path = $HOME; Virtual = '/build/profile' },
    @{ Path = $env:USERPROFILE; Virtual = '/build/profile' },
    @{ Path = $env:CARGO_HOME; Virtual = '/build/cargo' },
    @{ Path = $env:RUSTUP_HOME; Virtual = '/build/rustup' },
    @{ Path = $env:CARGO_TARGET_DIR; Virtual = '/build/target' },
    @{ Path = $root; Virtual = '/build/source' }
)
foreach ($entry in $remaps) {
    if ($entry.Path) {
        $local = [IO.Path]::GetFullPath($entry.Path)
        foreach ($form in @($local, $local.Replace([char]92, [char]47)) | Select-Object -Unique) {
            $flags += @('--remap-path-prefix', ($form + '=' + $entry.Virtual))
        }
    }
}
$mode = @()
if ($Offline) { $mode += '--offline' }
$stage = Join-Path ([IO.Path]::GetTempPath()) ('wow-release-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
Push-Location $root
try {
    cargo test --release --locked @mode
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --release --locked @mode
    if ($LASTEXITCODE) { throw 'Build failed' }
    $metadata = cargo metadata --format-version 1 --locked --filter-platform $platform @mode | Out-String | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $name = 'WoW-Forever-Addon-Updater.exe'
    $source = Join-Path $metadata.target_directory "release\$name"
    $exe = Join-Path $stage $name
    Copy-Item -LiteralPath $source -Destination $exe -Force
    $sum = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $stage 'SHA256SUMS.txt'), "$sum  $name`n", [Text.Encoding]::ASCII)
    $text = [Text.StringBuilder]::new()
    [void]$text.AppendLine('Third-party components used by the Rust build (including build tools).')
    foreach ($pkg in ($metadata.packages | Where-Object source | Sort-Object name, version)) {
        [void]$text.AppendLine("`n--- $($pkg.name) $($pkg.version) | $($pkg.license) ---")
        [void]$text.AppendLine("https://crates.io/crates/$($pkg.name)/$($pkg.version)")
        $folder = (Get-Item -LiteralPath $pkg.manifest_path).Directory.FullName
        $files = @(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(license|licence|copying|notice|copyright)($|[.-])')
        if ($pkg.license_file) { $files += Get-Item -LiteralPath (Join-Path $folder $pkg.license_file) }
        foreach ($f in ($files | Sort-Object FullName -Unique)) {
            [void]$text.AppendLine([IO.File]::ReadAllText($f.FullName))
        }
    }
    [void]$text.AppendLine('Rust standard library and toolchain notices: https://www.rust-lang.org/policies/licenses')
    [IO.File]::WriteAllText((Join-Path $stage 'THIRD-PARTY-NOTICES.txt'), $text.ToString(), [Text.UTF8Encoding]::new($false))
    $members = @($name, 'SHA256SUMS.txt', 'THIRD-PARTY-NOTICES.txt')
    $files = @($members | ForEach-Object { Join-Path $stage $_ })
    & (Join-Path $PSScriptRoot 'check_release_privacy.ps1') -Path $files
    foreach ($file in $files) { Copy-Item -LiteralPath $file -Destination $dest -Force }
    Write-Output "Built $name ($sum); privacy gate passed."
} finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $oldEncodedFlags
    foreach ($member in @('WoW-Forever-Addon-Updater.exe', 'SHA256SUMS.txt', 'THIRD-PARTY-NOTICES.txt')) {
        $stagedFile = Join-Path $stage $member
        if (Test-Path -LiteralPath $stagedFile) { Remove-Item -LiteralPath $stagedFile -Force }
    }
    Remove-Item -LiteralPath $stage
}
