param(
    [string]$Iscc = 'ISCC.exe',
    [string]$CertificateThumbprint,
    [string]$TimestampUrl = 'http://time.certum.pl',
    [string]$SignTool = 'signtool.exe',
    # The web build for Quiet in an agent's side panel (web/build.sh on a Mac, or the one release.sh puts in the
    # app's Resources/web), installed in web beside quiet_md.exe. Required outside CI.
    [string]$Web
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$signed = $PSBoundParameters.ContainsKey('CertificateThumbprint')
if ($signed) {
    if ($CertificateThumbprint -notmatch '^[0-9a-fA-F]{40}$') { throw 'Provide the 40-character signing certificate thumbprint' }
    if (!(Test-Path "Cert:\CurrentUser\My\$CertificateThumbprint")) { throw 'Signing certificate not found in CurrentUser\My; connect your token or cloud signing client first' }
    $certificate = Get-Item "Cert:\CurrentUser\My\$CertificateThumbprint"
    $now = Get-Date
    if (!$certificate.HasPrivateKey -or $certificate.NotBefore -gt $now -or $certificate.NotAfter -le $now -or
        '1.3.6.1.5.5.7.3.3' -notin $certificate.EnhancedKeyUsageList.ObjectId.Value) {
        throw 'A valid code-signing certificate with access to its private key is required'
    }
    $timestamp = [uri]$TimestampUrl
    if (!$timestamp.IsAbsoluteUri -or $timestamp.Scheme -notin @('http', 'https') -or $TimestampUrl -match '[\s"$]') {
        throw 'Provide an absolute HTTP(S) RFC 3161 timestamp URL without spaces, quotes or dollar signs'
    }
    $SignTool = (Get-Command $SignTool -CommandType Application).Source
}
$mode = if ($signed) { 'signed' } else { 'unsigned' }
$output = Join-Path $root "dist/windows/$mode"
$stage = Join-Path $output ([guid]::NewGuid().ToString('N'))
Push-Location $root
try {
    # The dist profile (Cargo.toml), minus `strip`: MSVC keeps symbols out of
    # the exe anyway, and stripping would drop the .pdb kept below.
    $env:CARGO_PROFILE_DIST_STRIP = 'none'
    & cargo build --profile dist --locked
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item target/dist/quiet_md.exe, target/dist/atonacht-cli.exe $stage -Force
    if (!$env:VCToolsRedistDir) { throw 'Run from a Visual Studio developer shell to locate the C++ runtime' }
    $runtime = Get-ChildItem (Join-Path $env:VCToolsRedistDir 'x64/Microsoft.VC*.CRT/vcruntime140.dll') | Select-Object -First 1
    if (!$runtime) { throw 'The redistributable x64 vcruntime140.dll was not found' }
    Copy-Item $runtime.FullName $stage -Force
    if ($Web) {
        if (!(Test-Path (Join-Path $Web 'quiet_md_bg.wasm'))) { throw "$Web holds no web build (quiet_md_bg.wasm)" }
        Copy-Item $Web (Join-Path $stage 'web') -Recurse -Force
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue (Join-Path $stage 'web/libraries'), (Join-Path $stage 'web/index.html')
    } elseif (!$env:CI) { throw 'Pass -Web <web build> (web/build.sh on a Mac): the panel in Codex and Claude opens with it' }
    $compilerArgs = @("/DAppVersion=$version", "/DAppSource=$stage", "/O$stage")
    if ($signed) {
        $signScript = Join-Path $PSScriptRoot 'sign-windows-file.ps1'
        foreach ($exe in 'quiet_md.exe', 'atonacht-cli.exe') {
            & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $signScript -FilePath "$stage/$exe" -CertificateThumbprint $CertificateThumbprint -TimestampUrl $TimestampUrl -SignTool $SignTool
            if ($LASTEXITCODE -ne 0) { throw "Signing $exe failed" }
        }
        # Inno expands $q/$f itself; escape literal dollar signs in local paths.
        $ps = (Get-Command powershell.exe -CommandType Application).Source.Replace('$', '$$')
        $scriptPath = $signScript.Replace('$', '$$')
        $toolPath = $SignTool.Replace('$', '$$')
        $signCommand = '$q{0}$q -NoProfile -ExecutionPolicy Bypass -File $q{1}$q -CertificateThumbprint {2} -TimestampUrl $q{3}$q -SignTool $q{4}$q -FilePath $f' -f $ps, $scriptPath, $CertificateThumbprint, $TimestampUrl, $toolPath
        $compilerArgs += @('/DSigned', "/Satonacht=$signCommand")
    }
    & $Iscc @compilerArgs packaging/windows/quiet-md.iss
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
    $name = "atonacht-$version-windows-x64-setup.exe"
    $installer = Join-Path $stage $name
    if ($signed) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $signScript -VerifyOnly -FilePath $installer -CertificateThumbprint $CertificateThumbprint -TimestampUrl $TimestampUrl -SignTool $SignTool
        if ($LASTEXITCODE -ne 0) { throw 'Installer signature verification failed' }
    }
    $hash = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$installer.sha256", "$hash  $name`n", [System.Text.Encoding]::ASCII)
    Copy-Item $installer, "$installer.sha256" $output -Force
    # The portable ZIP (#565): the same signed programs, run where they are unpacked; portable.txt keeps
    # settings, the folder list, logs and caches in a data folder beside them (crates/core/src/app_dirs.rs).
    # It doesn't update itself (update.rs: no uninstaller beside it); a newer ZIP unpacks over it.
    $zipName = "quiet-md-$version-windows-x64-portable.zip"
    $zipStage = Join-Path $stage 'portable'
    New-Item -ItemType Directory -Force $zipStage | Out-Null
    Copy-Item "$stage/quiet_md.exe", "$stage/atonacht-cli.exe", "$stage/vcruntime140.dll", LICENSE, THIRD_PARTY.md $zipStage -Force
    $marker = "Quiet keeps its settings, folder list, logs and caches in the data folder beside this file,`r`nnot in AppData. Delete this file to use AppData instead.`r`n"
    [System.IO.File]::WriteAllText((Join-Path $zipStage 'portable.txt'), $marker, [System.Text.Encoding]::ASCII)
    $zip = Join-Path $output $zipName
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Compress-Archive -Path (Join-Path $zipStage '*') -DestinationPath $zip
    $zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$zip.sha256", "$zipHash  $zipName`n", [System.Text.Encoding]::ASCII)
    # Debug symbols for the logged panic addresses; kept, not published.
    Copy-Item target/dist/quiet_md.pdb (Join-Path $output "atonacht-$version-windows-x64.pdb") -Force
    Write-Output "$mode installer: $(Join-Path $output $name)"
    Write-Output "$mode portable: $zip"
} finally { Pop-Location }
