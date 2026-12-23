<#
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/02 09:12:32.621895
+ Revised: 	2026/12/23 22:16:50.640569
#>

# The maintainer's half of a release, run after the release workflow (.github/workflows/release.yml)
# has built the DRAFT GitHub release for the tag. In order:
#   1 downloads the draft's files            2 checks each .b3 against its file
#   3 checks each exe's build attestation    4 signs the two exes with the release key
#   5 verifies the two signatures            6 uploads the two .minisig files to the draft
#   7 creates the GitLab release             8 publishes the GitHub draft
#   9 creates the Codeberg release, last because the app never asks Codeberg, whose quota can refuse
#     it. If Codeberg refuses a file for the account's quota, the script deletes this repository's
#     oldest release files, only as many as the rest needs, notes on each stripped release that
#     GitHub has every file, and goes on (scripts/codeberg-quota.ps1)
#   10 checks each forge lists every file at its size
# A file that fails a check is never signed. The signing key is GPG-encrypted in
# ~/.release-keys/reixa-release-signing.key.gpg; gpg decrypts it straight into reixa-sign
# through a pipe in Git Bash (PowerShell 5.1 would re-encode the bytes), so it is never written to a
# file or kept in a variable, and nothing is asked for.
#
#   .\scripts\release.ps1
#   .\scripts\release.ps1 -DryRun                the read-only steps run; the rest is printed
#   .\scripts\release.ps1 -FilesFrom <folder>    uses files already downloaded
#   .\scripts\release.ps1 -SigningKey <file>     another encrypted key file
#
# Needs: gpg holding the maintainer's key (the fingerprint on CONTRIBUTORS' GPG line), with no prompt;
# Git Bash; gh and glab, signed in; b3sum (cargo install b3sum --version 1.8.7 --locked); curl.exe;
# and, for Codeberg, the environment variable CODEBERG_TOKEN.

param(
    [string]$Version,
    [string]$SigningKey = (Join-Path $HOME '.release-keys\reixa-release-signing.key.gpg'),
    [string]$GitBash = 'C:\Program Files\Git\bin\bash.exe',
    [string]$FilesFrom,
    [switch]$DryRun
)

$GitHubRepo = 'Ran-n/reixa'
$GitLabRepo = 'Ran-n/reixa'
$CodebergRepo = 'ran-n/reixa'
$CodebergApi = "https://codeberg.org/api/v1/repos/$CodebergRepo"
$CodebergQuotaApi = 'https://codeberg.org/api/v1/user/quota'

. "$PSScriptRoot\release-common.ps1"
. "$PSScriptRoot\codeberg-quota.ps1"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step {
    param([string]$Title)
    Write-Host ''
    Write-Host "== $Title"
}

function Invoke-Change {
    # Runs an action that changes a forge or a signature. In -DryRun it prints what it would do.
    param([string]$Description, [scriptblock]$Action)
    if ($DryRun) {
        Write-Host "  dry run, not run: $Description"
        return
    }
    Write-Host "  $Description"
    & $Action
}

function Get-RemoteSize {
    # The Content-Length of a file's address after redirects. Only headers are asked for.
    param([string]$Url)
    $headers = & curl.exe -sSIL $Url
    if ($LASTEXITCODE -ne 0) { return $null }
    $size = $null
    foreach ($line in $headers) {
        if ($line -match '^content-length:\s*(\d+)') { $size = [long]$Matches[1] }
    }
    return $size
}

function Compare-Forge {
    # Returns the differences between what a forge lists and the files (name -> size); none when they match.
    param([hashtable]$Listed, [hashtable]$Expected)
    $problems = @()
    foreach ($name in $Expected.Keys) {
        if (-not $Listed.ContainsKey($name)) {
            $problems += "$name is missing"
        } elseif ($null -eq $Listed[$name]) {
            $problems += "$name has no size"
        } elseif ([long]$Listed[$name] -ne [long]$Expected[$name]) {
            $problems += "$name is $($Listed[$name]) bytes, expected $($Expected[$name])"
        }
    }
    foreach ($name in $Listed.Keys) {
        if (-not $Expected.ContainsKey($name)) { $problems += "$name is not one of the release's files" }
    }
    # callers wrap the call in @(), so an empty list gives zero items
    return $problems
}

function Invoke-Codeberg {
    # One Forgejo API call. The token goes in a header; the answer's body is returned, and a status
    # other than 2xx throws with that body.
    param([string]$Method, [string]$Url, [string]$JsonFile, [string]$Upload, [string]$ResponseFile)
    $curlArguments = @('-sS', '-X', $Method, '-H', "Authorization: token $env:CODEBERG_TOKEN", '-o', $ResponseFile, '-w', '%{http_code}')
    if ($JsonFile) { $curlArguments += @('-H', 'Content-Type: application/json', '--data-binary', "@$JsonFile") }
    if ($Upload) { $curlArguments += @('-F', "attachment=@$Upload") }
    $curlArguments += $Url
    $status = & curl.exe @curlArguments
    $body = Get-Content -LiteralPath $ResponseFile -Raw
    if ($LASTEXITCODE -ne 0 -or "$status" -notmatch '^2\d\d$') {
        throw "Codeberg answered '$status' to $Method $($Url -replace '\?.*$', ''): $body"
    }
    return $body
}

function Get-CodebergReleases {
    # Every release of the repository, page by page.
    param([string]$ResponseFile)
    $all = @()
    for ($page = 1; ; $page++) {
        $body = Invoke-Codeberg -Method GET -Url "$CodebergApi/releases?limit=50&page=$page" -ResponseFile $ResponseFile
        $found = @($body | ConvertFrom-Json | ForEach-Object { $_ })
        if ($found.Count -eq 0) { return , $all }
        $all += $found
    }
}

function Clear-CodebergRoom {
    # Makes room for $ToUpload bytes by the rule in codeberg-quota.ps1: deletes the files it chooses,
    # then adds the GitHub line to each stripped release's notes.
    param([long]$ToUpload, [string]$ResponseFile, [string]$PayloadFile)
    $quota = Invoke-Codeberg -Method GET -Url $CodebergQuotaApi -ResponseFile $ResponseFile | ConvertFrom-Json
    $needed = Get-CodebergShortfall -Quota $quota -ToUpload $ToUpload
    if ($needed -le 0) { throw "Codeberg refused a file for its quota, yet its quota has room for the $ToUpload bytes left; check it by hand" }
    $releases = Get-CodebergReleases -ResponseFile $ResponseFile
    $files = Select-CodebergFilesToFree -Releases $releases -KeepTag $tag -Needed $needed
    Write-Host "  Codeberg's quota is $needed bytes short: deleting $($files.Count) old release files of this repository"
    foreach ($file in $files) {
        Invoke-Codeberg -Method DELETE -Url "$CodebergApi/releases/$($file.ReleaseId)/assets/$($file.AssetId)" -ResponseFile $ResponseFile | Out-Null
        Write-Host "  deleted $($file.Tag) $($file.Name) ($($file.Size) bytes) from Codeberg"
    }
    foreach ($releaseId in @($files | ForEach-Object { $_.ReleaseId } | Select-Object -Unique)) {
        $release = $releases | Where-Object { $_.id -eq $releaseId } | Select-Object -First 1
        $notes = Get-NotesWithGitHubPointer -Body $release.body -Tag $release.tag_name -GitHubRepo $GitHubRepo
        $payload = [ordered]@{ body = $notes } | ConvertTo-Json
        [System.IO.File]::WriteAllText($PayloadFile, $payload, (New-Object System.Text.UTF8Encoding $false))
        Invoke-Codeberg -Method PATCH -Url "$CodebergApi/releases/$releaseId" -JsonFile $PayloadFile -ResponseFile $ResponseFile | Out-Null
        Write-Host "  noted on Codeberg's $($release.tag_name) that GitHub has every file"
    }
}

# --- checks before anything runs --------------------------------------------------------------

$manifestVersion = Get-AppVersion
if (-not $Version) { $Version = $manifestVersion }
if ($Version -ne $manifestVersion) {
    throw "-Version $Version isn't Cargo.toml's $manifestVersion; asset names come from Cargo.toml"
}
$tag = "v$Version"
$releaseTitle = "Reixa $Version"

$tagCommit = & git rev-parse --verify --quiet "$tag^{commit}" 2>$null
$headCommit = & git rev-parse HEAD 2>$null
if (-not $tagCommit -or $tagCommit -ne $headCommit) {
    $message = "$tag isn't the commit checked out (or this isn't a git checkout): sign from the tag's checkout (git checkout $tag)"
    if ($DryRun) { Write-Warning $message } else { throw $message }
}

function Assert-Tool {
    param([string]$Name, [string]$Hint)
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) { throw "$Name not found: $Hint" }
}
Assert-Tool -Name gh -Hint 'install the GitHub CLI (https://cli.github.com) and run gh auth login'
Assert-Tool -Name glab -Hint 'install the GitLab CLI (https://gitlab.com/gitlab-org/cli) and run glab auth login'
Assert-Tool -Name b3sum -Hint 'cargo install b3sum --version 1.8.7 --locked'
Assert-Tool -Name 'curl.exe' -Hint 'Windows 10 and later ship it'
$b3sumVersion = (& b3sum --version) -join ' '
if ($b3sumVersion -notmatch '1.8.7') { throw "b3sum is '$b3sumVersion'; this script needs 1.8.7: cargo install b3sum --version 1.8.7 --locked" }

Assert-Tool -Name gpg -Hint 'install GnuPG (Git for Windows and Gpg4win both bring one) holding the maintainer''s key'
if (-not (Test-Path -LiteralPath $GitBash -PathType Leaf)) { throw "Git Bash not found at $GitBash; pass -GitBash" }
# checked in a dry run too, so a missing key shows before anything else
if (-not (Test-Path -LiteralPath $SigningKey -PathType Leaf)) {
    throw "no signing key at ${SigningKey}: the GPG-encrypted release key (docs/development.md, Signing keys); pass -SigningKey"
}
if (-not $DryRun) {
    if (-not $env:CODEBERG_TOKEN) { throw 'CODEBERG_TOKEN is not set: a Codeberg token that can create releases' }
}

function ConvertTo-BashWord {
    # A Windows path as one single-quoted Git Bash word: forward slashes, any ' escaped
    param([string]$Path)
    return "'" + ($Path.Replace('\', '/').Replace("'", "'\''")) + "'"
}

# the six files: the two exes, their .b3 sums and their .minisig signatures; the names come from the helper
$portable = Get-AssetName -Form portable
$setup = Get-AssetName -Form setup
$exes = @($portable, $setup)
$b3Files = @($exes | ForEach-Object { "$_.b3" })
$sigFiles = @("$portable.minisig", "$setup.minisig")
$draftFiles = @($exes + $b3Files)
$allFiles = @($exes + $b3Files + $sigFiles)

$scratch = Join-Path $root "target\release-$Version"
Assert-InsideDirectory -Path $scratch -Directory (Join-Path $root 'target')
Write-Host "Releasing $releaseTitle ($tag)$(if ($DryRun) { ' as a dry run' })"

# --- 1 download ---------------------------------------------------------------------------------

Step '1. the draft release'
if ($FilesFrom) {
    $work = Resolve-FullPath -Root $root -Path $FilesFrom
    Write-Host "  using the files in $work; nothing is downloaded"
} else {
    $work = $scratch
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction Stop }
    New-Item -ItemType Directory -Path $work -ErrorAction Stop | Out-Null
    & gh release download $tag --repo $GitHubRepo --dir $work
    if ($LASTEXITCODE -ne 0) { throw "gh couldn't download ${tag}: is the draft there, and are you signed in to gh?" }
}

$present = @(Get-ChildItem -LiteralPath $work -File | ForEach-Object { $_.Name })
$missing = @($draftFiles | Where-Object { $present -notcontains $_ })
# the files this script wrote in an earlier run in the same folder are allowed too
$written = @('release-notes.md', 'codeberg-release.json', 'codeberg-response.json')
$unexpected = @($present | Where-Object { ($draftFiles + $sigFiles + $written) -notcontains $_ })
if ($missing.Count -gt 0 -or $unexpected.Count -gt 0) {
    throw "the files in $work are wrong; missing: [$($missing -join ', ')]; unexpected: [$($unexpected -join ', ')]"
}
Write-Host "  $($draftFiles.Count) files, as the workflow makes them, in $work"

# --- 2 BLAKE3 sums -------------------------------------------------------------------------------

Step '2. BLAKE3 sums'
Push-Location $work
try {
    foreach ($file in $b3Files) {
        & b3sum --check $file
        if ($LASTEXITCODE -ne 0) { throw "$file doesn't match its file; nothing is signed" }
    }
} finally {
    Pop-Location
}
Write-Host '  the sums match the files'

# --- 3 attestations ------------------------------------------------------------------------------

Step '3. build attestations'
foreach ($exe in $exes) {
    & gh attestation verify (Join-Path $work $exe) --repo $GitHubRepo
    if ($LASTEXITCODE -ne 0) { throw "no valid build attestation for $exe; nothing is signed" }
}

# --- 4 sign, 5 verify -----------------------------------------------------------------------------

$exePaths = @($exes | ForEach-Object { Join-Path $work $_ })
$sigPaths = @($sigFiles | ForEach-Object { Join-Path $work $_ })
$allPaths = @($allFiles | ForEach-Object { Join-Path $work $_ })

$signer = Join-Path $root 'target\release\reixa-sign.exe'
$exeWords = ($exePaths | ForEach-Object { ConvertTo-BashWord $_ }) -join ' '
$signCommand = "gpg --batch -q --pinentry-mode error -d $(ConvertTo-BashWord $SigningKey) | $(ConvertTo-BashWord $signer) sign - $exeWords"

Step '4. signing the two exes with the release key'
Invoke-Change -Description 'cargo build --release -p reixa-sign' -Action {
    & cargo build --release --locked --quiet -p reixa-sign
    if ($LASTEXITCODE -ne 0) { throw 'reixa-sign didn''t build' }
}
Invoke-Change -Description "bash -c `"$signCommand`"" -Action {
    # pipefail: a failed decrypt fails the step instead of signing with an empty key
    & $GitBash -c "set -o pipefail; $signCommand"
    if ($LASTEXITCODE -ne 0) {
        throw 'signing failed: gpg couldn''t decrypt the key (no GPG key, or it gained a passphrase), or a file isn''t this checkout''s version'
    }
}

Step '5. verifying the signatures'
Invoke-Change -Description 'reixa-sign verify <the two exes>' -Action {
    & $signer verify @exePaths
    if ($LASTEXITCODE -ne 0) { throw 'a signature doesn''t verify; nothing is uploaded' }
}

# --- 6 upload the signatures -------------------------------------------------------------------

Step '6. uploading the two signature files to the draft'
Invoke-Change -Description "gh release upload $tag <the two .minisig files>" -Action {
    & gh release upload $tag @sigPaths --repo $GitHubRepo --clobber
    if ($LASTEXITCODE -ne 0) { throw 'gh release upload failed' }
}

# --- 7 GitLab ----------------------------------------------------------------------

Step '7. the GitLab release'
# the notes are the GitHub draft's, which the workflow made from the CHANGELOG section
$notesFile = Join-Path $work 'release-notes.md'
$notes = (& gh release view $tag --repo $GitHubRepo --json body --jq .body) -join "`n"
if ($LASTEXITCODE -ne 0 -or -not $notes.Trim()) { throw "couldn't read the notes of the draft $tag" }
[System.IO.File]::WriteAllText($notesFile, $notes + "`n", (New-Object System.Text.UTF8Encoding $false))

Invoke-Change -Description "glab release create $tag --repo $GitLabRepo --name `"$releaseTitle`" --notes-file <notes> <the six files>" -Action {
    & glab release create $tag --repo $GitLabRepo --name $releaseTitle --notes-file $notesFile @allPaths
    if ($LASTEXITCODE -ne 0) { throw 'glab release create failed' }
}

# --- 8 publish the GitHub draft ------------------------------------------------------------------

Step '8. publishing the GitHub draft'
Invoke-Change -Description "gh release edit $tag --repo $GitHubRepo --draft=false" -Action {
    & gh release edit $tag --repo $GitHubRepo --draft=false
    if ($LASTEXITCODE -ne 0) { throw 'publishing the GitHub draft failed' }
}

# --- 9 Codeberg ---------------------------------------------------------------------------------

Step '9. the Codeberg release'
$codebergPayload = Join-Path $work 'codeberg-release.json'
$codebergResponse = Join-Path $work 'codeberg-response.json'
$payload = [ordered]@{
    tag_name = $tag
    name = $releaseTitle
    body = $notes
    draft = $false
    prerelease = $false
} | ConvertTo-Json
[System.IO.File]::WriteAllText($codebergPayload, $payload, (New-Object System.Text.UTF8Encoding $false))

Invoke-Change -Description "POST $CodebergApi/releases, then POST .../releases/<id>/assets for each of the six files" -Action {
    $created = Invoke-Codeberg -Method POST -Url "$CodebergApi/releases" -JsonFile $codebergPayload -ResponseFile $codebergResponse
    $releaseId = ($created | ConvertFrom-Json).id
    if (-not $releaseId) { throw 'Codeberg created the release but gave no id' }
    $madeRoom = $false
    for ($index = 0; $index -lt $allPaths.Count; $index++) {
        $path = $allPaths[$index]
        $leaf = Split-Path -Leaf $path
        $url = "$CodebergApi/releases/$releaseId/assets?name=$([System.Uri]::EscapeDataString($leaf))"
        try {
            Invoke-Codeberg -Method POST -Url $url -Upload $path -ResponseFile $codebergResponse | Out-Null
        } catch {
            # room is made once, for this file and every one after it; a second refusal stops here
            if ($madeRoom -or "$_" -notmatch "'413'.*quota exceeded") { throw }
            $left = ($allPaths[$index..($allPaths.Count - 1)] | ForEach-Object { (Get-Item -LiteralPath $_).Length } | Measure-Object -Sum).Sum
            Clear-CodebergRoom -ToUpload $left -ResponseFile $codebergResponse -PayloadFile $codebergPayload
            $madeRoom = $true
            Invoke-Codeberg -Method POST -Url $url -Upload $path -ResponseFile $codebergResponse | Out-Null
        }
        Write-Host "  uploaded $leaf to Codeberg"
    }
}

# --- 10 each forge lists every file at its size ----------------------------------------------------

Step '10. what each forge lists'
if ($DryRun) {
    Write-Host '  dry run, not checked: the forges have nothing to list yet'
} else {
    $expected = @{}
    foreach ($leaf in $allFiles) { $expected[$leaf] = (Get-Item -LiteralPath (Join-Path $work $leaf)).Length }
    $problems = @()

    $githubJson = (& gh release view $tag --repo $GitHubRepo --json assets,isDraft) | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'gh release view failed' }
    if ($githubJson.isDraft) { $problems += 'GitHub: the release is still a draft' }
    $listed = @{}
    foreach ($asset in $githubJson.assets) { $listed[$asset.name] = [long]$asset.size }
    $problems += @(Compare-Forge -Listed $listed -Expected $expected | ForEach-Object { "GitHub: $_" })

    $gitlabJson = (& glab api "projects/$([System.Uri]::EscapeDataString($GitLabRepo))/releases/$tag") | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'glab api failed for the GitLab release' }
    $listed = @{}
    foreach ($link in $gitlabJson.assets.links) {
        $address = $link.direct_asset_url
        if (-not $address) { $address = $link.url }
        $listed[$link.name] = Get-RemoteSize -Url $address
    }
    $problems += @(Compare-Forge -Listed $listed -Expected $expected | ForEach-Object { "GitLab: $_" })

    $codebergBody = Invoke-Codeberg -Method GET -Url "$CodebergApi/releases/tags/$tag" -ResponseFile $codebergResponse
    $codebergJson = $codebergBody | ConvertFrom-Json
    $listed = @{}
    foreach ($asset in $codebergJson.assets) { $listed[$asset.name] = [long]$asset.size }
    $problems += @(Compare-Forge -Listed $listed -Expected $expected | ForEach-Object { "Codeberg: $_" })

    if ($problems.Count -gt 0) {
        $problems | ForEach-Object { Write-Host "  PROBLEM $_" }
        throw 'a forge doesn''t list the release as it should; check it by hand'
    }
    Write-Host "  GitHub, GitLab and Codeberg each list all $($expected.Count) files at the right sizes"
}

Write-Host ''
if ($DryRun) {
    Write-Host "Dry run finished. Nothing was signed, uploaded, created or published. Files checked: $work"
} else {
    Write-Host "Released $releaseTitle on GitHub, GitLab and Codeberg. Files: $work"
}
