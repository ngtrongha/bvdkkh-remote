param(
    [string]$TagName = "v1.5.20",
    [switch]$Force
)

$rootDir = $PSScriptRoot
$cargoTomlPath = Join-Path $rootDir 'Cargo.toml'
$cargoContent = Get-Content -Path $cargoTomlPath -Raw -Encoding UTF8
$verMatch = [regex]::Match($cargoContent, '(?m)^version\s*=\s*"([^"]+)"')
if (-not $verMatch.Success) {
    Write-Error "Cannot read package version from Cargo.toml."
    exit 1
}
$cargoVersion = $verMatch.Groups[1].Value.Trim()
$expectedTag = "v$cargoVersion"
if (-not $Force -and $TagName -ne $expectedTag) {
    Write-Error "TagName '$TagName' does not match Cargo.toml version '$expectedTag'. Bump Cargo.toml first or pass -Force."
    exit 1
}

$cred = cmd.exe /c "echo url=https://github.com/ngtrongha/bvdkkh-remote.git | git -C `"$rootDir`" credential fill" 2>$null | Out-String
$match = [regex]::Match($cred, 'password=(.+)')
if (-not $match.Success) {
    Write-Error "Khong the lay GitHub token tu git credential helper."
    exit 1
}
$token = $match.Groups[1].Value.Trim()
$headers = @{
    'Authorization' = "Bearer $token"
    'Accept' = 'application/vnd.github.v3+json'
    'User-Agent' = 'Antigravity'
}

if (-not $Force) {
    $releaseUri = "https://api.github.com/repos/ngtrongha/bvdkkh-remote-release/releases/tags/$TagName"
    try {
        $existingRelease = Invoke-RestMethod -Uri $releaseUri -Headers $headers -Method Get
        if ($existingRelease -and $existingRelease.assets) {
            $assetNames = @($existingRelease.assets | ForEach-Object { $_.name })
            $win10Exe = "rustdesk-$cargoVersion-x86_64.exe"
            $win7Exe = "rustdesk-$cargoVersion-x86-sciter.exe"
            if (($assetNames -contains $win10Exe) -and ($assetNames -contains $win7Exe)) {
                Write-Error "Release '$TagName' already has '$win10Exe' and '$win7Exe'. Bump version before building so auto-update triggers, or pass -Force to overwrite."
                exit 1
            }
        }
    } catch {
        $statusCode = $null
        if ($_.Exception.Response) {
            $statusCode = [int]$_.Exception.Response.StatusCode
        }
        if ($statusCode -ne 404) {
            Write-Warning "Could not check existing release '$TagName': $($_.Exception.Message)"
        }
    }
}

$branches = @('feat/upgrade-flutter-win10', 'win7-lts')
foreach ($branch in $branches) {
    $body = @{
        'ref' = $branch
        'inputs' = @{ 'tag_name' = $TagName }
    } | ConvertTo-Json
    try {
        Invoke-RestMethod -Uri 'https://api.github.com/repos/ngtrongha/bvdkkh-remote/actions/workflows/flutter-tag.yml/dispatches' -Method Post -Headers $headers -Body $body
        Write-Host "[SUCCESS] Da kich hoat build GitHub Actions cho nhanh: $branch" -ForegroundColor Green
    } catch {
        Write-Error "[ERROR] Loi khi goi build cho $branch : $_"
    }
    Start-Sleep -Seconds 1
}
