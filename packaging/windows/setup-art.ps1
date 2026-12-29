#requires -Version 7.4
[CmdletBinding()]
param([Parameter(Mandatory)][string] $Directory)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$logo = [Drawing.Image]::FromFile((Resolve-Path -LiteralPath "$PSScriptRoot/../../crates/app/assets/java-manager.png").Path)
$panel = [Drawing.Bitmap]::new(656, 1256, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
$g = [Drawing.Graphics]::FromImage($panel)
$bg = [Drawing.Drawing2D.LinearGradientBrush]::new(
    [Drawing.Rectangle]::new(0, 0, 656, 1256), [Drawing.Color]::FromArgb(10, 30, 39),
    [Drawing.Color]::FromArgb(19, 76, 79), 70)
$ring = [Drawing.Pen]::new([Drawing.Color]::FromArgb(65, 98, 230, 209), 3)
$mint = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(135, 240, 212))
$muted = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(207, 228, 229))
$spot = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(44, 49, 200, 168))
$line = [Drawing.Pen]::new($mint, 7)
$font = [Drawing.Font]::new('Segoe UI', 69, [Drawing.FontStyle]::Bold, [Drawing.GraphicsUnit]::Pixel)
$digits = [Drawing.Font]::new('Segoe UI', 42, [Drawing.FontStyle]::Bold, [Drawing.GraphicsUnit]::Pixel)
try {
    $g.SmoothingMode = 'AntiAlias'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    $g.FillRectangle($bg, 0, 0, 656, 1256)
    foreach ($radius in 197, 268, 364, 465) {
        $g.DrawEllipse($ring, (328 - $radius), (316 - $radius), (2 * $radius), (2 * $radius))
    }
    $g.FillEllipse($spot, 112, 100, 432, 432)
    foreach ($p in @(@(67, 254), @(521, 353), @(328, 48), @(437, 663))) {
        $g.FillEllipse($mint, ($p[0] - 8), ($p[1] - 8), 16, 16)
    }
    $g.DrawImage($logo, [Drawing.Rectangle]::new(174, 162, 308, 308))
    $g.DrawString('Java', $font, $mint, 67, 676)
    $g.DrawString('Version', $font, [Drawing.Brushes]::White, 67, 754)
    $g.DrawString('Manager', $font, [Drawing.Brushes]::White, 67, 832)
    $g.DrawLine($ring, 120, 1088, 536, 1088)
    foreach ($id in 0, 1, 2) {
        $x = 134 + 194 * $id
        $g.FillEllipse($bg, ($x - 55), 1033, 110, 110)
        $g.DrawEllipse($ring, ($x - 55), 1033, 110, 110)
        if ($id -eq 1) {
            $g.FillEllipse($spot, ($x - 55), 1033, 110, 110)
            $g.DrawEllipse($line, ($x - 55), 1033, 110, 110)
        }
        $g.DrawString(@('17', '21', '25')[$id], $digits, $(if ($id -eq 1) { $mint } else { $muted }), ($x - 29), 1059)
    }
    $panel.Save((Join-Path $Directory 'welcome.bmp'), [Drawing.Imaging.ImageFormat]::Bmp)
    foreach ($color in 'White', '#2b2b2b') {
        $badge = [Drawing.Bitmap]::new(220, 220, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
        $canvas = [Drawing.Graphics]::FromImage($badge)
        try {
            $canvas.Clear([Drawing.ColorTranslator]::FromHtml($color))
            $canvas.InterpolationMode = 'HighQualityBicubic'
            $canvas.DrawImage($logo, [Drawing.Rectangle]::new(20, 20, 180, 180))
            $file = if ($color -eq 'White') { 'badge.bmp' } else { 'badge-dark.bmp' }
            $badge.Save((Join-Path $Directory $file), [Drawing.Imaging.ImageFormat]::Bmp)
        } finally { $canvas.Dispose(); $badge.Dispose() }
    }
} finally {
    foreach ($item in $digits, $font, $line, $spot, $muted, $mint, $ring, $bg, $g, $panel, $logo) { $item.Dispose() }
}
