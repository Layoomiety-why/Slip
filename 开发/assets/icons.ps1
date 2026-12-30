Add-Type -AssemblyName PresentationCore,WindowsBase
function New-SlipIconFrame([int]$n,[int]$kind) {
 $v=[Windows.Media.DrawingVisual]::new()
 $g=$v.RenderOpen()
 $g.PushTransform([Windows.Media.ScaleTransform]::new($n/100,$n/100))
 $bg=[Windows.Media.LinearGradientBrush]::new([Windows.Media.ColorConverter]::ConvertFromString('#46DD99'),[Windows.Media.ColorConverter]::ConvertFromString('#0EAB73'),64)
 $g.DrawRoundedRectangle($bg,$null,[Windows.Rect]::new(3,3,94,94),24,24)
 $white=[Windows.Media.Brushes]::White
 $light=[Windows.Media.BrushConverter]::new().ConvertFromString('#A2F4CF')
 $ink=[Windows.Media.BrushConverter]::new().ConvertFromString('#17B779')
 if($kind -eq 0){
 $g.DrawGeometry($white,$null,[Windows.Media.Geometry]::Parse('M25 29 Q25 22 32 22 H72 Q76 22 76 28 V59 L56 79 H32 Q25 79 25 72 Z'))
 $g.DrawGeometry($light,$null,[Windows.Media.Geometry]::Parse('M56 79 V65 Q56 59 62 59 H76 Z'))
 $g.DrawRoundedRectangle($ink,$null,[Windows.Rect]::new(34,35,32,6),3,3)
 $g.DrawRoundedRectangle($ink,$null,[Windows.Rect]::new(34,48,21,6),3,3)
 }elseif($kind -eq 1){
 $g.DrawGeometry($white,$null,[Windows.Media.Geometry]::Parse('M18 77 L30 61 Q30 22 79 18 Q80 32 72 44 L59 48 L69 49 Q54 69 38 66 L28 79 Q25 83 18 77 Z'))
 $g.DrawGeometry($ink,$null,[Windows.Media.Geometry]::Parse('M29 65 Q46 41 68 30 Q51 43 35 68 Z'))
 }else{
 $g.DrawGeometry($white,$null,[Windows.Media.Geometry]::Parse('M16 44 L79 20 Q84 18 82 25 L64 79 Q63 82 59 79 L45 62 L69 33 L38 55 L17 49 Q12 47 16 44 Z'))
 $g.DrawGeometry($light,$null,[Windows.Media.Geometry]::Parse('M38 55 L69 33 L45 62 L39 74 Z'))
 }
 $g.Pop();$g.Close()
 $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new($n,$n,96,96,[Windows.Media.PixelFormats]::Pbgra32)
 $bmp.Render($v)
 $enc=[Windows.Media.Imaging.PngBitmapEncoder]::new()
 $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
 $ms=[IO.MemoryStream]::new();$enc.Save($ms)
 return ,$ms.ToArray()
}
$frames=@{}
$sizes=16,20,24,32,40,48,64,96,128,256
foreach($n in $sizes){$frames[$n]=New-SlipIconFrame $n 0}
foreach($i in 0..2){[IO.File]::WriteAllBytes("$PSScriptRoot/icon-$i.png",(New-SlipIconFrame 128 $i))}
$b=[IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot/slip.ico"))
$b.Write([int16]0);$b.Write([int16]1);$b.Write([int16]$sizes.Count)
$offset=6+16*$sizes.Count
foreach($n in $sizes){
 $b.Write([byte]($n%256));$b.Write([byte]($n%256));$b.Write([int16]0);$b.Write([int16]1);$b.Write([int16]32)
 $b.Write([int]$frames[$n].Length);$b.Write([int]$offset);$offset+=$frames[$n].Length
}
foreach($n in $sizes){$b.Write([byte[]]$frames[$n])}
$b.Close()