param(
    [string]$Source = (Join-Path $PSScriptRoot '..\assets\icons\ymin-dock-source.png'),
    [string]$OutputDirectory = (Join-Path $PSScriptRoot '..\assets\icons')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$sourceImage = [System.Drawing.Image]::FromFile((Resolve-Path -LiteralPath $Source))
try {
    $masterSize = 1024
    $master = [System.Drawing.Bitmap]::new($masterSize, $masterSize, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($master)
        try {
            $graphics.Clear([System.Drawing.Color]::Transparent)
            $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
            $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
            $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality

            $scale = [Math]::Min($masterSize / $sourceImage.Width, $masterSize / $sourceImage.Height)
            $width = [int][Math]::Round($sourceImage.Width * $scale)
            $height = [int][Math]::Round($sourceImage.Height * $scale)
            $x = [int](($masterSize - $width) / 2)
            $y = [int](($masterSize - $height) / 2)
            if ($sourceImage.Width -eq 471 -and $sourceImage.Height -eq 473) {
                # Trace the original rim in source coordinates, retaining the artwork.
                $outline = [System.Drawing.Drawing2D.GraphicsPath]::new()
                $brush = [System.Drawing.TextureBrush]::new($sourceImage, [System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
                try {
                    $outline.AddBezier(0,139,0,52,52,1,141,1)
                    $outline.AddBezier(330,1,419,1,470,52,470,139)
                    $outline.AddBezier(470,335,470,422,419,472,330,472)
                    $outline.AddBezier(141,472,52,472,0,422,0,335)
                    $outline.CloseFigure()
                    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
                    $graphics.ScaleTransform($masterSize / 471, $masterSize / 473)
                    $graphics.FillPath($brush, $outline)
                }
                finally {
                    $brush.Dispose()
                    $outline.Dispose()
                }
            }
            else { $graphics.DrawImage($sourceImage, $x, $y, $width, $height) }
        }
        finally { $graphics.Dispose() }

        $masterPath = Join-Path $OutputDirectory 'ymin-dock-1024.png'
        $master.Save($masterPath, [System.Drawing.Imaging.ImageFormat]::Png)

        foreach ($size in @(512, 256, 128, 64, 48, 32, 24, 16)) {
            $bitmap = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
            try {
                $g = [System.Drawing.Graphics]::FromImage($bitmap)
                try {
                    $g.Clear([System.Drawing.Color]::Transparent)
                    $g.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
                    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
                    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                    $g.DrawImage($master, 0, 0, $size, $size)
                }
                finally { $g.Dispose() }
                $bitmap.Save((Join-Path $OutputDirectory "ymin-dock-$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
            }
            finally { $bitmap.Dispose() }
        }

        # Windows ICO directory with PNG-compressed images for crisp scaling.
        $icoSizes = @(16, 24, 32, 48, 64, 128, 256)
        $entries = [System.Collections.Generic.List[byte[]]]::new()
        foreach ($size in $icoSizes) {
            $bitmap = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
            $stream = [System.IO.MemoryStream]::new()
            try {
                $g = [System.Drawing.Graphics]::FromImage($bitmap)
                try {
                    $g.Clear([System.Drawing.Color]::Transparent)
                    $g.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
                    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
                    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                    $g.DrawImage($master, 0, 0, $size, $size)
                }
                finally { $g.Dispose() }
                $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
                $entries.Add($stream.ToArray())
            }
            finally {
                $stream.Dispose()
                $bitmap.Dispose()
            }
        }

        $icoPath = Join-Path $OutputDirectory 'ymin-dock.ico'
        $file = [System.IO.File]::Create($icoPath)
        try {
            $writer = [System.IO.BinaryWriter]::new($file)
            try {
                $writer.Write([uint16]0)
                $writer.Write([uint16]1)
                $writer.Write([uint16]$icoSizes.Count)
                $offset = 6 + (16 * $icoSizes.Count)
                for ($i = 0; $i -lt $icoSizes.Count; $i++) {
                    $size = $icoSizes[$i]
                    $data = $entries[$i]
                    $writer.Write([byte]($(if ($size -eq 256) { 0 } else { $size })))
                    $writer.Write([byte]($(if ($size -eq 256) { 0 } else { $size })))
                    $writer.Write([byte]0)
                    $writer.Write([byte]0)
                    $writer.Write([uint16]1)
                    $writer.Write([uint16]32)
                    $writer.Write([uint32]$data.Length)
                    $writer.Write([uint32]$offset)
                    $offset += $data.Length
                }
                foreach ($data in $entries) { $writer.Write($data) }
            }
            finally { $writer.Dispose() }
        }
        finally { $file.Dispose() }

        Write-Output "Created PNG sizes 16–1024 and multi-size ICO in $OutputDirectory"
    }
    finally { $master.Dispose() }
}
finally { $sourceImage.Dispose() }
