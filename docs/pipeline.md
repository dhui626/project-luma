# RAW Processing Pipeline

## Stage Order & Rationale

```
1. RAW Decode & Metadata Normalization
   └─► Distinguishes Bayer CFA vs already-demosaiced Linear DNG (never double-demosaic!)
2. Sensor Preprocessing (CFA or Linear Sensor Domain)
   ├─► LinearizationTable (when present)
   ├─► BlackLevel (scalar or BlackLevelRepeatDim 2D pattern) & WhiteLevel normalization
   ├─► ActiveArea & DefaultCropOrigin / DefaultCropSize crop
   ├─► Defective / Hot / Dead pixel suppression (CFA-aware median/gradient outlier test)
   ├─► DNG OpcodeList / GainMap lens shading & vignetting correction (applied once)
   └─► Lateral chromatic aberration correction (when calibrated or enabled)
3. Highlight Reconstruction (Sensor / Pre-Demosaic or Linear Domain)
   └─► Recovers partial channel saturation before demosaicing/color matrix amplifies clipping into magenta
   └─► Modes: clip, ratio, inpaint-opposed (default Normal), guided-laplacian (Max)
4. Demosaicing (Bayer CFA only; bypassed for Linear DNG)
   └─► Modes: bilinear (reference), vng, rcd (default Fast/Normal), amaze (Max), lmmse (high-ISO adaptive)
5. White Balance & Color Calibration
   ├─► Camera WB baseline or illuminant estimator (gray-world, shades-of-gray, gray-edge, robust-neutral)
   ├─► Kelvin / Tint / Warmth manual adjustments
   └─► Camera RGB -> XYZ -> Scene-Referred Linear Rec.2020
6. Physically Grounded Denoising (Linear Rec.2020 / CFA-calibrated)
   ├─► Noise model: variance(x) = a * x + b (from DNG NoiseProfile or robust MAD wavelet estimator)
   ├─► Generalized Anscombe Variance-Stabilizing Transform (GAT)
   ├─► Decoupled Chroma & Luma multiscale à trous wavelet shrinkage (BayesShrink) + edge-aware guided/NLM refinement
   └─► Adaptive bypass/minimal action on clean low-ISO images
7. Scene Analysis & Automatic Development Engine
   ├─► Computes luminance log-percentiles, dynamic range, clipping fractions, noise SNR, chroma, spatial frequency, scene hints
   └─► Selects bounded exposure, tone curve, local adaptation, denoise, sharpen, and style parameters (with proxy candidate evaluation in Normal/Max)
8. Exposure, Tone Mapping & Local Adaptation
   ├─► Exposure EV scaling (linear gain 2^EV), Whites/Blacks/Highlights/Shadows/Dehaze
   ├─► Restrained edge-aware local tone mapping (Guided Filter / Local Laplacian detail-base split; disabled by --global-only)
   └─► Global display transform: agx (default), sigmoid, filmic, reinhard
9. Creative Rendering & Style Engine (OKLab / OKLCH)
   ├─► Natural (default): restrained chroma, preserved lighting warmth/dimness/atmosphere, accurate skin tones
   ├─► Vivid: distinctive modern camera aesthetic, selective hue-dependent chroma shaping, deep dimensional shadows, protected skin tones
   └─► Perceptual --strength [0..100] interpolation + user Saturation / Vibrance / Contrast / Clarity / Texture
10. Detail Rendering & Sharpening
   ├─► Optional capture Richardson-Lucy deconvolution (Max)
   ├─► Noise-gated, halo-suppressed edge-aware unsharp masking & microcontrast
   └─► Output resolution-aware sharpening
11. Output Transform & Encoding
   ├─► Aspect-preserving Lanczos3 resize (when requested; no upscaling unless forced)
   ├─► Smooth OKLCH gamut mapping to target space (sRGB / Display P3 / Adobe RGB / Rec.2020)
   ├─► Transfer function (OETF) + TPDF dithering + Orientation transform
   └─► Encoder (JPEG / PNG / TIFF / AVIF / WebP) + ICC profile + EXIF preservation/stripping
```

## Quality Modes

| Stage | `fast` | `normal` *(default)* | `max` |
| :--- | :--- | :--- | :--- |
| Demosaic | Fast RCD / Bilinear fallback | RCD | AMaZE (or LMMSE at high ISO) |
| Highlight Recovery | Inpaint-Opposed (fast pass) | Inpaint-Opposed | Guided Laplacian |
| Denoising | Fast chroma + light guided luma | GAT + Multiscale Wavelet (Chroma+Luma) | GAT + Multiscale Wavelet + Edge-Aware NLM |
| Auto Engine | Single-pass heuristic analysis | Analysis + compact proxy candidate check | Multi-candidate proxy evaluation |
| Local Tone Mapping | Fast Guided Filter (1/4 proxy) | Guided Filter (1/2 scale) | Multiscale Local Laplacian / Full-res Guided |
| Detail Rendering | Fast edge-aware USM | Noise-gated halo-suppressed USM | Capture RL deconvolution + multiscale USM |
