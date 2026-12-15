# OpenRustDive concept film

Illustrated previews only. No device access, recorded desktops or live models.
The web stage in site/index.html uses motion.css and motion.js. The player loads
video on demand. The existing site/social.png is the static sharing poster.

| Seconds | Scene |
| --- | --- |
| 0–4 | Liquid Amber emblem reveal |
| 4–8 | Speak. Voice capsule and waveform |
| 8–14 | See. Act. Cursor and four illustrated windows |
| 14–20 | OpenRustDive and Apple Silicon macOS end card |

Use Chrome, Node 22 and FFmpeg with libx264 and libvpx. From the repository root:

```sh
tools=$(mktemp -d)
npm install --prefix "$tools" playwright@1.66.0 sharp@0.35.6
export NODE_PATH="$tools/node_modules"
node motion/render-teaser.cjs
```

timeline.js exposes seekFilm(seconds). film.css adapts the same stage for
600 frames at 30 fps. The exporter writes site/teaser.mp4, site/teaser.webm
and branding/teaser.webp. Intermediate stills go to target/motion.
Refresh the dated public GitHub totals manually with node motion/update-stats.cjs
using authenticated GitHub CLI. No visitor requests to the API are needed.

Original CSS, SVG, illustrations and animation follow the repository license.
Manrope uses the SIL Open Font License in site/OFL.txt. System fonts are not
redistributed. The GitHub mark links to GitHub and belongs to GitHub.
