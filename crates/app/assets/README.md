# Java Version Manager artwork

The [vector mark](java-manager.svg) pairs a J with two offset bars. The upper bar represents a second Java version. The application embeds the PNG in its header and About page. Both Windows executables use the multi-resolution icon.

## Rebuild

Run these commands from the repository root with ImageMagick 7 and SVG support. The PNG and ICO are already in the source archive. A normal application build does not require a graphics tool.

```powershell
magick -background none crates/app/assets/java-manager.svg -depth 8 -define png:exclude-chunk=date,time PNG32:crates/app/assets/java-manager.png
magick crates/app/assets/java-manager.png -define icon:auto-resize=256,128,96,64,48,40,32,24,20,16 crates/app/assets/java-manager.ico
magick -background none docs/images/social-preview.svg -depth 8 -define png:exclude-chunk=date,time PNG24:docs/images/social-preview.png
```

The self-contained [light](../../../docs/images/header-light.svg) and [dark](../../../docs/images/header-dark.svg) headers and [social preview](../../../docs/images/social-preview.svg) use the same mark. Keep its paths and colour stops consistent when editing them. The preview is designed for Segoe UI on Windows.

## Distribution symbols

The [catalog strip](../../../docs/images/vendors.svg) uses geometric symbols matching the app’s vendor categories. They illustrate package choices and are independent of vendor logos. In the application, the built-in GPUI Kit icons use separate colour pairs for the two themes. See [vendor matching](../src/ui/vendor.rs), [trademarks](../../../TRADEMARKS.md) and [distribution licences](../../../JAVA-DISTRIBUTIONS.txt).
