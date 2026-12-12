# SPDX-License-Identifier: MIT
# Build a multiresolution Windows icon from the vendored Material Symbol.
$ErrorActionPreference="Stop"
Add-Type -AssemblyName PresentationCore,WindowsBase
$root=Split-Path $PSScriptRoot -Parent
[xml]$svg=Get-Content (Join-Path $root 'assets/hearing-aid.svg') -Raw
$geom=[Windows.Media.Geometry]::Parse($svg.svg.path.d).Clone()
$geom.Transform=[Windows.Media.TranslateTransform]::new(0,960)
$icons=@()
foreach ($n in 16,20,24,32,40,48,64,96,128,256) {
    $visual=[Windows.Media.DrawingVisual]::new()
    $dc=$visual.RenderOpen()
    $dc.PushTransform([Windows.Media.ScaleTransform]::new($n/1024,$n/1024))
    $gradient=[Windows.Media.LinearGradientBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#1688E8'),[Windows.Media.ColorConverter]::ConvertFromString('#004D9F'),65)
    $dc.DrawRoundedRectangle($gradient,$null,[Windows.Rect]::new(8,8,1008,1008),242,242)
    $dc.PushTransform([Windows.Media.TranslateTransform]::new(82,86))
    $dc.PushTransform([Windows.Media.ScaleTransform]::new(0.895,0.895))
    $dc.DrawGeometry([Windows.Media.Brushes]::White,$null,$geom)
    $dc.Close()
    $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new($n,$n,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bmp.Render($visual)
    $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
    $stream=[IO.MemoryStream]::new()
    $png.Save($stream)
    $icons+=@([pscustomobject]@{size=$n;bytes=$stream.ToArray()})
    $stream.Dispose()
}
$out=[IO.BinaryWriter]::new([IO.File]::Create((Join-Path $root 'assets/OpenASHA.ico')))
try {
    $out.Write([uint16]0); $out.Write([uint16]1); $out.Write([uint16]$icons.Count)
    $offset=6+16*$icons.Count
    foreach($item in $icons) {
        $out.Write([byte]($item.size%256));$out.Write([byte]($item.size%256))
        $out.Write([uint16]0);$out.Write([uint16]1);$out.Write([uint16]32)
        $out.Write([int]$item.bytes.Length);$out.Write([int]$offset)
        $offset+=$item.bytes.Length
    }
    foreach($item in $icons){$out.Write([byte[]]$item.bytes)}
} finally {$out.Dispose()}
