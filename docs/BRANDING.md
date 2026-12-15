# Liquid Amber

The supplied 1254 × 1254 sRGB PNG in `branding/OpenRustDiveLogo.png` is the opaque master. Keep it unchanged. The 1024 px PNG is a source for future app packaging. No desktop build or native icon bundle is available.

Use the whole square for exports. Preserve the five holes, pointed teeth, cursor, highlights and baked background. Downsample directly from the master. The README uses the 192 px PNG. The navigation uses the 96 px PNG and the hero uses responsive WebP at 384, 768 and 1152 px. Browser assets live in `site/`. Inspect the ICO at 16, 32 and 48 px after any export. Fine details naturally soften at 16 px. A true vector edition would require separate artwork and review.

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
