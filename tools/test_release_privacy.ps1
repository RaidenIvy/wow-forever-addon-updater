$ErrorActionPreference = 'Stop'
$check = Join-Path $PSScriptRoot 'check_release_privacy.ps1'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('wow-privacy-test-' + [guid]::NewGuid().ToString('N') + '.bin')
function Assert-Gate([byte[]]$Bytes, [bool]$ShouldPass) {
    [IO.File]::WriteAllBytes($tmp, $Bytes)
    $accepted = $true
    try { & $check -Path $tmp }
    catch {
        if ($_.Exception.Message -notmatch 'Build profile path found|non-empty release file') { throw }
        $accepted = $false
    }
    if ($accepted -ne $ShouldPass) { throw 'Unexpected release privacy gate result' }
}
try {
    Assert-Gate ([Text.Encoding]::ASCII.GetBytes('/build/source/crate.rs')) $true
    Assert-Gate ([Text.Encoding]::ASCII.GetBytes('C:\uSeRs/TestBuilder\.cargo\lib.rs')) $false
    Assert-Gate ([Text.Encoding]::UTF8.GetBytes('/home/TestBuilder/.cargo/lib.rs')) $false
    Assert-Gate ([Text.Encoding]::Unicode.GetBytes('D:\Users\TestBuilder\code.rs')) $false
    Assert-Gate (([byte[]]@(1)) + [Text.Encoding]::Unicode.GetBytes('D:/Users/TestBuilder/code.rs')) $false
    Assert-Gate ([byte[]]@()) $false
    $oldProfile = $env:USERPROFILE
    try {
        $env:USERPROFILE = 'X:' + [char]92 + 'SyntheticProfiles' + [char]92 + 'SyntheticName'
        Assert-Gate ([Text.Encoding]::ASCII.GetBytes('X:/SyntheticProfiles/SyntheticName/project')) $false
    } finally { $env:USERPROFILE = $oldProfile }
    Write-Output 'Release privacy fixtures passed.'
} finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force }
}
