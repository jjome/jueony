param([Parameter(Mandatory)][string]$Artifacts)
$ErrorActionPreference = 'Stop'
$Artifacts = (Resolve-Path -LiteralPath $Artifacts).Path
$poppler = (Get-Command pdftoppm.exe -ErrorAction Stop).Source

Add-Type -TypeDefinition @"
using System;
using System.IO;
public static class G055Ppm {
    public static void AssertSolid(string path) {
        var bytes = File.ReadAllBytes(path);
        var header = 0;
        for (var n = 0; n < 3; n++) header = Array.IndexOf(bytes, (byte)10, header) + 1;
        var size = System.Text.Encoding.ASCII.GetString(bytes, 0, header).Split('\n')[1].Split(' ');
        int w = int.Parse(size[0]), h = int.Parse(size[1]);
        int center = header + 3*((h/2)*w + w/2);
        if (Math.Abs(bytes[center] - 240) > 1 || Math.Abs(bytes[center+1] - 224) > 1 || Math.Abs(bytes[center+2] - 193) > 1)
            throw new Exception("Existing solid fill differs");
    }

    public static int[] Verify(string before, string edited) {
        var a = File.ReadAllBytes(before);
        var b = File.ReadAllBytes(edited);
        var header = 0;
        for (var n = 0; n < 3; n++) header = Array.IndexOf(a, (byte)10, header) + 1;
        var lines = System.Text.Encoding.ASCII.GetString(a, 0, header).Split('\n');
        var size = lines[1].Split(' ');
        int w = int.Parse(size[0]), h = int.Parse(size[1]);
        if (lines[0] != "P6" || lines[2] != "255" || a.Length != header + 3*w*h || a.Length != b.Length)
            throw new Exception("Unexpected PPM header");
        for (int i = 0; i < header; i++)
            if (a[i] != b[i]) throw new Exception("PPM headers differ");
        int count = 0, left = w, top = h, right = -1, bottom = -1;
        for (int i = 0; i < w*h; i++) {
            int j = header + 3*i;
            if (a[j] == b[j] && a[j+1] == b[j+1] && a[j+2] == b[j+2]) continue;
            int x = i % w, y = i / w;
            if (Math.Abs(x - w/2) > 8 || Math.Abs(y - h/2) > 8)
                throw new Exception("Pixel changed outside the centered PNG");
            count++;
            left = Math.Min(left, x); top = Math.Min(top, y);
            right = Math.Max(right, x); bottom = Math.Max(bottom, y);
        }
        int center = header + 3*((h/2)*w + w/2);
        if (b[center] != 123 || b[center+1] != 61 || b[center+2] != 227 || count < 100 || count > 225)
            throw new Exception("Unexpected PNG color or pixel count");
        return new int[] { w, h, count, left, top, right, bottom };
    }
}
"@

# Windows PowerShell hosts the OS-provided OCR, using the images rendered by Poppler.
$ocrScript = @"
`$Image = `$env:JUEONY_G055_OCR_IMAGE
`$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
`$null = [Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
`$null = [Windows.Storage.Streams.IRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime]
`$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
`$null = [Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
`$null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
`$null = [Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime]
`$adapter = [System.WindowsRuntimeSystemExtensions].GetMethods() |
    Where-Object { `$_.Name -eq 'AsTask' -and `$_.IsGenericMethodDefinition -and `$_.GetParameters().Count -eq 1 -and `$_.GetGenericArguments().Count -eq 1 } |
    Select-Object -First 1
function Await(`$Pending, [Type]`$Type) {
    `$task = `$adapter.MakeGenericMethod(`$Type).Invoke(`$null, @(`$Pending))
    `$task.Wait(-1) | Out-Null
    `$task.Result
}
`$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync(`$Image)) ([Windows.Storage.StorageFile])
`$stream = Await (`$file.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType,Windows.Storage.Streams,ContentType=WindowsRuntime])
`$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync(`$stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
`$bitmap = Await (`$decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
`$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime]::new('ko'))
if (!`$engine) { throw 'No installed Windows OCR language' }
(Await (`$engine.RecognizeAsync(`$bitmap)) ([Windows.Media.Ocr.OcrResult])).Text
"@
$ocrCommand = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($ocrScript))

foreach ($format in 'hwp', 'hwpx') {
    foreach ($stage in 'source', 'edited', 'undo', 'solid') {
        $prefix = Join-Path $Artifacts "$format-$stage"
        & $poppler -r 96 "$prefix.pdf" $prefix
        if ($LASTEXITCODE -ne 0) { throw "Poppler failed for $prefix" }
    }
    $image = [G055Ppm]::Verify(
        (Join-Path $Artifacts "$format-source-1.ppm"), (Join-Path $Artifacts "$format-edited-1.ppm"))
    foreach ($stage in 'edited-2', 'undo-1', 'undo-2') {
        $page = $stage[-1]
        $reference = Get-FileHash -LiteralPath (Join-Path $Artifacts "$format-source-$page.ppm")
        $candidate = Get-FileHash -LiteralPath (Join-Path $Artifacts "$format-$stage.ppm")
        if ($reference.Hash -ne $candidate.Hash) { throw "$format $stage differs from the source raster" }
    }
    Write-Output "$format raster size,count,bounds: $($image -join ',')"

    foreach ($page in 1, 2) {
        [G055Ppm]::AssertSolid((Join-Path $Artifacts "$format-solid-$page.ppm"))
    }
    foreach ($stage in 'edited', 'undo') {
        & $poppler -r 96 -f 1 -l 1 -x 377 -y 541 -W 40 -H 40 -png -singlefile (Join-Path $Artifacts "$format-$stage.pdf") (Join-Path $Artifacts "$format-center-$stage")
        if ($LASTEXITCODE -ne 0) { throw "Poppler center crop failed for $format $stage" }
    }

    foreach ($page in 1, 2) {
        $crop = Join-Path $Artifacts "$format-text-$page"
        & $poppler -r 144 -f $page -l $page -x 125 -y 115 -W 650 -H 200 -png -singlefile (Join-Path $Artifacts "$format-edited.pdf") $crop
        if ($LASTEXITCODE -ne 0) { throw "Poppler crop failed for $crop" }
        $env:JUEONY_G055_OCR_IMAGE = "$crop.png"
        $actual = (& powershell.exe -NoProfile -NonInteractive -EncodedCommand $ocrCommand) -join ' '
        if ($LASTEXITCODE -ne 0) { throw "Windows OCR failed for $crop" }
        $expected = if ($page -eq 1) { 'FIRST PAGE TEXT' } else { 'SECOND PAGE TEXT' }
        if (($actual -replace '\s','').ToUpperInvariant() -ne ($expected -replace '\s','')) {
            throw "$format page $page OCR: expected $expected, read $actual"
        }
        Write-Output "$format page $page OCR: $actual"
    }
}
