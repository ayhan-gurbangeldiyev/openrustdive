// Run from the repository root with Playwright, Chrome and ffmpeg on PATH.
const {chromium}=require("playwright");
const {spawn,execFileSync}=require("node:child_process");
const {once}=require("node:events");
const {mkdirSync}=require("node:fs");
const {resolve}=require("node:path");
const {pathToFileURL}=require("node:url");
(async()=>{
 mkdirSync("target/motion",{recursive:true});
 const browser=await chromium.launch({channel:"chrome"});
 try{
 const page=await browser.newPage({viewport:{width:1440,height:810},colorScheme:"light",reducedMotion:"reduce"});
 await page.goto(pathToFileURL(resolve("site/index.html")).href);
 await page.addStyleTag({path:"motion/film.css"});
 await page.addScriptTag({path:"motion/timeline.js"});
 await page.evaluate(()=>document.fonts.ready);
 for (const t of [2,5,10,12,17]){
 await page.evaluate(t=>seekFilm(t),t);
 await page.screenshot({path:"target/motion/frame-"+t+".png"});
 }
 if(process.argv.includes("--proof"))return;
 const ff=spawn("ffmpeg",["-loglevel","error","-y","-f","image2pipe","-vcodec","mjpeg","-r","30","-i","-","-an","-pix_fmt","yuv420p","-c:v","libx264","-crf","16","-movflags","+faststart","site/teaser.mp4"],{stdio:["pipe","inherit","inherit"]});
 const done=once(ff,"exit");
 for(let frame=0;frame<600;frame++){
 await page.evaluate(t=>seekFilm(t),frame/30);
 const data=await page.screenshot({type:"jpeg",quality:96});
 if(!ff.stdin.write(data))await once(ff.stdin,"drain");
 if(frame%120===0)console.log("frame",frame);
 }
 ff.stdin.end();
 if((await done)[0]!==0)throw Error("MP4 export failed");
 const encode=args=>execFileSync("ffmpeg",["-loglevel","error","-y","-i","site/teaser.mp4",...args]);
 encode(["-vf","scale=1280:720","-c:v","libvpx-vp9","-row-mt","1","-threads","4","-b:v","0","-crf","31","-speed","4","site/teaser.webm"]);
 encode(["-filter_complex","fps=8,scale=600:-2:flags=lanczos,split[a][b];[a]palettegen=max_colors=160[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle","-loop","0","target/motion/teaser.gif"]);
 await require("sharp")("target/motion/teaser.gif",{animated:true,limitInputPixels:false}).webp({quality:74,effort:3,loop:1}).toFile("branding/teaser.webp");
 console.log("Ready");
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
