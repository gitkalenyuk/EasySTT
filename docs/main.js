"use strict";
const $ = id => document.getElementById(id);
const texts = [...document.querySelectorAll("[data-i]")];
const strings = {
  uk: {
    ...Object.fromEntries(texts.map(el => [el.dataset.i, el.textContent])),
    title: document.title, sample:"Домовилися, зустрінемося завтра о десятій.", empty:"Тут з’явиться текст", listening:"Слухаю…",
    processing:"Розпізнаю…", replay:"Повторити демо", stop:"Зупинити демо", styleLabel:"Вигляд індикатора",
    download:"Завантажити для", guide:"README.md", apple:"uk-ua"
  },
  en: {
    title:"EasySTT — local voice typing for Windows, macOS and Linux",skip:"Skip to content",navDemo:"How it works",navApp:"App",navFaq:"FAQ",
    line1:"You speak.",line2:"EasySTT types.",lead:"Hold your shortcut and speak. Text appears at the cursor as you talk or when you finish. Your audio stays on your computer.",
    download:"Download for",try:"Watch the demo",free:"Free",dictation:"Dictation",example:"Example",space:"Space",demoHeading:"From voice to text",
    demoLead:"Choose an indicator and try both modes. Watch the words appear as you speak or see the whole phrase at the end.",
    live:"Type as I speak",qLive:"How can I see words as I speak?",
    aLive:"In Recording & text, choose a typing option and turn on Type as I speak. Words appear in short groups with a small delay. Select a language manually for a faster start. Esc stops dictation and leaves the words already typed in the field.",
    pulse:"Pulse",ribbon:"Ribbon",orbit:"Orbit",play:"Run the demo",hint:"The demo doesn’t use your microphone.",
    settings:"Make it yours",first:"Always in the tray",firstTxt:"Set it up once. After that, all you need is a shortcut.",
    second:"Dictation languages",secondTxt:"Pick a language or let TinyASR identify one for each recording.",
    third:"Recording & text",thirdTxt:"Type as you speak or after recording. Keep a copy on your clipboard if you like.",
    fourth:"Privacy",fourthTxt:"Audio is never saved. Text history is off by default.",
    faq:"Questions, answered",question:"Ask on GitHub",q1:"How do I get started?",
    a1:"Open the app and choose your languages. Download the models and test your microphone in the setup wizard. Place the cursor in a text field, hold Ctrl + Shift + Space, speak and release.",
    q2:"Do I need internet access?",a2:"Only to download the app and models. The shared English, Ukrainian, and Russian pack with its helpers is about 40 MB. Recognition runs locally on your CPU.",
    q3:"Which languages are supported?",a3:"The interface is available in English, Ukrainian, and Russian. Dictate in over 70 languages. Automatic mode chooses one language per recording from your list. For short phrases, try selecting it manually.",
    q4:"What if the text doesn’t appear?",a4:"Leave the cursor in the same field until recognition finishes. Some editors and apps running as administrator may reject simulated input. Choose Copy only and paste manually in those apps.",
    q5:"What permissions do I need on my Mac?",a5:"Allow microphone access for dictation. For direct typing, give EasySTT Accessibility access in System Settings → Privacy & Security. You can also choose Copy only.",appleHelp:"How macOS verifies apps",
    q7:"How do I set up Linux?",a7:"Install the DEB package on Ubuntu. On Wayland, allow Global Shortcuts through the portal or bind a system shortcut to easystt --toggle. Direct typing requires AT-SPI support in the editor. If there is no tray, minimize the window.",
    q6:"How do I verify the download?",a6:"Compare your file’s SHA-256 checksum with the matching filename in SHA256SUMS.txt on GitHub. Source and build instructions are in the repository.",
    getApp:"Download EasySTT",getFile:"Download",allBuilds:"All platforms",installGuide:"Installation guide",guide:"README.en.md",apple:"en-us",
    winHint:"Open the single portable file. No installation required. The executable is unsigned.",
    macHint:"Drag to Applications. This build is not notarized by Apple, so macOS may block it.",
    linuxHint:"X11 recommended. Wayland shortcuts and typing depend on your desktop and editor.",
    powered:"Recognition by",sample:"Sounds good. See you tomorrow at ten.",empty:"Your words will appear here",listening:"Listening…",processing:"Transcribing…",replay:"Replay demo",stop:"Stop demo",styleLabel:"Indicator style"
  },
  ru: {
    title:"EasySTT — голосовой ввод для Windows, macOS и Linux",skip:"К содержанию",navDemo:"Как это работает",navApp:"Программа",navFaq:"Вопросы",
    line1:"Вы говорите.",line2:"EasySTT печатает.",lead:"Зажмите клавиши и говорите. Текст появится у курсора во время диктовки или после записи. Звук остаётся на вашем компьютере.",
    download:"Скачать для",try:"Посмотреть демо",free:"Бесплатно",dictation:"Диктовка",example:"Пример",space:"Пробел",demoHeading:"От голоса к тексту",
    demoLead:"Выберите индикатор и сравните два режима ввода. Текст может появляться постепенно или целой фразой.",
    live:"Вводить во время диктовки",qLive:"Как видеть слова, пока я говорю?",
    aLive:"В разделе «Запись и текст» выберите режим вставки и включите «Вводить во время диктовки». Слова появятся короткими фрагментами с небольшой задержкой. Для быстрого старта выберите язык вручную. Esc остановит запись и оставит уже введённые слова в поле.",
    pulse:"Пульс",ribbon:"Волна",orbit:"Орбита",play:"Запустить демо",hint:"Демо работает без доступа к микрофону.",
    settings:"Настройте под себя",first:"Под рукой в трее",firstTxt:"Настройте один раз. Дальше достаточно нажать горячие клавиши.",
    second:"Языки диктовки",secondTxt:"Выбирайте вручную или позвольте TinyASR определять язык каждой записи.",
    third:"Запись и текст",thirdTxt:"Ввод во время диктовки или после неё. Копирование в буфер по желанию.",
    fourth:"Приватность",fourthTxt:"Аудио не сохраняется. История текста по умолчанию отключена.",
    faq:"Частые вопросы",question:"Задать вопрос на GitHub",q1:"Как начать?",
    a1:"Откройте программу, выберите языки и скачайте модели. Проверьте микрофон в мастере настройки. Поставьте курсор в поле, зажмите Ctrl + Shift + Пробел и говорите. Отпустите клавиши для ввода текста.",
    q2:"Нужен ли интернет?",a2:"Только для скачивания программы и моделей. Общий пакет для украинского, английского и русского с дополнительными файлами занимает около 40 МБ. Распознавание выполняется локально на процессоре.",
    q3:"Какие языки поддерживаются?",a3:"Интерфейс доступен на украинском, английском и русском. Диктовать можно более чем на 70 языках. Автовыбор определяет один язык за запись из отмеченных вами. Для коротких фраз выберите язык вручную.",
    q4:"Что делать, если текст не вставился?",a4:"Оставьте курсор в том же поле до конца обработки. Приложения с повышенными правами и некоторые редакторы могут блокировать ввод. Выберите «Только копировать» и вставляйте текст вручную.",
    q5:"Какие разрешения нужны на Mac?",a5:"Дайте доступ к микрофону для диктовки. Для автоматического ввода откройте «Системные настройки» → «Конфиденциальность и безопасность» → «Универсальный доступ» и разрешите доступ EasySTT. Можно выбрать «Только копировать».",appleHelp:"Как macOS проверяет приложения",
    q7:"Как настроить Linux?",a7:"На Ubuntu установите пакет DEB. В Wayland нужен портал Global Shortcuts. Если он недоступен, задайте системное сочетание клавиш для команды easystt --toggle. Прямой ввод требует поддержки AT-SPI в редакторе. Если трея нет, сверните окно.",
    q6:"Как проверить загруженный файл?",a6:"Сравните контрольную сумму своего файла со значением для того же имени в SHA256SUMS.txt на GitHub. Исходный код и инструкция по сборке есть в репозитории.",
    getApp:"Скачать EasySTT",getFile:"Скачать",allBuilds:"Все платформы",installGuide:"Инструкция по установке",guide:"README.ru.md",apple:"ru-ru",
    winHint:"Один файл. Откройте без установки. Нет подписи издателя.",
    macHint:"Перетащите в «Программы». Без нотариального заверения Apple, поэтому macOS может заблокировать запуск.",
    linuxHint:"Рекомендуем X11. В Wayland поддержка горячих клавиш и ввода зависит от окружения.",
    powered:"Распознавание от",sample:"Договорились, встретимся завтра в десять.",empty:"Здесь появится текст",listening:"Слушаю…",processing:"Распознаю…",replay:"Повторить демо",stop:"Остановить демо",styleLabel:"Стиль индикатора"
  }
};
let lang = "uk", style=0, started=null, frame=0, sampleState="empty";
const reduced=matchMedia("(prefers-reduced-motion: reduce)");
const features=[...document.querySelectorAll("[data-shot]")];
function shot(active){
  for(const item of features)item.setAttribute("aria-pressed",String(item===active));
  $("shot").src="assets/"+lang+"-"+active.dataset.shot+".png";
  $("shot").alt="EasySTT · "+active.querySelector("strong").textContent;
  $("which").textContent="0"+(features.indexOf(active)+1)+" / 04";
}
function sample(state){
  sampleState=state;
  $("typed").textContent=strings[lang][state];
  $("typed").style.color=state==="sample"?"var(--ink)":"#6c718b";
  $("simulate").querySelector("span").textContent=strings[lang][started!=null?"stop":state==="sample"?"replay":"play"];
  document.querySelector(".example").classList.toggle("recording",state==="listening");
}
function showWords(elapsed) {
  if ($("live").getAttribute("aria-checked") !== "true" || elapsed < .85) return;
  const words = strings[lang].sample.split(" ");
  const n = Math.min(words.length - 1, 1 + Math.floor((elapsed - .85) * (words.length - 1) / 2.7));
  const part = words.slice(0, n).join(" ");
  if ($("typed").textContent !== part) $("typed").textContent = part;
  $("typed").style.color = "var(--ink)";
}
function platform(){
  const os=navigator.userAgentData?.platform || navigator.platform;
  if(/Android|iPhone|iPad|iPod|CrOS/i.test(navigator.userAgent) || navigator.userAgentData?.mobile) return "";
  if(/^Mac/i.test(os)) return navigator.maxTouchPoints>1?"":"macos";
  if(/^Win/i.test(os)) return "windows";
  if(/^Linux/i.test(os) && /x86_64|amd64/i.test(navigator.platform+" "+navigator.userAgent))return "linux";
  return "";
}
function updateDownload(){
  const current=platform(), button=$("get"), pkg=document.querySelector('[data-package="'+current+'"]');
  $("guide").href="https://github.com/gitkalenyuk/EasySTT/blob/main/"+strings[lang].guide;
  $("apple").href="https://support.apple.com/"+strings[lang].apple+"/102445";
  if(!pkg){
    button.href="#download";
    button.querySelector("use").setAttribute("href","#down");
    $("file-type").textContent="GPL-3.0+";
    return;
  }
  button.href=pkg.href;
  button.querySelector("use").setAttribute("href","#"+current);
  const os=pkg.closest("article").querySelector("h3").textContent;
  button.querySelector("span").textContent=strings[lang].download+" "+os;
  $("file-type").textContent=pkg.dataset.kind+" · "+(current==="macos"?"Universal":"x64");
}
function setLanguage(code){
  lang=Object.hasOwn(strings,code)?code:"uk";$("lang").value=lang;
  document.documentElement.lang=lang;document.title=strings[lang].title;
  for(const node of texts)node.textContent=strings[lang][node.dataset.i];
  updateDownload();
  document.querySelector(".styles").setAttribute("aria-label",strings[lang].styleLabel);
  document.querySelector('meta[name="description"]').content=strings[lang].lead;
  shot(features.find(item=>item.getAttribute("aria-pressed")==="true"));sample(sampleState);
}
$("lang").addEventListener("change",()=>{
  setLanguage($("lang").value);
  const url=new URL(location.href);url.searchParams.set("lang",lang);
  history.replaceState(null,"",url);
});
features.forEach(item=>item.addEventListener("click",()=>shot(item)));
setLanguage(new URL(location.href).searchParams.get("lang") || "uk");

const ns="http://www.w3.org/2000/svg";
for(let k=0;k<23;k++){
  const path=document.createElementNS(ns,"path");
  let d="";
  for(let i=0;i<=200;i++){
    const u=i/200, z=k/22, a=Math.sin(u*Math.PI)**.65;
    const value=(Math.sin(u*11+z*2.9)*.69+Math.cos(u*17-z*2.1)*.39)*a;
    d+=(i?" L":"M")+(u*860).toFixed(2)+" "+(228+value*(76+40*z)).toFixed(2);
  }
  path.setAttribute("d",d);path.setAttribute("fill","none");path.setAttribute("stroke","#7d5bea");
  path.setAttribute("stroke-opacity",.11+k*.004);path.setAttribute("stroke-width","1.1");$("threads").append(path);
}

const tau=Math.PI*2;
function draw(canvas,type,time,phase,seconds){
  const c=canvas.getContext("2d");c.setTransform(1,0,0,1,0,0);c.clearRect(0,0,canvas.width,canvas.height);
  c.translate(canvas.width/2,canvas.height/2);c.scale(2,2);
  const light=type===1,round=type===2;
  const ink=light?"#302262":"#fcfbff";
  function dot(x,y,r,color){c.fillStyle=color;c.beginPath();c.arc(x,y,r,0,tau);c.fill()}
  function line(a,b,x,y,width,color){c.strokeStyle=color;c.lineCap="round";c.lineWidth=width;c.beginPath();c.moveTo(a,b);c.lineTo(x,y);c.stroke()}
  c.beginPath();if(round)c.arc(0,0,24,0,tau);else c.roundRect(-112,-23,224,46,23);
  if(canvas===$("wave")){c.shadowColor="#2924553b";c.shadowBlur=22;c.shadowOffsetY=9}
  c.fillStyle=light?"#fff":"#1c1d30";c.fill();c.shadowColor="transparent";
  c.strokeStyle=light?"#b69aff":"#43445a";c.lineWidth=1;c.stroke();
  if(phase==="processing"){
    for(let i=0;i<10;i++){let a=tau*i/10+time*5;dot(9*Math.cos(a),9*Math.sin(a),1.6,"rgba(150,120,255,"+(.15+i*.08)+")")}
    return;
  }
  if(phase==="sample"){
    const col=light?"#098264":"#6decc3";line(-9,0,-3,6,3,col);line(-3,6,10,-7,3,col);return;
  }
  if(round||light){
    const x=round?0:-90;
    c.lineWidth=1.8;c.strokeStyle=ink;c.beginPath();c.roundRect(x-3.1,-8.2,6.2,10.3,3.1);c.stroke();
    c.beginPath();c.arc(x,-1,6.2,0,Math.PI);c.stroke();line(x,5.2,x,8,1.8,ink);line(x-3.4,8,x+3.4,8,1.8,ink);
  }
  if(round){
    dot(12,-12,2.7,"#ff4a43");
    for(let i=0;i<52;i++){
      const a=i/52*tau, u=a-time*1.6;
      const r=29+(1+Math.sin(3*u)+.7*Math.cos(5*u+time))*3.6;
      line(Math.cos(a)*26.7,Math.sin(a)*26.7,Math.cos(a)*r,Math.sin(a)*r,1.75,"hsl(256 93% "+(75+Math.sin(u)*10)+"%)");
    }
    return;
  }
  c.fillStyle=ink;c.textAlign="center";c.textBaseline="middle";c.font='bold 12px Consolas, monospace';c.fillText("00:0"+Math.floor(seconds%10),78,.6);
  if(!light){
    dot(-92,0,4.2,"#ff5149");
    for(let i=0;i<33;i++){
      const u=i/32,edge=Math.sin(Math.PI*u)**.7;
      const pulse=.47+.22*Math.sin(16*u-time*4)+.17*Math.sin(28*u-time*8)+.14*Math.sin(51*u+time*4);
      const h=.21+edge*(2+12*pulse),x=-72+121*u;
      line(x,-h,x,h,2.05,"hsl(262 90% "+(58+edge*(10+pulse*18))+"%)");
    }
  }else{
    for(let i=0;i<14;i++){
      const z=i/13;c.lineWidth=.54;c.strokeStyle="hsla("+(268-z*42)+",95%,66%,.7)";c.beginPath();
      for(let j=0;j<=96;j++){
        const f=j/96,dy=Math.sin(Math.PI*f)**.85*13*(Math.sin(f*Math.PI*3.1+time*3.9+z*2.8)*.52+Math.cos(f*tau*1.25-time*2.4)*(z-.5)*1.23);
        if(!j)c.moveTo(-73,dy);else c.lineTo(-73+f*122,dy);
      }c.stroke()
    }
  }
}
function refresh(){
  cancelAnimationFrame(frame);
  const elapsed=started===null?0:(performance.now()-started)/1000;
  if(started!==null){
    const step=elapsed<3.6?"listening":elapsed<4.2?"processing":"sample";
    if(step==="sample")started=null;
    if(step!==sampleState)sample(step);
    if(step!=="sample")showWords(elapsed);
  }
  draw($("wave"),style,reduced.matches?1.8:elapsed+1,sampleState,elapsed);
  if(started!==null)frame=requestAnimationFrame(refresh);
}
draw($("topwave"),0,2.1,"live",4);
refresh();
document.querySelectorAll("[data-style]").forEach(b=>b.addEventListener("click",()=>{
  style=Number(b.dataset.style);
  for(const button of b.parentNode.children)button.setAttribute("aria-pressed",String(button===b));
  if(started===null)sample("empty");
  refresh();
}));
$("live").addEventListener("click",()=>{
  const button = $("live");
  button.setAttribute("aria-checked", String(button.getAttribute("aria-checked") !== "true"));
  if (started !== null) started = performance.now();
  sample(started === null ? "empty" : "listening");
  refresh();
});
$("simulate").addEventListener("click",()=>{
  if(started!==null){started=null;sample("empty")}else{started=performance.now();sample("listening")}
  refresh();
});
