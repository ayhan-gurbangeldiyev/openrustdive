const preference = matchMedia("(prefers-color-scheme: dark)");
let choice;
try {
    choice = localStorage.getItem("openrustdive-theme");
} catch {}

function applyTheme() {
    const dark = choice ? choice === "dark" : preference.matches;
    document.documentElement.classList.toggle("dark", dark);
    document.querySelector('[name="theme-color"]').content = dark ? "#131417" : "#fbfcfe";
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
