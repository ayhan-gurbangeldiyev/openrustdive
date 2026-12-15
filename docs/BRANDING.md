# Liquid Amber

## Two official variants

- **App Icon** — [Original 1254 × 1254 PNG](../branding/OpenRustDiveLogo.png). Keep the frosted white and peach rounded square and the entire emblem. Use this opaque master and its [1024 px export](../branding/app-icon-1024.png) for future macOS, Windows and Linux packaging. Native bundles are not included.
- **Transparent Brand Logo** — [1254 × 1254 RGBA PNG](../branding/OpenRustDiveLogo-transparent.png). Only the area outside the toothed silhouette is masked. Preserve the original RGB values, interior peach glass, five recessed circular holes, pointed teeth, cursor, gradients and highlights. Do not knock out the inner glass or replace it with white.

## Web and GitHub exports

Use the transparent master for every web mark. The README uses the 512 px PNG, navigation and footer use the 96 px PNG and the hero uses responsive WebP at 384, 768 and 1152 px. Keep the full canvas for WebP. For square PNG and ICO exports, crop only empty padding to a 920 px square starting at (165, 139) before resizing. Do not apply a matte, rounded CSS mask or color filter.

Browser assets live in `site/`. Check the transparent ICO at 16, 32 and 48 px on light and dark backgrounds. Fine details naturally soften at 16 px. The social card places the transparent emblem on the page background. A true vector edition would require separate artwork and review.

Samples from the supplied image include #FEA63C, #F55D22, #FED58C, #3C3235 and #FBFCFE. Use darker text on light surfaces for contrast. The site bundles Manrope Latin under the [SIL Open Font License](../site/OFL.txt).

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
