param([Parameter(Mandatory = $true)][string]$SourceMsi,
      [Parameter(Mandatory = $true)][string]$TargetMsi,
      [Parameter(Mandatory = $true)][string]$PatchPath)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;

public static class MsiDelta {
    [StructLayout(LayoutKind.Sequential)]
    private struct DeltaInput { public IntPtr Start; public UIntPtr Size; public int Editable; }

    [DllImport("msdelta.dll", CharSet = CharSet.Unicode, SetLastError = true, ExactSpelling = true)]
    private static extern bool CreateDeltaW(long fileType, long setFlags, long resetFlags,
        string source, string target, string sourceOptions, string targetOptions,
        DeltaInput globalOptions, IntPtr targetFileTime, uint hashAlgorithm, string delta);

    [DllImport("msdelta.dll", CharSet = CharSet.Unicode, SetLastError = true, ExactSpelling = true)]
    private static extern bool ApplyDeltaW(long flags, string source, string delta, string target);

    public static void Build(string source, string target, string patch) {
        // RAW_ONLY, IGNORE_FILE_SIZE_LIMIT and CRC32 from the Windows SDK msdelta.h.
        if (!CreateDeltaW(1, 0x20000, 0, source, target, null, null,
                new DeltaInput(), IntPtr.Zero, 32, patch))
            throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    public static void Apply(string source, string patch, string target) {
        if (!ApplyDeltaW(0, source, patch, target))
            throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    public static string Hash(string path) {
        using (var stream = File.OpenRead(path))
        using (var digest = SHA256.Create())
            return Convert.ToBase64String(digest.ComputeHash(stream));
    }
}
'@
$source = (Resolve-Path -LiteralPath $SourceMsi).ProviderPath
$target = (Resolve-Path -LiteralPath $TargetMsi).ProviderPath
$patch = [IO.Path]::GetFullPath($PatchPath)
$reconstructed = Join-Path ([IO.Path]::GetDirectoryName($patch)) ([guid]::NewGuid().ToString() + '.msi')
try {
    [MsiDelta]::Build($source, $target, $patch)
    [MsiDelta]::Apply($source, $patch, $reconstructed)
    if ([MsiDelta]::Hash($reconstructed) -cne [MsiDelta]::Hash($target)) {
        throw 'Delta round trip did not reproduce the signed MSI.'
    }
} finally {
    if (Test-Path -LiteralPath $reconstructed) { Remove-Item -LiteralPath $reconstructed }
}
