// Seekable 20-second timeline. All geometry uses the stage's own coordinates.
(() => {
 const q=s=>document.querySelector(s), stage=q(".showcase");
 document.body.replaceChildren();
 document.documentElement.classList.remove("dark");
 document.body.innerHTML='<main id="film"><div id="tag">OpenRustDive &nbsp; / &nbsp; Concept preview</div><div id="caption"></div><div id="card">OpenRustDive<p>Built in Rust. Designed for speed.</p><small>Open Source · Apple Silicon · macOS</small></div></main>';
 q("#film").prepend(stage);
 const clamp=x=>Math.max(0,Math.min(1,x)), ease=x=>clamp(x)**2*(3-2*clamp(x));
 const mix=(a,b,x)=>a+(b-a)*ease(x);
 const labels=[...stage.querySelectorAll('.states span')];
 const windows=[...stage.querySelectorAll(".glass")];
 const loops=stage.getAnimations({subtree:true});
 loops.forEach(a=>a.pause());
 window.seekFilm=t=>{
 const ramp=(a,b)=>ease((t-a)/(b-a)), during=(a,b,c,d)=>ramp(a,b)*(1-ramp(c,d));
 const move=(el,opacity,transform)=>{el.style.opacity=opacity;el.style.transform=transform};
 loops.forEach(a=>a.currentTime=t*1000);
 const reveal=ramp(0,1.5), small=ramp(3.15,4.35), end=ramp(13.65,15);
 move(q('.landscape'),1,'scale('+(1.06+.05*Math.cos(t*.5))+') translateX('+(3*Math.sin(t*.48))+'%)');
 move(q('.emblem'),reveal,'translateY('+(2-7.4*small+5.4*ramp(7.25,8.65)-10*end+6*(1-reveal)+.5*Math.sin(t*1.5))+'em) scale('+(1.55-.72*small+.12*end-.5*(1-reveal))+')');
 move(q('.capsule'),during(3.4,4.6,13.2,14.1),'translateY('+(-6+6*ramp(7.2,8.6)+3*(1-small))+'em) scale('+(1.7-.7*ramp(7.2,8.6))+')');
 labels.forEach((e,i)=>e.style.opacity=Number(i===(t<6?0:t<8?1:t<11?2:3)));
 windows.forEach((e,i)=>{
 const x=during(7.25+i*.13,8.6+i*.13,13+i*.08,14.4+i*.08);
 move(e,x,'translate('+((i<2?-9:9)*(1-x))+'em,'+(5*(1-x)+.55*Math.sin(t*1.7+i))+'em) scale('+(.83+.17*x)+')');
 });
 const points=[[8,52,15],[9.3,15,11],[10.55,27,21],[12,76,11],[13.25,72,23],[14.3,54,15]];
 const i=Math.max(1,points.findIndex(p=>p[0]>=t)),a=points[i-1],b=points[i],k=(t-a[0])/(b[0]-a[0]);
 move(q('.pointer'),during(7.95,8.6,13.4,14.1),'translate('+mix(a[1],b[1],k)+'em,'+(mix(a[2],b[2],k)-2.4*Math.sin(Math.PI*clamp(k)))+'em)');
 const cap=q('#caption');
 cap.textContent=t<7.7?'Speak.':t<10.6?'See.':'See. Act.';
 const visibility=during(3.8,4.55,7.14,7.65)+during(7.7,8.5,13.3,14);
 move(cap,visibility,'translateY('+(1-visibility)*.3+'em)');
 move(q('#card'),ramp(14.5,15.6),'translateY('+(1-ramp(14.5,15.6))*.3+'em)');
 q('#tag').style.opacity=1-ramp(14,15.3);
 };
})();
