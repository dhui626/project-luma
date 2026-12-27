# Color Science Specification

## Processing Domains & Pixel Conventions

Every stage operates in the mathematically appropriate domain:

| Stage | Domain | Numeric Precision | Nominal Range | Negative / >1.0 Values |
| :--- | :--- | :--- | :--- | :--- |
| Sensor Prep & Demosaicing | Camera Sensor Linear | `f32` | `[0.0, 1.0]` nominal saturation | Allowed (noise below black, GainMap > 1.0) |
| White Balance & Highlight Recovery | Camera Linear (WB-scaled) | `f32` | `[0.0, 1.0+]` | Preserved (headroom above 1.0 maintained) |
| Working Pipeline (Denoise, Exposure, Tone Map) | **Scene-Referred Linear Rec.2020 (D65)** | `f32` | `[0.0, +inf)` (18% gray = `0.18`) | Small negatives permitted; no premature clipping |
| Creative Color & Gamut Mapping | **OKLab / OKLCH** (and Linear Rec.2020) | `f32` | `L in [0, 1+]`, `C >= 0`, `h in [-pi, pi]` | Smooth cusp-aware compression |
| Output Encoding | Display-Referred Target Space (sRGB / Display P3 / Adobe RGB / Rec.2020) | `u8`, `u16`, or `f32` | `[0.0, 1.0]` (or unbounded for float TIFF) | Clamped with error-diffused/TPDF dithering on integer export |

## Camera Calibration (DNG Color Model)

Luma implements the Adobe DNG 1.6/1.7 colorimetric specification:

1. **Dual-Illuminant Interpolation**: Given `AsShotNeutral` (or user/auto WB neutral `w_cam`) and calibration illuminants `CalibrationIlluminant1` (e.g., StdA / 2856 K) and `CalibrationIlluminant2` (e.g., D65 / 6504 K):
   - Iteratively solve for the correlated color temperature `CCT` corresponding to `w_cam` (typically converges in <= 6 iterations).
   - Compute reciprocal temperature interpolation weight `g = (1/T - 1/T2) / (1/T1 - 1/T2)` clamped to `[0, 1]`.
   - Linearly interpolate `ColorMatrix`, `CameraCalibration`, and (when present) `ForwardMatrix`.
2. **Camera RGB -> CIE XYZ (D50)**:
   - If `ForwardMatrix` is present (preferred for accurate DNG color rendering):
     - Apply `AnalogBalance * CameraCalibration` and diagonal WB multipliers `D`, then map directly to `XYZ_D50 = ForwardMatrix * D * CamRGB`.
   - Otherwise, compute `XYZ_to_Cam = AnalogBalance * CameraCalibration * ColorMatrix`, invert to obtain `Cam_to_XYZ_D50`, and apply chromatic adaptation from scene illuminant to D50.
3. **Chromatic Adaptation (D50 <-> D65 & Partial Adaptation)**:
   - Supports **CAT16** (default) and **Bradford** cone-response matrices.
   - Partial adaptation factor `D_adapt` enables preserving intentional warm/cool ambient lighting in `Natural` mode (avoiding sterile over-neutralization of sunsets and candlelight).
4. **CIE XYZ (D65) -> Working Linear Rec.2020 (D65)**:
   - Rec.2020 primaries encompass nearly all real-world surface colors (Pointer's gamut) while keeping RGB channel operations well-conditioned without the imaginary-primary extreme-negative issues of ProPhoto RGB.

## Perceptual Gamut Compression & Hue Stability

Independent per-channel nonlinear curves in RGB cause hue skew (e.g., bright reds turning yellow, blues turning purple). Luma prevents this via:
- **AgX inset/outset rotation matrix** (configurable in AgX tone mapper) or **luminance-preserving / OKLab hue-restoring ratio scaling** in Sigmoid/Filmic modes.
- **Smooth cusp-aware OKLCH gamut mapping** into the target output gamut (sRGB, Display P3, Adobe RGB, Rec.2020) before OETF encoding, preserving hue angle `h` and lightness `L` smoothly as chroma approaches the gamut boundary.

## Supported Output Color Spaces & ICC Profiles

- **sRGB** *(default)*: IEC 61966-2-1 primaries & piecewise transfer function, embedded v2 ICC profile.
- **Display P3**: DCI-P3 primaries, D65 white point, sRGB transfer function, embedded ICC profile.
- **Adobe RGB (1998)**: Adobe RGB primaries, D65 white point, gamma 2.19921875, embedded ICC profile.
- **Rec. 2020**: ITU-R BT.2020 primaries, D65 white point, BT.2020 / sRGB-compatible transfer function, embedded ICC profile.
- **Linear Rec.2020 / Linear sRGB**: Gamma 1.0 for 16-bit / 32-bit float workflows.

## Calibration Accuracy Targets (Before Creative Rendering)

Evaluated via `eval/metrics.py` on synthetic & calibrated ColorChecker 24 targets:
- Mean CIEDE2000 (`ΔE00`): `< 2.0`
- Neutral patches `ΔE00`: `< 1.5`
- Skin-tone patches `ΔE00`: `< 2.5`
- 95th percentile `ΔE00`: `< 5.0`
