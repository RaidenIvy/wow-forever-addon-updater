[CmdletBinding()]
param([Parameter(Mandatory)][string[]]$Path)
$ErrorActionPreference = 'Stop'
# Reject build-machine profile paths even if the build came from another machine.
$pattern = '(?i)[a-z]:[\\/]+(?:Users|Documents and Settings)[\\/]+|/(?:home|Users)/[^/\x00]+/'
foreach ($artifact in $Path) {
    $file = Get-Item -LiteralPath $artifact -ErrorAction Stop
    if ($file.PSIsContainer -or $file.Length -eq 0) { throw 'Expected a non-empty release file' }
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $texts = @(
        [Text.Encoding]::ASCII.GetString($bytes),
        [Text.Encoding]::UTF8.GetString($bytes),
        [Text.Encoding]::Unicode.GetString($bytes),
        [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)
    )
    $profiles = @($HOME, $env:USERPROFILE | Where-Object { $_ -and $_.Length -gt 3 } | Select-Object -Unique)
    foreach ($value in $texts) {
        foreach ($profile in $profiles) {
            if ($value.Replace([char]47, [char]92).IndexOf($profile.Replace([char]47, [char]92), [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "Build profile path found in release file: $($file.Name)"
            }
        }
        if ($value -match $pattern) {
            # Never print the matching text or the local destination.
            throw "Build profile path found in release file: $($file.Name)"
        }
    }
}
