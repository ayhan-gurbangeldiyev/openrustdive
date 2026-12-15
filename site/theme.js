const preference = matchMedia("(prefers-color-scheme: dark)");
let choice;
try {
    choice = localStorage.getItem("openrustdive-theme");
} catch {}

function applyTheme() {
    const dark = choice ? choice === "dark" : preference.matches;
    document.documentElement.classList.toggle("dark", dark);
    document.querySelector('[name="theme-color"]').content = dark ? "#131417" : "#ffffff";
    document.querySelector("#theme")?.setAttribute("aria-pressed", String(dark));
}
applyTheme();
preference.addEventListener("change", applyTheme);
document.addEventListener("DOMContentLoaded", () => {
    applyTheme();
    document.querySelector("#theme").onclick = () => {
        choice = document.documentElement.classList.contains("dark") ? "light" : "dark";
        try {
            localStorage.setItem("openrustdive-theme", choice);
        } catch {}
        applyTheme();
    };
    const menu = document.querySelector("#menu");
    const links = document.querySelector("#links");
    function expand(open) {
        menu.setAttribute("aria-expanded", String(open));
        links.classList.toggle("open", open);
    }
    menu.onclick = () => {
        const open = !links.classList.contains("open");
        expand(open);
        if (open) links.querySelector("a").focus();
    };
    links.onclick = () => expand(false);
    document.addEventListener("keydown", (event) => {
        if (event.key === "Escape" && links.classList.contains("open")) {
            expand(false);
            menu.focus();
        }
    });
});

document.addEventListener("DOMContentLoaded", () => {
    const share = document.getElementById("share");
    if (!share) return;
    share.hidden = false;
    const feedback = document.getElementById("feedback");
    const url = document.querySelector("link[rel=canonical]").href;
    share.onclick = async () => {
        if (navigator.share) {
            try {
                await navigator.share({ title: document.title, url });
                return;
            } catch (error) {
                if (error.name === "AbortError") return;
            }
        }
        try {
            await navigator.clipboard.writeText(url);
            feedback.textContent = "Link copied";
        } catch {
            feedback.textContent = url;
        }
    };
    const entries = Array.from(document.querySelectorAll("aside a"));
    function updateSection() {
        const current =
            entries
                .filter((a) => document.querySelector(a.hash).getBoundingClientRect().top <= 110)
                .pop() || entries[0];
        entries.forEach((a) => {
            if (a === current) a.setAttribute("aria-current", "location");
            else a.removeAttribute("aria-current");
        });
    }
    updateSection();
    window.addEventListener("scroll", updateSection, { passive: true });
});
