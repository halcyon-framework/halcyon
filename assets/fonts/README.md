# Bundled fonts

The font assets are grouped by collection in `IBMPlex/`, `Inter/`, `Noto/`, and `Onest/`.
Each collection retains its font files and license notice.

## Embedded IBM Plex faces

The unmodified upright TrueType faces come from the IBM Plex repository at
revision `63f350c122ddcf6d36be39d1a363bb623e45533a`.
[Upstream tree](https://github.com/IBM/plex/tree/63f350c122ddcf6d36be39d1a363bb623e45533a)

| File in `IBMPlex/` | Family | Weight | Git blob |
| --- | --- | ---: | --- |
| `IBMPlexSans-Regular.ttf` | IBM Plex Sans | 400 | `6ef8dd899da4c15af7bc42f58d8109e07d843a94` |
| `IBMPlexSans-Medium.ttf` | IBM Plex Sans | 500 | `d9c2edb7305d3ddfc948fe2967c162be2d7c8e7c` |
| `IBMPlexSans-SemiBold.ttf` | IBM Plex Sans | 600 | `691970511dddb58747bd244fbd92bb387a69847e` |
| `IBMPlexSans-Bold.ttf` | IBM Plex Sans | 700 | `bd0f922a7b615451015711c90a6c75da31fdb526` |
| `IBMPlexMono-Regular.ttf` | IBM Plex Mono | 400 | `4254c37f20ba57e829a3315fdc91cda4e63589f5` |

The original [SIL Open Font License 1.1 notice](IBMPlex/LICENSE.txt) is
Git blob `c35c4c618fab33da8695177b3a6cefe0810b7b28` upstream. The bundled
copy uses LF line endings and removes the single trailing space after
`embedded,` on line 21.

## Embedded Inter faces

Inter 4.1, version `4.001;git-9221beed3`, from the official
[Inter release](https://github.com/rsms/inter/releases/tag/v4.1).

`Inter/Inter-Bold.ttf`, `Inter/Inter-Italic.ttf`, and
`Inter/Inter-BoldItalic.ttf` are unmodified static faces from `extras/ttf/`
in `Inter-4.1.zip` (SHA-256
`9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`).
They complement the existing unchanged `Inter/InterVariable.ttf` Regular bootstrap.
The collection also retains `Inter/InterVariable-Italic.ttf`.
All Inter faces are covered by [SIL Open Font License 1.1](Inter/Inter-LICENSE.txt).

## Noto shaping fixtures

These unmodified static TrueType faces come from the official archived Noto
Fonts collection. The headless shaping example loads them from `Noto/`.
Each file retains its embedded copyright and SIL Open Font License 1.1 records.
The full license and project notice are in [Noto/Noto-LICENSE.txt](Noto/Noto-LICENSE.txt).
[Upstream LICENSE](https://raw.githubusercontent.com/notofonts/noto-fonts/main/LICENSE)

| Fixture and upstream source | Embedded family | Style | Version | Embedded copyright |
| --- | --- | --- | --- | --- |
| [NotoSansArabic-Regular.ttf](https://raw.githubusercontent.com/notofonts/noto-fonts/main/hinted/ttf/NotoSansArabic/NotoSansArabic-Regular.ttf) | Noto Sans Arabic | Regular | 2.009 | Copyright 2015-2021 Google LLC. All Rights Reserved. |
| [NotoSansHebrew-Regular.ttf](https://raw.githubusercontent.com/notofonts/noto-fonts/main/hinted/ttf/NotoSansHebrew/NotoSansHebrew-Regular.ttf) | Noto Sans Hebrew | Regular | 3.000 | Copyright 2019 Google Inc. All Rights Reserved. |
| [NotoSansDevanagari-Regular.ttf](https://raw.githubusercontent.com/notofonts/noto-fonts/main/hinted/ttf/NotoSansDevanagari/NotoSansDevanagari-Regular.ttf) | Noto Sans Devanagari | Regular | 2.002 | Copyright 2015-2022 Google Inc. All Rights Reserved. |
| [NotoSans-Regular.ttf](https://raw.githubusercontent.com/notofonts/noto-fonts/main/hinted/ttf/NotoSans/NotoSans-Regular.ttf) | Noto Sans | Regular | 2.008 | Copyright 2015-2021 Google LLC. All Rights Reserved. |

## Onest font collection

`Onest/` retains the supplied OTF, TTF, variable-font, and WOFF2 files in its
existing directory structure. Its copyright and SIL Open Font License 1.1
notice remain in [Onest/OFL.txt](Onest/OFL.txt).
