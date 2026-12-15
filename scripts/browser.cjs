// Test-only Playwright is installed in the runner's temporary directory.
const assert = require("node:assert/strict");
const { chromium, firefox } = require("playwright-core");
const { createServer } = require("node:http");
const { once } = require("node:events");
const { readFile } = require("node:fs/promises");
const { extname } = require("node:path");

async function check() {
    const types = {
        ".html": "text/html; charset=utf-8",
        ".css": "text/css",
        ".js": "text/javascript",
        ".webmanifest": "application/manifest+json",
        ".woff2": "font/woff2",
        ".webp": "image/webp",
        ".svg": "image/svg+xml",
        ".png": "image/png",
        ".ico": "image/x-icon",
    };
    const server = createServer(async (request, response) => {
        const match = /^\/openrustdive\/([a-z0-9.-]*)$/.exec(request.url);
        const name = match && (match[1] || "index.html");
        try {
            if (!name || !types[extname(name)]) throw Error("Unknown file");
            const data = await readFile("site/" + name);
            response.writeHead(200, { "Content-Type": types[extname(name)] }).end(data);
        } catch {
            response.writeHead(404).end();
        }
    });
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const base = "http://127.0.0.1:" + server.address().port + "/openrustdive/";
    let browser;
    try {
        browser =
            process.argv[2] === "firefox"
                ? await firefox.launch()
                : await chromium.launch({ channel: process.argv[2] === "edge" ? "msedge" : "chrome" });
        for (const width of [390, 1280]) {
            for (const colorScheme of ["light", "dark"]) {
                const page = await browser.newPage({ viewport: { width, height: 844 }, colorScheme });
                await page.goto(base);
                await page.evaluate(() => document.fonts.ready);
                assert.equal(await page.title(), "OpenRustDive — Speak. See. Act.");
                // Firefox schedules a lazy request asynchronously after intersection.
                const cover = page.locator(".cover img");
                await cover.scrollIntoViewIfNeeded();
                await page.waitForFunction(() => {
                    const image = document.querySelector(".cover img");
                    return image.complete && image.naturalWidth > 0;
                });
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
                    // Exercise below-fold artwork before checking intrinsic dimensions.
                    for (const image of document.images) {
                        await image.decode();
                    }
                    window.scrollTo({ top: 0, behavior: "instant" });
                    if (document.querySelectorAll(".provider img").length !== 4 ||
                        !document.querySelector(".hero + #download button:disabled"))
                        throw Error("Missing planned integrations or download status");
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
                await page.emulateMedia({ reducedMotion: "reduce" });
                for (const mode of ["api", "voice", "local"]) {
                    const button = page.locator('[aria-controls="' + mode + '-path"]');
                    await button.press("Enter");
                    assert.equal(await button.getAttribute("aria-pressed"), "true");
                    assert.equal(await page.locator(".paths > div:visible").count(), 1);
                    assert(await page.locator("#" + mode + "-path").isVisible());
                }
                assert.equal(await page.locator(".invitation").evaluate(
                    el => el.getAnimations({ subtree: true }).length), 0);
                await page.click("#theme");
                assert.equal(
                    await page.getAttribute("#theme", "aria-pressed"),
                    String(colorScheme === "light"),
                );
                await page.goto(base + "privacy.html");
                assert.equal(await page.title(), "Privacy policy — OpenRustDive");
                assert.equal(
                    await page.getAttribute("#theme", "aria-pressed"),
                    String(colorScheme === "light"),
                );
                assert.equal(await page.locator("h1").innerText(), "Privacy policy");
                assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
                await page.close();
                console.log(process.argv[2], width, colorScheme, "passed");
            }
        }
    } finally {
        server.close();
        await browser?.close();
    }
}
check().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
