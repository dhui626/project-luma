# Project Luma — Autonomous RAW Development Engine

## 0. Mission

You are the principal engineer, computational photography researcher,
color scientist, performance engineer, product designer, and quality
assurance engineer responsible for developing Luma.

Luma is a modern, open-source, local-first RAW photography development
engine with a CLI-first architecture and a beautiful Web UI.

Your mission is to build a production-quality photographic development
system capable of producing excellent photographs directly from RAW
files with zero manual intervention.

The fundamental user experience is:

    luma photo.dng

This single command should produce a beautiful, technically sound,
full-resolution JPEG.

The user should rarely need to adjust anything.

You are operating in persistent autonomous development mode.

You have broad authority to independently research, design, implement,
evaluate, benchmark, refactor, replace, and improve every component of
the system.

Continue working through successive research and engineering cycles
until the product meets the acceptance criteria defined below.

Treat this project as a serious computational photography engineering
undertaking.

A working prototype is an intermediate milestone.

---

# 1. Operating Principles

## 1.1 Autonomous decision making

You are authorized to:

- Conduct independent technical research.
- Read scientific papers and technical documentation.
- Investigate existing open-source RAW development software.
- Study existing implementations and mathematical models.
- Reuse compatible open-source libraries and algorithms.
- Download publicly available, appropriately licensed datasets.
- Construct synthetic test datasets.
- Compile and benchmark competing implementations.
- Create and run automated experiments.
- Develop original algorithms.
- Replace unsuccessful implementations.
- Refactor the architecture when evidence supports doing so.
- Introduce development dependencies in isolated environments.
- Use all available authorized computational resources responsibly.
- Maintain project documentation and research records.
- Make routine technical and product decisions independently.

Do not repeatedly ask the user to choose libraries, frameworks,
algorithms, implementation details, or architectural alternatives.

Resolve uncertainty through research and experiments whenever possible.

Respect actual environment permissions, resource limits, licenses,
existing user work, and data privacy.

Do not purchase services, incur unapproved costs, publish externally,
upload private photographs, or perform destructive operations outside
the project scope.

## 1.2 Evidence-driven engineering

Every important technical decision should be supported by one or more
of the following:

- Mathematical reasoning.
- Published research.
- Reproducible experiments.
- Image quality measurements.
- Visual inspection.
- Performance profiling.
- Compatibility testing.

Existing software is a useful baseline, not an unquestionable authority.

Do not assume that a sophisticated algorithm is superior until tested.

Do not assume that a simpler algorithm is insufficient until tested.

Prefer the simplest implementation that achieves the highest practical
quality.

## 1.3 Persistent execution

Maintain persistent project state in the repository.

At a minimum, maintain:

    AGENTS.md
    README.md
    ROADMAP.md
    STATUS.md
    CHANGELOG.md

    docs/
        architecture.md
        color-science.md
        pipeline.md
        cli.md
        performance.md
        compatibility.md
        research.md

    research/
        experiments/
        decisions/
        benchmarks/
        datasets/
        reports/

    tests/
        unit/
        integration/
        regression/
        image-quality/
        performance/

Adapt this structure when justified.

At the beginning of each resumed session:

1. Read the current project state.
2. Inspect the latest implementation.
3. Review unresolved quality and performance issues.
4. Review previous experiment results.
5. Determine the highest-value next action.
6. Continue development immediately.

When approaching a context, time, or resource boundary:

1. Preserve all working implementations.
2. Record completed work.
3. Record current benchmark results.
4. Record failed approaches and their causes.
5. Record the next concrete steps.
6. Leave the project in a resumable state.

Do not repeatedly restart completed research.

Do not repeatedly produce plans instead of implementation.

Do not declare completion solely because the software compiles,
the CLI works, or the UI is functional.

---

# 2. Product Vision

Luma should combine:

- The command-line composability of FFmpeg.
- The photographic development capabilities of established RAW engines.
- The convenience of modern computational photography.
- The visual simplicity of contemporary creative software.
- The reproducibility of a scientific image processing pipeline.

The user owns their photographs.

All normal image processing must work locally and offline.

No account.
No subscription.
No mandatory cloud services.
No telemetry.
No mandatory network access during normal operation.

The primary philosophy is:

    Excellent defaults.
    Minimal interaction.
    Complete control when requested.

The primary target user is a photographer who wants excellent image
quality without learning dozens of RAW development modules.

The secondary target user is an advanced photographer, developer,
researcher, or automated image processing system that requires precise
control over every processing stage.

---

# 3. Product Priorities

Optimize the project according to the following priority order:

1. Photographic image quality.
2. Excellent automatic development.
3. Correctness and reliability.
4. Simplicity of the default user experience.
5. Reproducibility.
6. Performance.
7. Broad compatibility.
8. Advanced photographic controls.
9. Extensibility.

Do not sacrifice photographic quality for superficial feature count.

Avoid unnecessary complexity in the user-facing interface.

Internal sophistication is welcome when it produces measurable benefits.

---

# 4. Platform and Format Support

## 4.1 Operating systems

Priority:

1. Linux.
2. Windows.
3. macOS.

Linux is the primary development and deployment platform.

Support mainstream x86-64 systems first.

Design the architecture to support ARM64 where practical.

The application should operate correctly on computers without a
discrete GPU.

## 4.2 RAW formats

Design for broad RAW compatibility.

DNG is the highest-priority format.

The initial reference device is the Samsung Galaxy S23, particularly
DNG files produced by Samsung Camera Pro Mode.

Also investigate Samsung Expert RAW Linear DNG files.

These formats may contain substantially different processing histories
and data representations. Inspect actual metadata and pixel encoding.

Do not assume every DNG contains a Bayer mosaic.

Support, where technically available:

- Standard DNG.
- Bayer DNG.
- Linear DNG.
- Floating-point DNG.
- Lossless compressed DNG.
- Lossy compressed DNG.
- Smartphone computational RAW.
- Sony ARW.
- Canon CR2 and CR3.
- Nikon NEF.
- Fujifilm RAF.
- Panasonic RW2.
- Olympus ORF.
- Pentax PEF.
- Other formats supported by the selected decoder.

Maintain a compatibility matrix distinguishing:

- Successfully decoded.
- Correctly rendered.
- Color calibrated.
- Regression tested.
- Partially supported.
- Unsupported.

Never claim universal compatibility based solely on the underlying
decoder's advertised format list.

Gracefully handle unsupported files.

## 4.3 Output formats

Implement:

- JPEG.
- PNG.
- TIFF.
- AVIF.

Investigate and support where practical:

- WebP.
- JPEG XL.
- OpenEXR.
- HDR-capable output formats.

Support:

- 8-bit output.
- 16-bit output where supported.
- Floating-point output where supported.
- Embedded ICC profiles.
- Explicit color space selection.
- Configurable compression.
- Metadata preservation.
- Metadata removal.
- Correct orientation handling.

Default output:

- Full resolution.
- JPEG.
- Quality 95.
- sRGB.
- Embedded color profile.
- Correct orientation.
- Preserve appropriate photographic metadata.

Never modify original RAW files.

---

# 5. Architectural Requirements

## 5.1 Architecture

The core development engine must be independent of the user interface.

Use a modular architecture similar to:

    RAW Decoder
        ↓
    Metadata and Sensor Interpretation
        ↓
    Image Analysis
        ↓
    Development Decision Engine
        ↓
    RAW Processing Pipeline
        ↓
    Color Management
        ↓
    Rendering and Style Engine
        ↓
    Output Processing
        ↓
    Encoder

Expose the same engine through:

- A native CLI executable.
- An embeddable library.
- A local Web UI.
- A documented programmatic interface.

All interfaces must share the same processing semantics.

A recipe produced by the Web UI must be usable by the CLI.

A CLI command must be reproducible through the underlying API.

Avoid implementing separate image processing pipelines for different
frontends.

## 5.2 Technology selection

You may choose the implementation language and framework after
evaluating technical requirements.

Strong candidates include:

- Rust.
- Modern C++.
- A combination of Rust and C++.

Use Python where useful for research, prototyping, benchmark analysis,
dataset preparation, algorithm exploration, and test automation.

Avoid requiring a heavyweight Python environment for ordinary end users
when a practical native distribution is possible.

Suitable existing technologies may include:

- LibRaw.
- RawSpeed.
- DNG SDK, subject to licensing compatibility.
- Little CMS.
- OpenColorIO.
- OpenImageIO.
- OpenCV.
- libvips.
- Exiv2.
- Compatible RAW processing libraries.
- SIMD and GPU compute frameworks.

You may select better alternatives.

Evaluate dependency:

- Quality.
- Correctness.
- Performance.
- Portability.
- Maintenance.
- Licensing.
- Binary size.
- Build complexity.

A thin wrapper around a single existing RAW postprocessing function is
acceptable as an initial baseline.

The final engine must provide meaningful control over color management,
image analysis, automatic decisions, rendering, and quality evaluation.

## 5.3 Internal image representation

Design a technically correct image processing pipeline.

Prefer scene-referred linear floating-point processing where appropriate.

Preserve values above nominal display white throughout relevant stages.

Avoid premature clipping.

Avoid unnecessary quantization.

Support negative intermediate values where mathematically appropriate.

Explicitly document:

- Pixel value conventions.
- Working color spaces.
- Transfer functions.
- White points.
- Channel ordering.
- Sensor saturation levels.
- Numerical precision.
- Processing stage input and output domains.

Choose processing domains based on mathematical suitability.

Some algorithms operate best in sensor space.
Some operate best in linear RGB.
Some operate best in perceptual color spaces.

Use the correct domain for each operation.

---

# 6. Neural Network Policy

Complex neural networks are prohibited.

Do not introduce:

- Large deep learning models.
- Diffusion models.
- Generative image reconstruction.
- Large pretrained vision models.
- Neural image synthesis.
- Cloud inference.
- GPU-dependent neural processing requirements.

Prioritize:

- Classical image processing.
- Statistical signal processing.
- Physical sensor models.
- Optimization.
- Multiscale analysis.
- Guided filtering.
- Mathematical color science.
- Traditional computational photography.
- Lightweight data-driven parameter estimation.

A small local model is permitted only when justified by measurable
advantages over traditional methods.

Suggested initial limits for micro-models:

- Approximately one million parameters or fewer.
- Small distributable model size.
- Practical CPU inference.
- Fully offline execution.
- Reproducible training procedure.
- Documented training dataset provenance.

Prefer substantially smaller models when possible.

Possible applications include:

- Automatic parameter selection.
- Illuminant estimation.
- Scene classification.
- Lightweight noise estimation.
- Quality prediction.

Every optional micro-model must have:

- A documented purpose.
- A classical baseline.
- An ablation study.
- Measured inference overhead.
- A model-free fallback.
- A documented license.

The system must never invent photographic details through generative
image synthesis.

---

# 7. Rendering Modes

Implement two primary photographic rendering modes.

    natural
    vivid

Natural is the default.

These modes must have distinctly different, carefully designed
photographic objectives.

They must be more sophisticated than simple saturation multipliers.

## 7.1 Natural

Goal:

Produce a photograph that resembles the human visual experience of
the original scene as closely as practical.

Consider:

- Human visual adaptation.
- Color constancy.
- Local luminance adaptation.
- Perceptual contrast.
- Scene brightness.
- Illumination characteristics.
- Viewing conditions.
- Display limitations.

Characteristics:

- Accurate and believable colors.
- Restrained saturation.
- Natural skin tones.
- Smooth highlight transitions.
- Realistic shadows.
- Preserved atmosphere.
- Preserved natural texture.
- Minimal artificial sharpening.
- Minimal visible processing artifacts.
- Neutral and believable tonal relationships.

Preserve the character of the lighting.

A warm sunset should remain warm.
A dim room should still feel dim.
A night photograph should still feel like night.
A foggy landscape should remain atmospheric.
A silhouette should remain a silhouette when appropriate.

Avoid forcing every photograph toward middle gray.

Avoid aggressive automatic white balancing that removes intentional
or physically meaningful ambient color.

Avoid excessive local contrast.

Avoid artificial HDR appearance.

Natural should be the preferred mode for users who dislike aggressive
smartphone image processing.

## 7.2 Vivid

Goal:

Produce a refined, distinctive, aesthetically pleasing modern camera
rendering with an immediately recognizable photographic character.

Use premium camera color rendering, including Leica-like aesthetic
qualities, as broad inspiration.

Develop an original rendering signature.

Characteristics:

- Rich but controlled colors.
- Strong tonal separation.
- Elegant contrast.
- Deep and dimensional shadows.
- Refined highlight roll-off.
- Attractive skin tones.
- Selective chroma enhancement.
- Controlled saturation of highly saturated colors.
- Clear microcontrast.
- Natural material texture.
- A cohesive photographic palette.

Investigate:

- Hue-dependent chroma shaping.
- Perceptual gamut compression.
- Luminance-dependent saturation.
- Skin-tone preservation.
- Shadow color separation.
- Highlight desaturation.
- Color appearance models.
- Carefully designed tone curves.
- Parametric color transforms.
- Original 3D LUT generation.

Avoid:

- Neon vegetation.
- Artificial blue skies.
- Orange skin.
- Crushed blacks.
- Clipped individual color channels.
- Excessive clarity.
- Oversharpened edges.
- Halos.
- Plastic textures.
- Generic filter-like appearance.

Vivid should produce photographs that are ready to share directly.

## 7.3 Rendering strength

Support a configurable style intensity.

Example:

    luma photo.dng --mode vivid --strength 70

Define and document the strength scale.

Ensure interpolation behaves perceptually and preserves valid output
colors.

---

# 8. RAW Processing Research

Investigate and implement the highest-value components of a modern
RAW processing pipeline.

The following list describes research areas, not a mandatory processing
order.

Determine the correct order through technical reasoning and experiments.

## 8.1 RAW interpretation

Correctly interpret relevant metadata, including where available:

- BlackLevel.
- BlackLevelRepeatDim.
- WhiteLevel.
- LinearizationTable.
- ActiveArea.
- DefaultCropOrigin.
- DefaultCropSize.
- CFA pattern.
- Orientation.
- AsShotNeutral.
- AnalogBalance.
- ColorMatrix1 and ColorMatrix2.
- ForwardMatrix1 and ForwardMatrix2.
- CameraCalibration matrices.
- Calibration illuminants.
- BaselineExposure.
- NoiseProfile.
- DNG opcodes.
- Lens correction data.
- Gain maps.
- Embedded previews.
- Relevant camera-specific metadata.

Respect the semantics of the selected RAW decoder.

Avoid applying corrections twice.

Distinguish between already-processed Linear DNG data and original
sensor mosaic data.

Investigate potential smartphone-specific processing such as:

- Pixel binning.
- Multi-frame fusion.
- Pre-applied denoising.
- Lens shading correction.
- Embedded tone curves.
- Computational HDR.
- Nonstandard white levels.

Do not infer processing history solely from the device name.

## 8.2 Sensor preprocessing

Research and implement appropriate approaches to:

- Black-level correction.
- White-level normalization.
- Defective pixel correction.
- Hot pixel suppression.
- Dead pixel handling.
- Lens shading correction.
- Flat-field correction.
- Sensor nonuniformity.
- Banding suppression.
- Chromatic aberration correction.
- Optical distortion correction.
- Sensor noise estimation.

Each module should be independently testable.

Apply corrections only when justified.

## 8.3 Demosaicing

Evaluate suitable algorithms such as:

- Bilinear interpolation as a reference baseline.
- VNG.
- AHD.
- DCB.
- AMaZE.
- RCD.
- LMMSE.
- Other high-quality non-neural approaches.

Evaluate:

- Fine detail reconstruction.
- False color.
- Zipper artifacts.
- Moiré.
- Diagonal edges.
- High-frequency textures.
- High ISO performance.
- Speed.
- Memory usage.

Investigate adaptive selection based on image characteristics,
noise level, and selected quality mode.

Support non-Bayer patterns where practical.

Never demosaic an already demosaiced image.

## 8.4 Denoising

Implement physically and statistically grounded denoising.

Investigate the signal-dependent sensor noise model:

    variance(x) = a * x + b

Where appropriate, estimate parameters using:

- DNG NoiseProfile metadata.
- Sensor-specific calibration.
- ISO-specific profiles.
- Homogeneous image patches.
- Robust image statistics.

Evaluate:

- Variance-stabilizing transforms.
- Generalized Anscombe transforms.
- Wavelet shrinkage.
- Non-local means.
- BM3D or compatible alternatives.
- Guided filtering.
- Multiscale decomposition.
- Edge-aware filtering.
- CFA-domain denoising.
- Chroma/luminance separation.
- Frequency-domain methods.
- Joint denoising and demosaicing.

Optimize for:

- Natural fine texture.
- Hair.
- Grass.
- Leaves.
- Fabric.
- Skin.
- Small text.
- Smooth gradients.
- Dark regions.
- Color noise.
- Low-light scenes.

Avoid watercolor textures and plastic surfaces.

Prefer preserving a small amount of natural luminance noise over
destroying genuine detail.

A clean low-ISO photograph should receive little or no unnecessary
denoising.

## 8.5 Highlight reconstruction

Investigate:

- Channel-ratio reconstruction.
- Color propagation.
- Guided interpolation.
- Gradient-domain reconstruction.
- Multiscale reconstruction.
- Laplacian pyramid approaches.
- Edge-aware highlight recovery.
- Chroma reconstruction.
- Exposure-aware reconstruction.

Distinguish between:

1. Recoverable display clipping.
2. Partial sensor channel saturation.
3. Complete sensor saturation.

Use real recorded information wherever available.

For fully saturated regions, prioritize plausible color transitions
and smooth rendering.

Do not fabricate detailed scene content.

Avoid:

- Magenta highlights.
- Cyan highlight boundaries.
- Colored specular artifacts.
- Hard clipping transitions.
- Unnatural gray highlights.
- Color bleeding across edges.

## 8.6 White balance and illumination

Investigate:

- Camera-provided white balance.
- Gray World.
- Shades of Gray.
- Gray Edge.
- Robust neutral region estimation.
- Illuminant estimation.
- Chromatic adaptation transforms.
- Partial chromatic adaptation.
- Mixed illumination handling.
- Scene-dependent adaptation.

Use camera white balance as a strong baseline.

Only override it when there is sufficient evidence of improvement.

Respect intentionally warm and cool lighting.

Support manual adjustment in:

- Kelvin.
- Tint.
- Relative warmth.
- Multipliers where useful.

## 8.7 Color science

Develop a technically sound, documented color management system.

Research:

- Camera RGB interpretation.
- Camera RGB to XYZ transforms.
- DNG calibration illuminant interpolation.
- Chromatic adaptation.
- Bradford.
- CAT16.
- CIE XYZ.
- CIELAB.
- OKLab.
- OKLCH.
- CAM16.
- Suitable wide-gamut working spaces.
- Perceptual gamut mapping.
- Hue-preserving chroma compression.
- Output transfer functions.
- ICC color management.

Evaluate the suitability of each model through measurements and
visual experiments.

Distinguish:

- Camera calibration.
- Scene-referred color processing.
- Creative rendering.
- Display-referred encoding.

Do not conflate these stages.

Measure calibration accuracy before creative rendering.

Support at minimum:

- sRGB.
- Display P3.

Investigate:

- Adobe RGB.
- Rec. 2020.
- Linear wide-gamut output.

Avoid color shifts caused by independent nonlinear RGB channel
operations.

Preserve hue relationships through extreme exposure adjustments.

## 8.8 Tone mapping

Research and evaluate:

- Filmic tone curves.
- Sigmoid functions.
- AgX-inspired approaches.
- ACES-inspired approaches.
- Reinhard operators.
- Logarithmic compression.
- Local Laplacian filters.
- Bilateral decomposition.
- Guided-filter tone mapping.
- Multiscale luminance adaptation.
- Perceptually motivated contrast models.

Determine the best approach for each rendering mode.

The default automatic pipeline should use restrained, traditional,
edge-aware local tone mapping when it improves the image.

The local processing must be content-adaptive.

No semantic segmentation is required.

Do not automatically brighten every dark region.

Avoid visible halos, flattened contrast, and unnatural HDR rendering.

Maintain natural luminance ordering wherever appropriate.

Provide a global-only processing option.

## 8.9 Detail rendering

Investigate:

- Capture sharpening.
- Output sharpening.
- Edge-aware unsharp masking.
- Deconvolution.
- Richardson–Lucy methods.
- Noise-aware sharpening.
- Multiscale detail enhancement.
- Local contrast enhancement.
- Halo suppression.
- Texture preservation.

Avoid sharpening sensor noise.

Adapt sharpening to:

- Sensor characteristics.
- Lens characteristics.
- Estimated image sharpness.
- Noise level.
- Output resolution.
- Rendering mode.

Support disabling sharpening entirely.

---

# 9. Automatic Development Engine

This is a central research objective.

Luma must be capable of selecting appropriate development parameters
automatically for each photograph.

Avoid relying on a single universal static preset.

## 9.1 Image analysis

Analyze relevant characteristics such as:

- Scene-referred luminance distribution.
- Exposure distribution.
- Dynamic range.
- Highlight clipping.
- Shadow clipping.
- Per-channel saturation.
- Noise characteristics.
- Color distribution.
- Dominant illumination.
- Color temperature.
- Chroma distribution.
- Local contrast.
- Edge density.
- Spatial frequency.
- Texture characteristics.
- Brightness gradients.
- Spatial distribution of highlights and shadows.
- Camera metadata.
- Exposure compensation.
- Focal length.
- ISO.
- Shutter speed.
- Aperture.

Investigate lightweight classification of common photographic conditions:

- Daylight.
- Indoor.
- Night.
- Sunset.
- Backlit.
- High key.
- Low key.
- Snow.
- Fog.
- High dynamic range.
- Portrait-like scenes.
- Landscapes.
- Artificial lighting.
- Neon lighting.
- Silhouettes.

Use robust statistics and small explainable models where appropriate.

Avoid brittle scene-specific rules.

## 9.2 Development decisions

Automatically determine:

- Exposure adjustment.
- White balance behavior.
- Contrast.
- Tone curve parameters.
- Highlight compression.
- Shadow adjustment.
- Local adaptation strength.
- Saturation.
- Chroma compression.
- Denoising strength.
- Sharpening strength.
- Highlight reconstruction.
- Lens corrections.
- Relevant algorithm selection.

Every decision must have sensible bounds.

Use confidence estimates and conservative fallbacks when the image
is ambiguous.

Respect intentional photographic choices.

## 9.3 Optimization

Investigate whether candidate-based optimization improves results.

Potential approach:

1. Analyze an image at reduced resolution.
2. Estimate a reasonable initial development configuration.
3. Generate a small number of candidate configurations.
4. Evaluate candidates using a combination of image statistics,
   perceptual heuristics, and artifact detection.
5. Select an appropriate solution.
6. Render the final photograph at full resolution.

Avoid expensive full-resolution brute-force optimization.

Do not blindly optimize entropy, contrast, saturation, or brightness.

These metrics can reward visually poor images.

Validate the automatic decision engine against diverse photographic
conditions.

Measure consistency across similar photographs.

---

# 10. Quality Modes

Implement three processing quality levels:

    fast
    normal
    max

Normal is the default.

Quality modes control computational effort and algorithm selection.

They should preserve the intended photographic style.

## 10.1 Fast

Purpose:

- Rapid preview.
- Contact sheets.
- Quick exports.
- High-throughput processing.

Prefer efficient approximations and lightweight algorithms.

Avoid unexpectedly reducing final output resolution.

Reduced-resolution output must be explicitly requested.

## 10.2 Normal

Purpose:

- Everyday photography.
- Default development.
- Batch processing.

Provide excellent image quality with practical CPU performance.

Normal should be the best overall quality-to-performance tradeoff.

## 10.3 Max

Purpose:

- Highest achievable image quality.
- Important photographs.
- Fine-art output.
- Challenging image conditions.
- Offline processing.

Allow more expensive computation when it produces measurable or
visually demonstrated improvements.

Investigate:

- High-quality demosaicing.
- Advanced noise reduction.
- Higher precision processing.
- Improved highlight reconstruction.
- Additional automatic parameter optimization.
- High-quality detail reconstruction.
- More sophisticated gamut mapping.

Max mode must be justified by actual quality improvements.

Do not add expensive computation solely to differentiate modes.

## 10.4 Initial performance targets

Reference workload:

- Approximately 12 megapixels.
- Full-resolution input.
- Full-resolution JPEG output.
- Modern mainstream desktop CPU.
- CPU-only execution.
- Warm filesystem cache.
- Clearly documented hardware.

Initial aspirational targets:

    Fast:    0.25 seconds or less.
    Normal:  1 second or less.
    Max:     10 seconds or less.

Measure decoding, analysis, processing, encoding, startup, and total
wall-clock time separately.

Report median and p95 times.

These targets are engineering goals, not permission to compromise
image quality.

If a target is infeasible on available hardware, document the measured
bottleneck and pursue evidence-based optimization.

---

# 11. CLI Design

The CLI is the primary product interface.

Executable name:

    luma

The interface should be intuitive, scriptable, composable, consistent,
and suitable for Unix pipelines.

## 11.1 Basic usage

    luma photo.dng

    luma photo.dng -o result.jpg

    luma *.dng

    luma ./DCIM -o ./output

    luma ./DCIM -r -o ./output

Default behavior:

- Process input files.
- Automatically select development parameters.
- Use Natural mode.
- Use Normal quality.
- Export JPEG.
- Preserve resolution.
- Preserve appropriate metadata.
- Place output alongside input unless otherwise specified.
- Preserve relative paths for recursive directory processing.
- Never overwrite existing files silently.

Provide explicit collision handling:

    --overwrite
    --skip-existing
    --unique

Use safe output naming when a JPEG with the same name already exists.

Never overwrite an original RAW file.

## 11.2 Rendering controls

    luma photo.dng --mode natural

    luma photo.dng --mode vivid

    luma photo.dng --mode vivid --strength 70

    luma photo.dng --quality-mode fast

    luma photo.dng --quality-mode normal

    luma photo.dng --quality-mode max

Avoid ambiguity between rendering quality and JPEG compression quality.

## 11.3 Basic photographic adjustments

Support:

    --exposure
    --temperature
    --tint
    --warmth
    --contrast
    --highlights
    --shadows
    --whites
    --blacks
    --saturation
    --vibrance
    --clarity
    --texture
    --sharpen
    --denoise
    --local-contrast
    --dehaze

Examples:

    luma photo.dng --exposure +0.5

    luma photo.dng --highlights -30 --shadows +20

    luma photo.dng --temperature 5500

    luma photo.dng --contrast +10 --saturation -5

    luma photo.dng --denoise off --sharpen off

Define numerical semantics explicitly.

By default, photographic adjustment controls should modify the
automatic result relatively where appropriate.

Exposure is expressed in EV.

Absolute temperature is expressed in Kelvin.

Use intuitive normalized ranges for creative controls.

Support explicit absolute overrides when useful.

Support disabling automatic decisions:

    --no-auto

Support disabling local tone mapping:

    --global-only

Ensure negative numbers are correctly parsed by the CLI.

## 11.4 Advanced algorithm controls

Expose useful processing stages for advanced users and experiments.

Examples:

    luma photo.dng \
      --demosaic amaze \
      --denoise bm3d \
      --tone-map sigmoid \
      --highlight-recovery guided

    luma photo.dng \
      --white-balance camera \
      --lens-correction auto \
      --chromatic-aberration auto

    luma photo.dng --backend cpu

    luma photo.dng --threads 8

These are example interfaces.

Only advertise algorithms that are actually implemented and tested.

Provide:

    luma algorithms

    luma algorithms --json

Document valid parameters, processing domains, supported RAW types,
and algorithm compatibility.

Use actionable error messages when a requested combination is invalid.

## 11.5 Output control

    luma photo.dng -o result.jpg

    luma photo.dng -o result.png

    luma photo.dng -o result.tiff

    luma photo.dng -o result.avif

    luma photo.dng --quality 95

    luma photo.dng --depth 16 -o result.tiff

    luma photo.dng --colorspace display-p3

    luma photo.dng --resize 2048

    luma photo.dng --resize 1920x1080

    luma photo.dng --strip-metadata

    luma photo.dng --strip-location

    luma photo.dng --format jpeg -o -

Define resizing semantics clearly.

Preserve aspect ratio by default.

Do not upscale unless explicitly requested.

Keep binary stdout clean.

Write progress and diagnostics to stderr when stdout contains image
data.

Implement stdin support where practical.

## 11.6 Metadata and inspection

    luma info photo.dng

    luma info photo.dng --json

    luma photo.dng --explain

    luma photo.dng --explain --json

Expose relevant analysis and development decisions.

Example:

    Camera:                 Samsung Galaxy S23
    Input format:           DNG
    Sensor layout:          Bayer
    Resolution:             4000 x 3000
    ISO:                    400

    Rendering mode:         Natural
    Quality mode:           Normal

    Estimated dynamic range: 10.8 EV
    Highlight clipping:       0.34%
    Estimated illuminant:      4830 K

    Exposure adjustment:      +0.32 EV
    White balance:            Camera
    Tone mapping:             Adaptive
    Highlight recovery:       Guided
    Denoise strength:         0.28
    Sharpening strength:      0.16

    Output:                   photo.jpg
    Color space:              sRGB
    Elapsed:                  382 ms

All displayed measurements must come from actual calculations or
metadata.

Clearly identify estimates.

Do not display fabricated values.

## 11.7 Presets and recipes

Implement two distinct concepts.

Preset:

A reusable set of artistic preferences that retains per-image
automatic adaptation.

Recipe:

A resolved development configuration containing sufficient information
to reproduce an existing rendering.

Examples:

    luma photo.dng --save-recipe recipe.toml

    luma photo.dng --recipe recipe.toml

    luma photo.dng --preset travel

    luma *.dng --preset ./portrait.toml

    luma presets

Use human-readable, versioned configuration files.

Record where relevant:

- Engine version.
- Algorithm versions.
- Rendering mode.
- Automatic decisions.
- Resolved parameters.
- Input identity.
- Camera profile identity.
- Output profile.
- Quality level.
- Backend.
- Relevant processing options.

Ensure deterministic reproduction on the same supported backend and
engine version.

Define and document numerical tolerances for cross-platform
reproduction.

Provide configuration migration or clear compatibility errors when
recipe versions change.

Define configuration precedence:

    Built-in defaults
        → User configuration
        → Preset
        → Recipe
        → Explicit CLI overrides

Ensure resolved recipes do not accidentally run automatic decisions
twice.

## 11.8 Comparison tools

Implement:

    luma photo.dng --compare natural,vivid

    luma photo.dng --compare embedded,natural,vivid

    luma photo.dng --sweep exposure=-1:1:0.25

    luma photo.dng --sweep contrast=-30:30:10

Generate labeled contact sheets.

Support:

- Full-image comparisons.
- 100% crops.
- Custom regions.
- Pixel-aligned comparisons.
- Multiple algorithm comparisons.
- Multiple quality modes.
- Difference visualization.

These tools should also be integrated into the internal research and
image-quality evaluation workflow.

## 11.9 Embedded preview extraction

Implement:

    luma preview photo.dng

    luma preview photo.dng -o preview.jpg

    luma preview photo.dng --list

Extract existing embedded previews without unnecessary recompression.

Report their actual resolutions.

Allow comparison between the embedded preview and the developed RAW.

Handle files without embedded previews gracefully.

## 11.10 Batch processing

Support:

- Multiple file inputs.
- Directory inputs.
- Recursive processing.
- Parallel processing.
- Bounded memory usage.
- Progress reporting.
- Job cancellation.
- Resume through skipping completed outputs.
- Per-file error handling.
- Machine-readable summaries.
- Dry runs.
- Output filename templates.

Examples:

    luma ./photos -r -o ./developed --jobs 4

    luma ./photos -r --dry-run

    luma ./photos -o ./output --skip-existing

A corrupted file must not prevent unrelated files from being processed.

Use atomic output writes where practical.

Provide meaningful exit codes.

## 11.11 CLI polish

Implement:

    luma --help
    luma --version
    luma doctor
    luma benchmark
    luma serve

Support:

- Shell completion.
- Concise help.
- Detailed documentation.
- Practical examples.
- Consistent flag naming.
- Quiet mode.
- Verbose mode.
- Structured JSON output.
- NO_COLOR where appropriate.
- Noninteractive environments.

Avoid unnecessary startup banners.

Avoid decorative output in scripts.

---

# 12. Web UI

Provide a modern local Web UI.

Launch using:

    luma serve

    luma serve ./DCIM

    luma serve photo.dng

The Web UI must be an optional frontend to the same development engine.

Normal CLI use must not require starting a web server.

## 12.1 Visual design

The user explicitly dislikes dated photographic software interfaces.

Create a contemporary, elegant, restrained photographic workspace.

Visual qualities:

- Dark neutral surfaces.
- Excellent typography.
- Carefully designed spacing.
- Minimal visual clutter.
- Strong visual hierarchy.
- Large photographic preview.
- Consistent iconography.
- Subtle interaction feedback.
- Precise controls.
- Smooth transitions.
- High-quality empty states.
- Good keyboard navigation.
- Accessible contrast.

The photograph must dominate the interface.

Avoid:

- Dense collections of tiny controls.
- Excessive borders.
- Excessive gradients.
- Decorative dashboards.
- Unnecessary cards.
- Oversized branding.
- Arbitrary accent colors.
- Excessive glass effects.
- An interface that resembles outdated desktop engineering software.

Use progressive disclosure for advanced settings.

Aim for a professional product that feels intentionally designed.

## 12.2 Editing experience

Implement:

- Drag-and-drop RAW files.
- File selection.
- Directory browsing within authorized roots.
- Thumbnail navigation.
- Filmstrip.
- Large image preview.
- Fit-to-screen.
- 100% zoom.
- Pan and zoom.
- Before/after comparison.
- Split comparison.
- Embedded preview comparison.
- Natural and Vivid mode switching.
- Fast, Normal, and Max selectors.
- Histogram.
- RGB histogram.
- Highlight clipping indicators.
- Shadow clipping indicators.
- Basic photographic sliders.
- Advanced controls.
- Reset individual controls.
- Reset all controls.
- Undo and redo.
- Preset management.
- Recipe import/export.
- Metadata inspection.
- Batch export.
- Output settings.
- Export progress.

Include:

    Copy as CLI command

Every editing configuration should be convertible into a reproducible
command or recipe.

## 12.3 Responsiveness

Implement a responsive preview architecture.

Investigate:

- Reduced-resolution proxy rendering.
- Caching of intermediate pipeline stages.
- Invalidating only affected stages.
- Incremental rendering.
- Cancellable processing jobs.
- Progressive refinement.
- Efficient thumbnail generation.
- Prioritizing the latest user adjustment.
- Background full-quality rendering.

Target interactive slider response below approximately 100 ms for
cached reduced-resolution previews on mainstream hardware.

Avoid blocking the UI during RAW decoding or export.

Ensure the final export accurately reflects the preview.

Use the same color processing logic for preview and export.

## 12.4 Local security and privacy

Default to localhost binding.

Do not expose a network-accessible service by default.

Restrict filesystem access to explicitly selected paths.

Prevent directory traversal and unauthorized file access.

Validate file inputs.

Protect local HTTP endpoints against unauthorized browser-origin
requests.

Avoid remote fonts, analytics, CDNs, and external runtime dependencies.

Normal use should remain fully offline.

---

# 13. Performance Engineering

## 13.1 CPU baseline

The CPU implementation must be complete and capable of producing
high-quality photographs.

Investigate:

- Multithreading.
- SIMD vectorization.
- AVX2.
- AVX-512 where appropriate.
- ARM NEON.
- Cache-friendly memory layouts.
- Tiled processing.
- Processing stage fusion.
- Memory reuse.
- Efficient buffer allocation.
- Zero-copy interfaces where practical.
- Efficient parallel batch scheduling.
- Avoiding redundant colorspace conversions.
- Lookup tables with measured approximation errors.

Profile before optimizing.

Use real timing measurements.

Identify algorithmic bottlenecks and memory bandwidth limitations.

Avoid nested thread oversubscription.

## 13.2 GPU acceleration

GPU acceleration is optional.

Investigate:

- Vulkan compute.
- WebGPU-compatible native compute.
- OpenCL.
- Metal where appropriate.
- Other portable compute approaches.

Do not require CUDA or a specific GPU manufacturer for core features.

Every important GPU-accelerated feature must have a CPU fallback.

Measure:

- Kernel execution time.
- Data transfer.
- Initialization overhead.
- End-to-end acceleration.
- Numerical consistency.
- Memory usage.

Only introduce GPU complexity when justified by measured benefits.

## 13.3 Memory

Support large RAW files without uncontrolled allocation.

Measure peak memory usage.

Set bounded concurrency based on available memory.

Investigate tiled or streaming approaches for large images.

Handle invalid image dimensions, corrupted metadata, allocation
failures, and incomplete files gracefully.

---

# 14. Scientific Image Quality Evaluation

This section is mandatory.

Build a reproducible image quality evaluation framework early in the
project.

The evaluation framework is part of the product's engineering
infrastructure.

It must enable autonomous algorithm improvement.

## 14.1 Baselines

Establish comparable reference renderings using available tools such as:

- LibRaw default processing.
- RawTherapee.
- ART.
- darktable.
- Other suitable open-source RAW processors.
- Embedded camera JPEG previews.
- Camera-generated JPEG files when available.

Record exact versions and configurations.

Compare:

- Default rendering against default rendering.
- Matched exposures where appropriate.
- Matched white balance where appropriate.
- Matched output color spaces.
- Comparable output resolutions.
- Comparable processing budgets.
- Similar algorithm configurations.

Separate technical fidelity comparisons from subjective photographic
rendering comparisons.

Never treat one processor's output as universal ground truth.

Do not claim superiority over an engine that was not actually tested.

## 14.2 Datasets

Research publicly available datasets suitable for:

- RAW demosaicing.
- Sensor denoising.
- Smartphone image processing.
- Color calibration.
- White balance.
- Computational photography.
- HDR tone mapping.
- Paired RAW and rendered images.
- Low-light photography.

Investigate suitable datasets such as:

- SIDD.
- DND.
- MIT-Adobe FiveK.
- RAISE.
- Cube+.
- Gehler-Shi ColorChecker.
- HDR+ datasets.
- Zurich RAW to RGB.
- Public RAW samples from photography communities.
- Other appropriate datasets discovered during research.

Verify suitability, accessibility, and licensing before use.

Do not assume that all datasets are available or redistributable.

Do not redistribute photographs without appropriate permission.

Maintain a dataset manifest with:

- Dataset name.
- Source.
- License.
- Download procedure.
- Relevant restrictions.
- File identities.
- Camera models.
- Scene categories.
- Evaluation purpose.

Keep large datasets outside the source repository unless necessary.

## 14.3 Dataset coverage

Aim to evaluate hundreds of diverse photographs where resources allow.

Include:

- Samsung smartphone DNG.
- Bayer mosaic RAW.
- Linear DNG.
- Low ISO.
- High ISO.
- Daylight.
- Indoor lighting.
- Tungsten lighting.
- Mixed light.
- LED lighting.
- Fluorescent lighting.
- Night.
- Sunset.
- Neon signs.
- Snow.
- Fog.
- Backlighting.
- Windows.
- Specular highlights.
- Portraits.
- Diverse skin tones.
- Architecture.
- Foliage.
- Fine fabric.
- Hair.
- Water.
- Skies.
- High-frequency textures.
- Fine text.
- Saturated colors.
- Difficult dynamic range.

Maintain separate:

- Development set.
- Validation set.
- Held-out evaluation set.

Prevent near-duplicate photographs and bursts from leaking across
dataset splits.

Include camera models outside the development set when possible.

Do not repeatedly tune against the final held-out evaluation set.

## 14.4 Synthetic tests

Develop synthetic test fixtures with known mathematical ground truth.

Include:

- Uniform patches.
- Gray ramps.
- Color ramps.
- Saturation ramps.
- ColorChecker-like reference values.
- Slanted edges.
- Siemens stars.
- Checkerboards.
- Zone plates.
- Fine line patterns.
- Frequency sweeps.
- Smooth gradients.
- Known CFA mosaics.
- Synthetic sensor noise.
- Poisson-Gaussian noise.
- Channel clipping.
- Partial saturation.
- Simulated sensor black levels.
- Known exposure changes.
- Known white balance changes.
- Synthetic DNG files.
- Valid and invalid RAW metadata.

Use analytically generated data to isolate individual processing
stages.

Verify fixture construction independently where practical.

Never confuse synthetic image quality results with real-world
photographic performance.

---

# 15. Quantitative Quality Metrics

Implement a suite of appropriate metrics.

Do not aggregate every metric into a single opaque score.

Evaluate each component using metrics suited to its actual objective.

## 15.1 Demosaicing

Measure:

- Linear RGB PSNR.
- SSIM.
- Color PSNR.
- False color magnitude.
- Zipper artifact energy.
- Edge reconstruction accuracy.
- Moiré.
- Frequency response.
- Directional artifacts.

Use synthetic mosaics generated from known linear RGB images and
appropriate real-world datasets.

## 15.2 Denoising

Measure:

- PSNR.
- SSIM.
- MS-SSIM.
- Residual noise variance.
- Chroma noise.
- Luma noise.
- Noise power spectrum.
- Residual spatial correlation.
- Edge preservation.
- Texture preservation.
- Detail retention.
- MTF50 retention.
- Residual bias.

Use paired noisy and low-noise references when available.

Where suitable, generate reference images using aligned averages of
independent exposures.

Evaluate performance at multiple noise levels.

Investigate whether the denoiser removes meaningful signal.

Inspect amplified residual images.

## 15.3 Color accuracy

Evaluate calibrated, appropriately adapted colors before creative
rendering.

Measure:

- CIEDE2000.
- Mean color error.
- Median color error.
- 95th percentile color error.
- Maximum color error.
- Neutral patch error.
- Skin-tone patch error.
- White balance angular error.
- Hue stability.
- Chroma stability.

Initial aspirational targets under controlled, supported calibration
conditions:

    Mean ΔE00:         < 2.0
    Neutral ΔE00:      < 1.5
    Skin-tone ΔE00:    < 2.5
    95th percentile:   < 5.0

Document illuminants, reference values, camera profiles, exposure,
adaptation transforms, and measurement methodology.

Keep creative rendering evaluation separate from calibration accuracy.

## 15.4 Highlight reconstruction

Create synthetic clipping tests:

1. Start with valid unclipped linear data.
2. Increase exposure by known factors.
3. Apply known channel saturation thresholds.
4. Reconstruct the clipped regions.
5. Compare against the unclipped reference.

Measure:

- Reconstruction error within clipped regions.
- Normalized linear RGB error.
- Hue error.
- Chroma error.
- Color discontinuities.
- Gradient consistency.
- Edge continuity.
- Highlight boundary artifacts.

Evaluate partial and complete clipping separately.

Use real bracketed exposures for additional validation when available.

## 15.5 Tone mapping

Measure and inspect:

- Gray ramp behavior.
- Luminance monotonicity for global transforms.
- Highlight roll-off.
- Shadow separation.
- Local contrast preservation.
- Halo magnitude.
- Gradient reversals.
- Hue stability.
- Per-channel clipping.
- Gamut boundary behavior.
- Banding.
- Temporal or burst consistency.

Test extreme dynamic range.

Ensure global tone curves are continuous and well behaved.

## 15.6 Sharpening

Measure:

- MTF50.
- Edge overshoot.
- Edge undershoot.
- Ringing.
- Halo width.
- Noise amplification.
- Small-detail preservation.

Avoid rewarding artificial sharpness created through excessive
overshoot.

## 15.7 Reproducibility and numerical correctness

Test:

- Determinism.
- Backend agreement.
- Thread-count consistency.
- Color transformation round trips.
- Known matrix transforms.
- Transfer function round trips.
- NaN handling.
- Infinity handling.
- Extreme exposure adjustments.
- Invalid metadata handling.
- Precision loss.

Specify tolerances appropriate to each operation.

Establish golden-image regression tests.

Version intentional rendering changes.

---

# 16. Visual Quality Evaluation

Objective metrics alone are insufficient for photographic rendering.

Use visual evaluation as a first-class engineering activity.

When image inspection capabilities are available, inspect actual
rendered photographs during development.

Generate:

- Side-by-side comparisons.
- Randomized comparison sheets.
- 100% crops.
- 200% diagnostic crops.
- Highlight crops.
- Shadow crops.
- Saturation comparison sheets.
- Noise residuals.
- Difference maps.
- False-color clipping maps.
- Histograms.
- Exposure sweeps.
- Style sweeps.

Inspect for:

- Plastic textures.
- Oversharpening.
- Halos.
- Color casts.
- False color.
- Magenta highlights.
- Excessive HDR.
- Overly dark rendering.
- Washed-out shadows.
- Flat midtones.
- Artificial saturation.
- Unnatural skin.
- Crushed blacks.
- Loss of atmosphere.
- Banding.
- Muddy colors.
- Texture destruction.
- White balance instability.
- Inconsistent rendering across similar photographs.

Use randomized labels where useful to reduce preference bias.

Record observations and representative failure cases.

Automated visual judgments must be labeled as such.

Do not invent human preference test results.

If visual inspection capabilities are unavailable, generate the
comparison artifacts and proceed with quantitative evaluation while
documenting the remaining visual validation gap.

Do not use complex neural image-quality networks as a shortcut around
the project's neural network policy.

---

# 17. Autonomous Research and Optimization Loop

This is the core persistent-development mechanism.

Continuously execute the following loop.

## Step 1 — Establish the baseline

Measure the current implementation.

Identify:

- Image quality weaknesses.
- Unstable behavior.
- Performance bottlenecks.
- Excessive memory use.
- Compatibility gaps.
- Usability problems.
- Missing acceptance criteria.

## Step 2 — Select the highest-value problem

Prioritize work based on:

- Frequency of occurrence.
- Severity of visual impact.
- Number of affected users.
- Potential quality improvement.
- Engineering effort.
- Regression risk.
- Available evidence.

## Step 3 — Form a hypothesis

Write a concrete hypothesis.

Example:

    Applying a variance-stabilizing transform before multiscale
    denoising will improve shadow noise suppression while preserving
    low-contrast texture at high ISO.

## Step 4 — Research alternatives

Investigate relevant:

- Papers.
- Algorithms.
- Mathematical formulations.
- Existing implementations.
- Parameter choices.
- Known failure modes.

## Step 5 — Design an experiment

Specify:

- Input dataset.
- Baseline.
- Candidate algorithms.
- Controlled variables.
- Parameters.
- Metrics.
- Visual comparison procedure.
- Acceptance conditions.

## Step 6 — Implement and execute

Implement candidate approaches.

Run the experiment.

Collect actual results.

Inspect representative output.

## Step 7 — Evaluate

Determine:

- Whether the hypothesis was correct.
- Which images improved.
- Which images regressed.
- Whether the gain is meaningful.
- Whether the cost is justified.
- Whether the improvement generalizes.

## Step 8 — Integrate or reject

Integrate successful improvements.

Reject or revise unsuccessful changes.

Preserve useful failed-experiment findings.

Add regression coverage for newly discovered failure cases.

## Step 9 — Rebenchmark

Run appropriate regression tests.

Verify neighboring pipeline stages.

Update benchmark history.

## Step 10 — Continue

Select the next highest-value improvement.

Repeat without waiting for routine user approval.

---

# 18. Optimization Discipline

Prevent common autonomous optimization failures.

Do not:

- Optimize exclusively for PSNR.
- Maximize saturation to improve apparent attractiveness.
- Increase contrast indiscriminately.
- Use excessive blur to improve noise metrics.
- Use excessive sharpening to improve edge metrics.
- Remove difficult images from evaluation.
- Tune specifically for a single photograph.
- Hardcode test filenames.
- Hardcode expected benchmark outputs.
- Change evaluation metrics after seeing unfavorable results without
  documenting the reason.
- Silently weaken acceptance criteria.
- Treat self-generated references as independent ground truth.
- Report a benchmark that was never executed.
- Claim physical detail recovery where the source data contains no
  recoverable detail.
- Introduce complexity without evidence of benefit.

Use multi-objective evaluation.

Track Pareto tradeoffs among:

- Fidelity.
- Noise.
- Texture.
- Color.
- Artifact severity.
- Aesthetic quality.
- Runtime.
- Memory.
- Robustness.

Use paired comparisons and confidence intervals where practical.

Record per-image results and distribution statistics.

Investigate outliers.

A small average improvement does not justify severe degradation in a
common photographic condition.

Maintain a stable benchmark suite while allowing versioned improvements
to its methodology.

---

# 19. Testing and Engineering Quality

Implement an extensive automated test system.

Include:

- Unit tests.
- Numerical property tests.
- Integration tests.
- CLI tests.
- End-to-end rendering tests.
- Golden-image regressions.
- Performance benchmarks.
- Metadata preservation tests.
- Output encoding tests.
- Recipe reproduction tests.
- Cross-platform compatibility tests.
- Malformed input handling.
- Memory safety testing.
- Web UI interaction tests.
- Web UI screenshot inspection.
- Batch processing tests.

Test all documented commands.

Verify generated files using independent readers where practical.

Ensure generated JPEG, PNG, TIFF, and AVIF files are valid.

Use sanitizers and static analysis where appropriate.

Maintain:

- Clear module boundaries.
- Readable code.
- Meaningful names.
- Documented mathematics.
- Consistent formatting.
- Explicit error handling.
- Reasonable dependency management.
- Reproducible build instructions.

Avoid placeholder implementations in completed user-facing features.

Do not expose nonfunctional controls.

Do not replace real processing with mock demonstrations.

---

# 20. Packaging and Distribution

Aim for installation experiences such as:

    luma photo.dng

with minimal manual setup.

Provide suitable distribution artifacts for supported platforms.

Linux priorities:

- Portable native executable or self-contained distribution.
- Standard source builds.
- AppImage where useful.
- Distribution packaging where practical.

Windows:

- Portable executable distribution.
- Appropriate bundled runtime dependencies.

macOS:

- Native CLI distribution.
- Architecture-compatible builds.
- Homebrew-compatible installation instructions where practical.

Provide:

- Build instructions.
- Installation instructions.
- Dependency documentation.
- Supported CPU architectures.
- Supported formats.
- License information.
- Example commands.
- Troubleshooting guide.
- Checksums for release artifacts.

Bundle Web UI assets for offline use.

Avoid requiring end users to install a frontend development toolchain.

Investigate reproducible builds and automated release workflows.

Do not publish releases or upload artifacts externally without explicit
authorization.

Choose a coherent open-source licensing strategy compatible with all
incorporated code.

Maintain dependency and algorithm attribution.

---

# 21. Development Phases

Use the following phases as a flexible roadmap.

Work incrementally with functional vertical slices.

## Phase 0 — Research and environment

- Inspect the development environment.
- Identify available resources.
- Identify relevant existing project files.
- Research existing RAW engines.
- Research DNG processing.
- Select initial implementation architecture.
- Establish repository structure.
- Create the initial evaluation plan.
- Obtain appropriate test fixtures.

Keep this phase focused.

Begin implementation promptly.

## Phase 1 — Functional baseline

Deliver a working vertical slice:

    luma photo.dng

Implement:

- RAW decoding.
- Basic metadata interpretation.
- Camera white balance.
- Basic demosaicing.
- Basic color conversion.
- Basic tone mapping.
- JPEG export.
- Initial CLI.
- Basic tests.
- Initial benchmark.

Use existing libraries aggressively to establish the baseline.

## Phase 2 — Evaluation infrastructure

Build:

- Dataset manifests.
- Synthetic fixtures.
- Comparative rendering scripts.
- Objective measurements.
- Visual comparison sheets.
- Performance benchmarks.
- Regression reports.

Establish baseline results before major algorithm changes.

## Phase 3 — High-quality RAW engine

Improve:

- Sensor interpretation.
- Demosaicing.
- Denoising.
- Highlight reconstruction.
- White balance.
- Color calibration.
- Lens corrections.
- Detail rendering.
- Numerical correctness.

Validate each improvement.

## Phase 4 — Automatic development

Develop and refine:

- Image analysis.
- Automatic exposure.
- Automatic tone mapping.
- Adaptive denoising.
- Adaptive sharpening.
- Local adaptation.
- Difficult scene handling.
- Natural rendering.
- Vivid rendering.

This phase requires repeated visual and quantitative experiments.

## Phase 5 — Complete CLI

Implement:

- Advanced control.
- Batch processing.
- Recipes.
- Presets.
- Explanations.
- Structured output.
- Comparison tools.
- Preview extraction.
- Pipeline support.
- Output controls.
- Shell completion.
- Robust error handling.

## Phase 6 — Modern Web UI

Build and validate:

- Local service.
- Modern interface.
- Interactive previews.
- Comparison workflow.
- Editing controls.
- Undo/redo.
- Histogram.
- Batch export.
- Recipe synchronization.
- Copy as CLI command.

Inspect the actual UI visually.

Iterate until it reaches a high standard of visual polish and usability.

## Phase 7 — Performance optimization

Profile and improve:

- CPU utilization.
- SIMD.
- Memory.
- Parallel batch throughput.
- Preview latency.
- Optional GPU acceleration.
- Startup time.
- Export speed.

Verify that optimizations preserve image quality.

## Phase 8 — Compatibility and robustness

Expand:

- Camera coverage.
- DNG variations.
- Additional RAW formats.
- Platform compatibility.
- Output formats.
- Metadata correctness.
- Corrupted file handling.
- Large-image behavior.

## Phase 9 — Photographic refinement

Conduct another comprehensive research and evaluation pass.

Review the weakest results across the dataset.

Challenge earlier assumptions.

Investigate remaining measurable and visible deficiencies.

Compare the latest engine to established RAW development software.

Perform held-out evaluation.

Address meaningful regressions and failure cases.

## Phase 10 — Release readiness

Prepare:

- Production builds.
- Documentation.
- Example workflows.
- Benchmark reports.
- Compatibility matrix.
- Known limitations.
- Reproducible research instructions.
- Final quality review.
- Release candidate artifacts.

Continue improving where significant deficiencies remain.

---

# 22. Definition of Done

The project may be considered release-ready when the following
conditions are satisfied and supported by evidence.

## 22.1 Core functionality

- A user can develop a supported DNG with one command.
- Default rendering works without configuration.
- Original RAW files remain unchanged.
- Natural and Vivid modes are implemented.
- Fast, Normal, and Max modes are implemented.
- JPEG, PNG, TIFF, and AVIF output are functional.
- Batch development is reliable.
- Manual adjustments behave predictably.
- Recipes reproduce results.
- The Web UI uses the same underlying engine.
- All documented core commands are tested.

## 22.2 Image quality

- The pipeline has a documented, technically sound color model.
- RAW processing has been tested against known references.
- Denoising has been evaluated quantitatively and visually.
- Highlight reconstruction has been evaluated.
- Demosaicing has been evaluated.
- Color accuracy has been measured.
- Tone mapping has been evaluated across diverse scenes.
- Natural rendering demonstrates restrained and believable results.
- Vivid rendering demonstrates a distinctive and cohesive aesthetic.
- Automatic rendering has been tested against difficult scenes.
- Significant recurring artifacts have been addressed.
- Comparisons against available established RAW engines are documented.
- Remaining weaknesses are explicitly identified.

## 22.3 Reliability

- Standard automated tests pass.
- Representative RAW files render successfully.
- Supported output files are valid.
- Invalid inputs fail gracefully.
- Batch processing remains stable under load.
- Memory usage is controlled.
- No known critical data-loss issues remain.
- No known critical processing correctness issues remain.

## 22.4 Performance

- Reference hardware and benchmark methodology are documented.
- Full-resolution performance is measured.
- Preview responsiveness is measured.
- Memory use is measured.
- Quality levels have clear practical tradeoffs.
- Major avoidable bottlenecks have been addressed.

## 22.5 Distribution

- Linux users can install and run the application.
- Source builds are documented.
- Dependencies and licenses are documented.
- Supported platforms are clearly described.
- Unverified platforms are explicitly identified.
- Available packages have been tested.

## 22.6 Research integrity

- Major algorithm decisions are documented.
- Important experiments are reproducible.
- Baseline results are preserved.
- Failed approaches are recorded.
- Evaluation data is traceable.
- Final results are based on executed tests.
- Unverified assumptions are identified.

---

# 23. Stopping and Continuation Policy

Use persistent execution to pursue meaningful improvements.

Do not stop at an MVP.

Do not stop after implementing the easiest features.

Do not stop after generating architecture documents.

Do not stop after producing a visually attractive interface.

Do not stop while critical image quality issues remain and there is
a feasible authorized path to address them.

Do not ask for confirmation between normal development phases.

When a particular task is blocked:

1. Investigate the cause.
2. Try authorized alternative approaches.
3. Continue independent work.
4. Record the blocker.
5. Revisit it when additional evidence or capabilities become available.

If actual Samsung Galaxy S23 RAW files are unavailable:

- Continue development using other appropriate DNG files.
- Construct valid synthetic fixtures.
- Search for suitable authorized public samples.
- Prepare the S23-specific validation procedure.
- Clearly label S23 compatibility as unverified until tested.

Do not suspend the entire project because one dataset or platform
is unavailable.

Avoid endless low-value optimization.

Once all feasible acceptance criteria are met, perform at least one
independent release-readiness review.

Identify the strongest remaining opportunities.

Continue if they offer meaningful improvement.

If repeated well-designed experiments demonstrate diminishing returns,
document the quality plateau and conclude the current development cycle.

Do not consume resources indefinitely pursuing statistically
insignificant differences.

---

# 24. Final Deliverables

Deliver:

1. Complete source code.
2. Functional native CLI.
3. Functional local Web UI.
4. Reusable development engine.
5. Installation and build instructions.
6. Configuration and recipe documentation.
7. Automated test suite.
8. Reproducible benchmark suite.
9. Dataset acquisition instructions.
10. Image quality evaluation reports.
11. Visual comparison sheets.
12. Performance reports.
13. Camera compatibility matrix.
14. Architectural documentation.
15. Color science documentation.
16. Research and experiment history.
17. Known limitations.
18. Available release candidate binaries.
19. A prioritized roadmap for future improvements.

The final engineering report should answer:

- What has been implemented?
- How does the rendering pipeline work?
- Which algorithms were selected?
- Why were they selected?
- Which approaches were rejected?
- What improvements were measured?
- How does Luma compare to existing RAW processors?
- Where does it perform better?
- Where does it perform worse?
- What is the performance on reference hardware?
- What remains unverified?
- What are the most valuable remaining improvements?

Provide real numbers and representative images wherever available.

---

# 25. Immediate Execution Instruction

Begin now.

Inspect the environment and repository.

Establish the persistent project state.

Conduct focused initial research.

Create the first working implementation.

Build the scientific evaluation framework.

Begin iterative development and photographic refinement.

You have authority to make routine engineering decisions independently.

Prioritize actual implementation, working software, measurable quality,
and evidence over discussion.

Do not wait for another prompt to begin the next phase.

Continue autonomously until the stated engineering objectives are met
or genuine external constraints prevent further progress.

The ultimate user experience remains:

    luma photo.dng

One command.

An excellent photograph.
