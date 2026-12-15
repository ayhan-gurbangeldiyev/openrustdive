const scene = document.querySelector(".showcase");
const reduce = matchMedia("(prefers-reduced-motion: reduce)");
const control = document.querySelector("#playback");
const film = document.querySelector("#theatre");
const video = film.querySelector("video");
let paused = reduce.matches, visible = false;
function sync(){
    scene.classList.toggle("running",visible && !paused && !document.hidden && !film.open);
    control.setAttribute("aria-label",paused?"Play animation":"Pause animation");
    control.querySelector("path").setAttribute("d",paused?"M5 3L17 10L5 17Z":"M5 3h3v14H5zm7 0h3v14h-3z");
}
control.hidden=false;
control.onclick=()=>{paused=!paused;sync()};
reduce.onchange=()=>{paused=reduce.matches;sync()};
document.addEventListener("visibilitychange",sync);
new IntersectionObserver(([entry])=>{visible=entry.isIntersecting;sync()}).observe(scene);
document.querySelector("#watch").onclick=e=>{
    e.preventDefault();
    film.showModal();sync();
    video.src=video.canPlayType('video/webm; codecs="vp9"')?"teaser.webm":"teaser.mp4";
    video.play().catch(()=>{});
};
document.querySelector("#close-film").onclick=()=>film.close();
film.onclose=()=>{video.pause();sync()};
const buttons = [...document.querySelectorAll(".choices button")];
const demo = document.querySelector(".model-demo");
const preview = new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting && !reduce.matches) {
        demo.classList.add("playing");
    } else {
        demo.classList.remove("playing");
    }
}, {threshold: 0.4});
preview.observe(demo);

function choose(selected){
 const mode = selected.getAttribute("aria-controls").split("-")[0];
 if (demo.dataset.mode !== mode && !reduce.matches) {
    const lens = demo.querySelector(".lens");
    lens.getAnimations().forEach(animation => animation.cancel());
    lens.animate([{transform: "translateY(5px) scale(.97)", opacity: .65},
                  {transform: "translateY(0) scale(1)", opacity: 1}],
                 {duration: 240, easing: "ease-out"});
 }
 demo.dataset.mode = mode;
 buttons.forEach(btn=>{
 const active=btn===selected;
 btn.setAttribute("aria-pressed",active);
 document.getElementById(btn.getAttribute("aria-controls")).hidden=!active;
 });
}
buttons.forEach(btn=>btn.onclick=()=>choose(btn));
choose(buttons[0]);document.querySelector("#models").classList.add("interactive");
const reveal=new IntersectionObserver(entries=>{
 for(const {target,isIntersecting} of entries){
 if(!isIntersecting)continue;
 target.querySelectorAll(".flow i").forEach(el=>el.style.setProperty("--run",el.offsetWidth+"px"));
 target.classList.add("seen");
 reveal.unobserve(target);
 }
});
document.querySelectorAll(".reveal,.story section").forEach(el=>reveal.observe(el));
