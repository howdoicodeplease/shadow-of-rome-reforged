# Rewrites the author and committer of EVERY commit to one name and email,
# so the public history shows you (not "sorpkg@shadow-of-rome.local" or a
# private address). Run it ONCE, right before the first push to GitHub:
# it changes every commit id, so never run it after the history is public.
#
#   powershell -ExecutionPolicy Bypass -File tools\release\set-authors.ps1 -Name "your name" -Email "12345+you@users.noreply.github.com"
#
# Your no-reply address is on github.com > Settings > Emails ("Keep my email
# addresses private"). The old history stays in the tag backup/before-authors
# until you delete it. Also sets this repository's user.name/user.email so
# later commits (including sorpkg installs) use the same identity.
param([Parameter(Mandatory = $true)][string]$Name, [Parameter(Mandatory = $true)][string]$Email)
$ErrorActionPreference = 'Stop'
Set-Location (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if ($Name -match "['`"]" -or $Email -match "['`"\s]") { throw 'name/email must not contain quotes' }
if (git remote) {
    $pushed = git branch -r --contains HEAD 2>$null
    if ($pushed) { throw "HEAD is already on a remote ($pushed): rewriting now would break the public history" }
}
if (git status --porcelain --untracked-files=no) { throw 'commit or stash your changes first (git status)' }
git tag -f backup/before-authors HEAD
$env:FILTER_BRANCH_SQUELCH_WARNING = '1'
$filter = "export GIT_AUTHOR_NAME='$Name' GIT_AUTHOR_EMAIL='$Email' GIT_COMMITTER_NAME='$Name' GIT_COMMITTER_EMAIL='$Email'"
git filter-branch -f --env-filter $filter -- --branches
if ($LASTEXITCODE -ne 0) { throw 'filter-branch failed; nothing pushed, history is in tag backup/before-authors' }
git config user.name $Name
git config user.email $Email
Write-Host 'Authors now:'
git log --format='%an <%ae>' | Sort-Object | Get-Unique
