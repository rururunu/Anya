[CmdletBinding()]
param([Parameter(Position = 0)][string]$Notes)

$ErrorActionPreference = 'Stop'
if (-not $PSBoundParameters.ContainsKey('Notes')) {
    $Notes = Read-Host '请输入本次更新说明，然后按 Enter 开始打包'
}
if ([string]::IsNullOrWhiteSpace($Notes)) { throw '更新说明不能为空。' }

$root = $PSScriptRoot
$release = Join-Path $root 'release'
$utf8 = New-Object System.Text.UTF8Encoding($false)
$lockName = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($root.ToUpperInvariant())).Replace('/', '_')
$mutex = New-Object Threading.Mutex($false, "Local\AnyaDesktopPack-$lockName")
$locked = $false
$originals = @{}
$replacements = @{}
$stage = $null
$publishedFolder = $null
$complete = $false

function Invoke-PackNode([string]$script, [string[]]$arguments) {
    & node $script @arguments
    if ($LASTEXITCODE -ne 0) { throw "$script 失败，退出码 $LASTEXITCODE。" }
}

Push-Location -LiteralPath $root
try {
    try { $locked = $mutex.WaitOne(0) }
    catch [Threading.AbandonedMutexException] { $locked = $true }
    if (-not $locked) { throw '该仓库已有打包任务正在运行。' }
    [void][IO.Directory]::CreateDirectory($release)

    $config = Get-Content -Raw -Encoding UTF8 -LiteralPath 'src-tauri/tauri.conf.json' | ConvertFrom-Json
    $stable = '^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$'
    if ("v$($config.version)" -notmatch $stable) { throw 'Windows 自动打包需要三段数字版本号。' }
    $current = [version]$config.version
    $known = @(Get-ChildItem -LiteralPath $release -Directory | Select-Object -ExpandProperty Name)
    if ((Get-Command git -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath '.git')) {
        $known += @(git tag --list 'v*')
        if ($LASTEXITCODE -ne 0) { throw '读取本地版本标签失败。' }
    }
    $highest = $known | Where-Object { $_ -match $stable } |
        ForEach-Object { [version]$_.Substring(1) } | Sort-Object -Descending | Select-Object -First 1
    $version = $config.version
    if ($highest -and $highest -ge $current) {
        $version = '{0}.{1}.{2}' -f $highest.Major, $highest.Minor, ($highest.Build + 1)
    }
    $tag = "v$version"
    $destination = Join-Path $release $tag
    $stage = Join-Path $release ('.pack-' + [guid]::NewGuid().ToString('N'))
    [void][IO.Directory]::CreateDirectory($stage)
    $notesFile = Join-Path $stage 'notes.txt'
    [IO.File]::WriteAllText($notesFile, $Notes, $utf8)

    # Only replace the application version; preserve other edits and formatting.
    $lock = 'src-tauri/Cargo.lock'
    $cargo = 'src-tauri/Cargo.toml'
    $cargoText = [IO.File]::ReadAllText((Join-Path $root $cargo))
    $crate = [regex]::Match($cargoText, '(?ms)^\[package\]\s*\r?\n(?:(?!^\[).)*?^name\s*=\s*"([^"]+)"').Groups[1].Value
    if (-not $crate) { throw '无法读取 Rust 应用名称。' }
    $patterns = @{
        'package.json' = '(?m)^(  "version"\s*:\s*")([^"]+)(")'
        'src-tauri/tauri.conf.json' = '(?m)^(  "version"\s*:\s*")([^"]+)(")'
        $cargo = '(?ms)(^\[package\]\s*\r?\n(?:(?!^\[).)*?^version\s*=\s*")([^"]+)(")'
        $lock = ('(?m)(^\[\[package\]\]\r?\nname = "' + [regex]::Escape($crate) + '"\r?\nversion = ")([^"]+)(")')
    }
    foreach ($file in $patterns.Keys) {
        $path = Join-Path $root $file
        $text = [IO.File]::ReadAllText($path)
        $matchesFound = [regex]::Matches($text, $patterns[$file])
        if ($matchesFound.Count -ne 1 -or $matchesFound[0].Groups[2].Value -ne $config.version) {
            throw "请检查 $file 中的应用版本是否与 $($config.version) 一致。"
        }
        $part = $matchesFound[0].Groups[2]
        $replacements[$path] = $text.Remove($part.Index, $part.Length).Insert($part.Index, $version)
    }

    $baseline = $null
    $folders = Get-ChildItem -LiteralPath $release -Directory | Where-Object { $_.Name -match $stable } |
        Sort-Object { [version]$_.Name.Substring(1) } -Descending
    foreach ($folder in $folders) {
        $prior = [version]$folder.Name.Substring(1)
        if ($prior -lt [version]'0.3.2' -or $prior -ge [version]$version) { continue }
        $msi = Join-Path $folder.FullName "$($config.productName)_${prior}_x64.msi"
        if ([IO.File]::Exists($msi) -and [IO.File]::Exists("$msi.sig")) { $baseline = $msi; break }
    }

    Write-Host "正在构建 $tag"
    if ($version -ne $config.version) {
        foreach ($path in $replacements.Keys) {
            $originals[$path] = [IO.File]::ReadAllBytes($path)
            [IO.File]::WriteAllText($path, $replacements[$path], $utf8)
        }
    }
    Invoke-PackNode 'scripts/tauri-build.mjs' @('--ci')
    $argsForManifest = @('--tag', $tag, '--notes-file', $notesFile, '--out-dir', $stage)
    if ($baseline) { $argsForManifest += @('--previous-msi', $baseline) }
    Invoke-PackNode 'scripts/generate-latest-json.mjs' $argsForManifest

    # Publish the verified asset set first; switch the root manifest last.
    [IO.Directory]::Move((Join-Path $stage $tag), $destination)
    $publishedFolder = $destination
    $latest = Join-Path $release 'latest.json'
    $newLatest = Join-Path $stage 'latest.json'
    if ([IO.File]::Exists($latest)) {
        [IO.File]::Replace($newLatest, $latest, (Join-Path $stage 'previous-latest.json'))
    } else {
        [IO.File]::Move($newLatest, $latest)
    }
    $complete = $true
    Write-Host "打包完成，发布文件在 $destination"
} finally {
    try {
        if (-not $complete) {
            if ($publishedFolder) { [IO.Directory]::Move($publishedFolder, (Join-Path $stage $tag)) }
            foreach ($path in $originals.Keys) {
                # Keep edits someone made while the build was running.
                if ([IO.File]::ReadAllText($path) -ceq $replacements[$path]) {
                    [IO.File]::WriteAllBytes($path, $originals[$path])
                }
            }
        }
        if ($stage -and [IO.Directory]::Exists($stage) -and [IO.Path]::GetDirectoryName([IO.Path]::GetFullPath($stage)) -eq $release -and
            [IO.Path]::GetFileName($stage) -match '^\.pack-[0-9a-f]{32}$') {
            [IO.Directory]::Delete($stage, $true)
        }
    } finally {
        if ($locked) { $mutex.ReleaseMutex() }
        $mutex.Dispose()
        Pop-Location
    }
}
