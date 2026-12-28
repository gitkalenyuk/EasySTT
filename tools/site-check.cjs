// Optional developer-only test. Install Playwright separately or expose it via NODE_PATH.
// No browser UI or real profile; requests outside the local project are blocked.
const assert=require("node:assert/strict");
const path=require("node:path");
const fs=require("node:fs");
const {chromium}=require("playwright");
const root=path.join(__dirname,".."),out=path.join(root,"target","checks","site");
fs.mkdirSync(out,{recursive:true});
(async()=>{
  const browser=await chromium.launch({headless:true,...(process.env.EASYSTT_BROWSER?{executablePath:process.env.EASYSTT_BROWSER}:{})});
  const errors=[];
  try{
    const page=await browser.newPage({viewport:{width:1440,height:940},deviceScaleFactor:1});
    page.on("pageerror",err=>errors.push(err.message));
    page.on("requestfailed",req=>errors.push("Failed "+req.url().split("/").at(-1)));
    const url="https://easystt.test/EasySTT/";
    await page.route("**/*",route=>{
      const request=route.request().url();
      if(!request.startsWith(url))return route.abort();
      const relative=request.slice(url.length).split("?")[0] || "index.html";
      if(relative.includes("..") || !/^[\w.\/-]+$/.test(relative))return route.abort();
      return route.fulfill({path:path.join(root,"docs",relative)});
    });
    await page.goto(url);
    await page.evaluate(()=>document.fonts.ready);
    for(const lang of ["uk","en","ru"]){
      await page.selectOption("#lang",lang);
      await page.locator("[data-shot=Home]").click();
      await page.evaluate(()=>document.fonts.ready);
      assert(await page.evaluate(()=>[...document.fonts].every(font=>font.status==="loaded")));
      assert.equal(await page.locator("html").getAttribute("lang"),lang);
      const base="https://github.com/gitkalenyuk/EasySTT/releases/latest/download/";
      const releases={windows:"EasySTT.exe",macos:"EasySTT-macOS-universal.dmg",linux:"EasySTT-linux-amd64.deb",archive:"EasySTT-linux-x86_64.tar.gz"};
      assert.equal(await page.locator("[data-package]").count(),4);
      for(const [system,file] of Object.entries(releases)){
        assert.equal(await page.locator('[data-package="'+system+'"]').getAttribute("href"),base+file);
      }
      assert.equal(await page.locator(".sums").getAttribute("href"),base+"SHA256SUMS.txt");
      assert.equal(await page.locator("#guide").getAttribute("href"),"https://github.com/gitkalenyuk/EasySTT/blob/main/README"+(lang==="uk"?"":"."+lang)+".md");
      for(const [os,ua,touch,expected] of [
        ["Android","Android Linux x86_64",1,""],["iPhone","iPhone",5,""],["MacIntel","Macintosh",5,""],
        ["Linux arm64","Linux arm64",0,""],["MacIntel","Macintosh",0,"macos"],["Linux x86_64","Linux x86_64",0,"linux"],["Win32","Windows",0,"windows"]
      ]){
        await page.evaluate(({os,ua,touch})=>{
          for(const [k,v] of Object.entries({platform:os,userAgent:ua,userAgentData:undefined,maxTouchPoints:touch})){
            Object.defineProperty(navigator,k,{value:v,configurable:true});
          }
          document.getElementById("lang").dispatchEvent(new Event("change"));
        },{os,ua,touch});
        assert.equal(await page.locator("#get").getAttribute("href"),expected?base+releases[expected]:"#download");
        assert.equal(await page.locator("#get use").getAttribute("href"),"#"+(expected||"down"));
      }
      for(const width of [1440,1280,1111,1024,946,891,800,700,600,590,390,360,320]){
        await page.setViewportSize({width,height:width>700?940:860});
        const os=width<=590?"Android":width<=891?"macOS":width<=1111?"Linux":"Windows";
        await page.evaluate(os=>{
          const props={userAgentData:{platform:os,mobile:os==="Android"},platform:os==="Linux"?"Linux x86_64":os,userAgent:os,maxTouchPoints:os==="Android"?5:0};
          for(const [k,v] of Object.entries(props))Object.defineProperty(navigator,k,{value:v,configurable:true});
          document.getElementById("lang").dispatchEvent(new Event("change"));
        },os);
        assert.equal(await page.locator("#get").getAttribute("href"),os==="Android"?"#download":base+releases[os.toLowerCase()]);
        await page.evaluate(()=>document.fonts.ready);
        const bad=await page.evaluate(()=>{
          const issues=[];
          if(document.body.getBoundingClientRect().width>innerWidth+1)issues.push("body");
          for(const node of document.querySelectorAll("h1 span,h1 em,button,.primary,.brand,.meta,.gh,summary,.intro>p,.demo-info>p,.how,.get,.formats,.build-head,.build-head h2,.platforms article,.verify,.archive,.platforms small,nav")){
            const bounds=node.getBoundingClientRect();
            if(!bounds.width)continue;
            if(bounds.x < -1 || bounds.right>innerWidth+1 || node.scrollWidth>node.clientWidth+3 && node.clientWidth)issues.push(node.textContent.trim().slice(0,30));
            if(!node.textContent.trim() || node.textContent.includes("undefined"))issues.push("translation");
          }
          for(const el of document.querySelectorAll("[data-i]")){
            if(!el.textContent || el.textContent.includes("undefined"))issues.push("untranslated "+el.dataset.i);
          }
          const cards=[...document.querySelectorAll(".get")].map(a=>a.getBoundingClientRect());
          if(innerWidth<=590 && cards.some(r=>Math.abs(r.x-cards[0].x)>1))issues.push("mobile download alignment");
          if(innerWidth>945 && cards.some(r=>Math.abs(r.y-cards[0].y)>3))issues.push("desktop download alignment");
          return issues
        });
        if(bad.length)errors.push([lang,width,bad]);
        if([1440,390,891].includes(width)){
          await page.evaluate(()=>{window.scrollTo({top:0,behavior:"instant"});document.querySelector("#shot").loading="eager"});
          await page.locator("#shot").evaluate(img=>img.decode());
          await page.screenshot({path:path.join(out,lang+"-"+width+".png"),fullPage:true,animations:"disabled"});
          await page.screenshot({path:path.join(out,"hero-"+lang+"-"+width+".png"),animations:"disabled"});
          await page.locator("#download").screenshot({path:path.join(out,"downloads-"+lang+"-"+width+".png"),animations:"disabled"});
        }
      }
      await page.click("#get");
      await page.waitForURL(/#download$/);
      await page.waitForFunction(()=>Math.abs(document.getElementById("download").getBoundingClientRect().top-42)<3,null,{timeout:5000});
      await page.setViewportSize({width:1060,height:780});
      for(const item of await page.locator("[data-shot]").all()){
        await item.click();
        await page.locator("#shot").evaluate(img=>img.decode());
        assert.equal(await item.getAttribute("aria-pressed"),"true");
      }
      for(const b of await page.locator("[data-style]").all()){
        await b.click();assert.equal(await b.getAttribute("aria-pressed"),"true");
      }
      await page.click("#simulate");
      assert(await page.locator(".example.recording").count());
      assert.equal(await page.locator("#live").getAttribute("aria-checked"), "true");
      const listening=await page.locator("#typed").textContent();
      await page.waitForFunction(s=>document.getElementById("typed").textContent!==s,listening);
      assert(await page.locator(".example.recording").count());
      const first=await page.locator("#typed").textContent();
      await page.waitForFunction(s=>document.getElementById("typed").textContent.length>s.length,first);
      assert((await page.locator("#typed").textContent()).startsWith(first));
      assert(await page.locator(".example.recording").count());
      if(lang==="uk")await page.locator("#demo").screenshot({path:path.join(out,"live-demo.png")});
      await page.click("#live");
      assert.equal(await page.locator("#live").getAttribute("aria-checked"), "false");
      await page.waitForTimeout(1400);
      assert.equal(await page.locator("#typed").textContent(), listening);
      await page.click("#simulate");
      assert.equal(await page.locator(".example.recording").count(),0);
      await page.click("#live");
      await page.locator("summary").first().click();
      assert.equal(await page.locator("details[open]").count(),1);
      await page.locator("summary").first().click();
    }
    await page.selectOption("#lang","uk");
    await page.click("#simulate");
    await page.waitForFunction(()=>document.getElementById("typed").textContent==="Домовилися, зустрінемося завтра о десятій.",null,{timeout:10000});
    assert.deepEqual(errors,[]);
    console.log("OK — 39 layout/language combinations, 12 app views, 3 styles, demo, FAQ, mobile anchor, download links and 21 platform/language checks.");
  }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
