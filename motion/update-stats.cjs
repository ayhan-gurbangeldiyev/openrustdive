// Run at editorial update time with GitHub CLI. No credentials enter the page.
const {execFileSync}=require('node:child_process'),fs=require('node:fs');
const repo='repos/ayhan-gurbangeldiyev/openrustdive';
const get=path=>JSON.parse(execFileSync('gh',['api',repo+path,'--paginate','--slurp'],{encoding:'utf8'}));
const [info]=get('');
const stats={stars:info.stargazers_count,forks:info.forks_count,downloads:get('/releases?per_page=100').flat().filter(r=>!r.draft).flatMap(r=>r.assets).reduce((n,a)=>n+a.download_count,0)};
let html=fs.readFileSync('site/index.html','utf8');
for(const [name,value] of Object.entries(stats)){
 const re=new RegExp('(data-stat="'+name+'">)\\s*[0-9,]+');
 if(!re.test(html)||!Number.isSafeInteger(value))throw Error(name);
 html=html.replace(re,(_,prefix)=>prefix+value.toLocaleString('en-US'));
}
fs.writeFileSync('site/index.html',html.replace(/(<time id="snapshot">)\s*[\d-]+/,(_,prefix)=>prefix+new Date().toISOString().slice(0,10)));
console.log(stats);
