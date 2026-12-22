# Liquid Amber

## Two official variants

- **App Icon** — [Original 1254 × 1254 PNG](../branding/OpenRustDiveLogo.png). Keep the frosted white and peach rounded square and the entire emblem. Use this opaque master and its [1024 px export](../branding/app-icon-1024.png) for future macOS, Windows and Linux packaging. Native bundles are not included.
- **Framed Brand Logo** — [1254 × 1254 RGBA PNG](../branding/OpenRustDiveLogo-transparent.png). Only the area outside the rounded square is transparent. Keep the frosted white frame, peach glass, all five holes, gear teeth, central cursor, gradients and highlights. The emblem stays inside its frame in every use.

## Web and GitHub exports

Downsample the full framed RGBA master for navigation and footer (96 px PNG), hero (384, 768 and 1152 px WebP) and browser icons. Preserve the native contour and alpha without a white matte or additional CSS clipping.

The GitHub README uses [light](../branding/readme-light.png) and [dark](../branding/readme-dark.png) covers. Export the website title, tagline and framed cover together on a transparent canvas. Keep controls and live status badges outside the image so links work on GitHub. Refresh both covers when the site artwork changes.

Browser assets live in `site/`. Check the transparent ICO at 16, 32 and 48 px on light and dark backgrounds. Fine details naturally soften at 16 px. The social card places the framed logo on the page background. A true vector edition would require separate artwork and review.

Samples from the supplied image include #FEA63C, #F55D22, #FED58C, #3C3235 and #FBFCFE. Use darker text on light surfaces for contrast. The original teaser uses Manrope Latin under the [SIL Open Font License](../site/OFL.txt).

## Identity and clearance

OpenRustDive is independent. The toothed ring with five holes resembles the Rust mark even with a different cursor and finish. The [Rust trademark policy](https://rustfoundation.org/policy/rust-trademark-policy/) permits descriptive repository naming and requires written permission to incorporate Rust marks in another trademark. Confirm the artwork's provenance, redistribution terms and any attribution obligations with the creator. Seek guidance from contact@rustfoundation.org before commercial branding or registration. No trademark clearance or independent license for the logo is asserted here. The code license is MIT OR Apache-2.0.

## Website maintenance

Serve the static directory under its project prefix from the repository root on macOS or Linux.

```sh
preview=$(mktemp -d)
ln -s "$PWD/site" "$preview/openrustdive"
python3 -m http.server 8391 --bind 127.0.0.1 --directory "$preview"
```

Visit http://127.0.0.1:8391/openrustdive/ and stop with Ctrl+C. Run `python3 scripts/check_site.py` and `node --check site/theme.js` before pushing. Only the browser checks on pull requests use a temporary Playwright installation. The static site has no package installation or build step.

Keep the roadmap aligned with [the project roadmap](ROADMAP.md). Add verified recordings with captions in #demo, measured results with methodology in #benchmarks and dated article links in #blog. Update the sitemap when adding pages. The project-level robots.txt cannot set host-wide crawler rules. Leave the personal site's root configuration alone.

Pages uploads only `site/` after a relevant push to main. Before a future repository transfer, update the canonical URL, Open Graph URLs, sitemap, robots file and validation URL, then recheck Pages settings.

The launch page and privacy policy use Source Serif 4 ([OFL](../site/source-serif-4-license.txt)),
Figtree ([OFL](../site/figtree-license.txt)) and JetBrains Mono ([OFL](../site/jetbrains-mono-license.txt)).
The hand-drawn diagram uses Architects Daughter ([OFL](../site/architects-daughter-license.txt)) and was
generated with [Rough.js](https://github.com/rough-stuff/rough) ([MIT](../site/roughjs-license.txt)). The earlier film retains Manrope.
Gemini, OpenAI, Grok and OpenCode symbols are distributed as static SVGs from
[Lobe Icons](https://github.com/lobehub/lobe-icons), @lobehub/icons-static-svg 1.107.0
([MIT](../site/lobe-icons-license.txt)). Trademarks belong to their respective
owners. Display them only as identifiers for prospective integrations.
