// Test-only Playwright is installed in the runner's temporary directory.
const assert = require("node:assert/strict");
const { chromium, firefox } = require("playwright-core");
const { spawn } = require("node:child_process");
const { cpSync, mkdtempSync } = require("node:fs");
const { join } = require("node:path");
const { tmpdir } = require("node:os");

async function check() {
    const root = mkdtempSync(join(tmpdir(), "openrustdive-"));
    cpSync("site", join(root, "openrustdive"), { recursive: true });
    const server = spawn("python", [
        "-m",
        "http.server",
        "8391",
        "--bind",
        "127.0.0.1",
        "--directory",
        root,
    ]);
    const base = "http://127.0.0.1:8391/openrustdive/";
    let browser;
    try {
        browser =
            process.argv[2] === "firefox"
                ? await firefox.launch()
                : await chromium.launch({ channel: "msedge" });
        for (const width of [390, 1280]) {
            for (const colorScheme of ["light", "dark"]) {
                const page = await browser.newPage({ viewport: { width, height: 844 }, colorScheme });
                await page.goto(base);
                await page.evaluate(() => document.fonts.ready);
                assert.equal(await page.title(), "OpenRustDive — Speak. See. Act.");
                await page.evaluate(async () => {
                    const manifest = await fetch(
                        document.querySelector('link[rel="manifest"]').href,
                    ).then((r) => r.json());
                    const icons = [
                        ...document.querySelectorAll('link[rel~="icon"],link[rel="apple-touch-icon"]'),
                    ].map((el) => el.href);
                    for (const src of icons.concat(manifest.icons.map((icon) => icon.src))) {
                        const img = new Image();
                        img.src = src;
                        await img.decode();
                    }
                    if (
                        document.documentElement.scrollWidth > innerWidth ||
                        [...document.images].some((i) => !i.naturalWidth)
                    )
                        throw Error("Layout overflow or broken image");
                });
                if (width === 390) {
                    await page.click("#menu");
                    await page.click("nav a");
                    assert.equal(page.url(), base + "#features");
                }
                await page.click("#theme");
                assert.equal(
                    await page.getAttribute("#theme", "aria-pressed"),
                    String(colorScheme === "light"),
                );
                await page.close();
                console.log(process.argv[2], width, colorScheme, "passed");
            }
        }
    } finally {
        server.kill();
        await browser?.close();
    }
}
check().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
