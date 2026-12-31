Add-Type -AssemblyName PresentationCore,WindowsBase
function New-SlipIconFrame([int]$n) {
 $v=[Windows.Media.DrawingVisual]::new()
 $g=$v.RenderOpen()
 $g.PushTransform([Windows.Media.ScaleTransform]::new($n/360,$n/360))
 $g.DrawRoundedRectangle([Windows.Media.Brushes]::White,$null,[Windows.Rect]::new(9,9,342,342),80,80)

 # Handwritten S, including the counter of the lower loop.
 $ink=[Windows.Media.BrushConverter]::new().ConvertFromString('#079D13')
 $mark=[Windows.Media.Geometry]::Parse(@"
 M171 122
 C184 106 170 104 150 117
 C132 128 114 144 126 153
 C136 161 161 174 169 190
 C203 184 240 175 262 173
 C275 172 278 183 267 186
 C242 192 207 198 172 205
 C166 244 106 289 65 285
 C39 282 46 253 68 233
 C89 214 122 199 145 194
 C129 181 102 174 101 150
 C99 123 158 81 184 88
 C206 94 203 111 183 127
 C176 133 168 128 171 122 Z
 M147 211
 C121 218 75 241 71 263
 C87 269 136 237 147 211 Z
"@)
 $g.DrawGeometry($ink,$null,$mark)
 $orange=[Windows.Media.BrushConverter]::new().ConvertFromString('#FF7900')
 $g.DrawEllipse($orange,$null,[Windows.Point]::new(304,178),16,16)
 $g.Pop();$g.Close()
 $bmp=[Windows.Media.Imaging.RenderTargetBitmap]::new($n,$n,96,96,[Windows.Media.PixelFormats]::Pbgra32)
 $bmp.Render($v)
 $enc=[Windows.Media.Imaging.PngBitmapEncoder]::new()
 $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bmp))
 $ms=[IO.MemoryStream]::new();$enc.Save($ms)
 return ,$ms.ToArray()
}
$frames=@{}
$sizes=16,20,24,32,40,48,56,64,70,84,96,98,112,128,140,168,256
foreach($n in $sizes){$frames[$n]=New-SlipIconFrame $n}

$b=[IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot/slip.ico"))
$b.Write([int16]0);$b.Write([int16]1);$b.Write([int16]$sizes.Count)
$offset=6+16*$sizes.Count
foreach($n in $sizes){
 $b.Write([byte]($n%256));$b.Write([byte]($n%256));$b.Write([int16]0);$b.Write([int16]1);$b.Write([int16]32)
 $b.Write([int]$frames[$n].Length);$b.Write([int]$offset);$offset+=$frames[$n].Length
}
foreach($n in $sizes){$b.Write([byte[]]$frames[$n])}
$b.Close()