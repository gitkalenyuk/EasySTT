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
      assert.equal(await page.locator("[data-download]").count(),2);
      for(const a of await page.locator("[data-download]").all()){
        assert.equal(await a.getAttribute("href"),"https://github.com/gitkalenyuk/EasySTT/releases/latest/download/EasySTT.exe");
      }
      for(const width of [1440,1280,1024,891,800,700,600,390,360,320]){
        await page.setViewportSize({width,height:width>700?940:860});
        await page.evaluate(()=>document.fonts.ready);
        const bad=await page.evaluate(()=>{
          const issues=[];
          if(document.body.getBoundingClientRect().width>innerWidth+1)issues.push("body");
          for(const node of document.querySelectorAll("h1 span,h1 em,button,.primary,.brand,.meta,.gh,summary,.intro>p,.demo-info>p,.how")){
            const bounds=node.getBoundingClientRect();
            if(!bounds.width)continue;
            if(bounds.x < -1 || bounds.right>innerWidth+1 || node.scrollWidth>node.clientWidth+3 && node.clientWidth)issues.push(node.textContent.trim().slice(0,30));
            if(!node.textContent.trim() || node.textContent.includes("undefined"))issues.push("translation");
          }
          return issues
        });
        if(bad.length)errors.push([lang,width,bad]);
        if([1440,390,891].includes(width)){
          await page.evaluate(()=>{window.scrollTo({top:0,behavior:"instant"});document.querySelector("#shot").loading="eager"});
          await page.locator("#shot").evaluate(img=>img.decode());
          await page.screenshot({path:path.join(out,lang+"-"+width+".png"),fullPage:true,animations:"disabled"});
          await page.screenshot({path:path.join(out,"hero-"+lang+"-"+width+".png"),animations:"disabled"});
        }
      }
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
      await page.click("#simulate");
      assert.equal(await page.locator(".example.recording").count(),0);
      await page.locator("summary").first().click();
      assert.equal(await page.locator("details[open]").count(),1);
      await page.locator("summary").first().click();
    }
    await page.selectOption("#lang","uk");
    await page.click("#simulate");
    await page.waitForFunction(()=>document.getElementById("typed").textContent.startsWith("Домовилися"),null,{timeout:10000});
    assert.deepEqual(errors,[]);
    console.log("OK — 30 layout/language combinations, 12 screenshots, 3 styles, start, stop, result, FAQ and download URLs.");
  }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
