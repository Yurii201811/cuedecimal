"use strict";
const $ = id => document.getElementById(id);
const sample = {{sample}};
const workerSource = {{worker}};
const titles = { changed:"Value changed", unit_changed:"Unit changed", missing:"Missing from captions", extra:"Only in captions", match:"Values match" };
const pad = (n,len=2) => String(n).padStart(len,"0");
const stamp = ms => pad(Math.floor(ms/3600000))+":"+pad(Math.floor(ms/60000)%60)+":"+pad(Math.floor(ms/1000)%60)+"."+pad(ms%1000,3);
const brief = ms => {
  const rounded = Math.round(ms/1000)*1000;
  return rounded >= 3600000 ? stamp(rounded).slice(0,8) : stamp(rounded).slice(3,8);
};
const plural = (n,label) => n + " " + label + (n===1 ? "" : "s");
const text = (tag,content,cls) => {
  const el = document.createElement(tag);
  el.textContent = content;
  if (cls) el.className = cls;
  return el;
};
const icon = name => {
  const svg = document.createElementNS("http://www.w3.org/2000/svg","svg");
  const use = document.createElementNS(svg.namespaceURI,"use");
  svg.setAttribute("class","icon");
  svg.setAttribute("aria-hidden","true");
  use.setAttribute("href","#"+name);
  svg.append(use);
  return svg;
};
const isFlag = item => item.status!=="match";
const hasNotes = () => report?.items.some(row=> row.note || row.reviewed);
const player = $("recording");
let current, report, visible = [], index = 0, flagsOnly = true;
let worker, mediaUrl;

function fail(id,message) {
  $(id).textContent = message;
  $(id).hidden = !message;
}

function setChecking(busy) {
  const dialog=$("inputDialog");
  dialog.setAttribute("aria-busy",String(busy));
  for (const control of dialog.querySelectorAll("textarea, input, button:not([data-close])")) {
    control.disabled=busy;
  }
  $("compareButton").disabled=busy;
  $("runCheck").disabled=busy || reading.size>0;
  $("runCheck").firstChild.textContent=busy ? "Checking…" : "Compare numbers";
}

function engine(inputs,isExample=false) {
  const fromDialog = $("inputDialog").open;
  const problem = fromDialog ? "inputError":"globalError";
  stopWorker();
  fail(problem,"");
  if (!inputs.reference.trim() || !inputs.captions.trim()) {
    fail(problem,"Provide both a script and timed captions.");
    return;
  }
  setChecking(true);
  const url = URL.createObjectURL(new Blob([workerSource], {type:"text/javascript"}));
  try {
    const job = new Worker(url);
    worker = job;
    // A cancel can close the dialog just before its queued close event.
    const isCurrent = () => worker===job && (!fromDialog || $("inputDialog").open);
    job.onmessage = ({ data }) => {
      if (!isCurrent()) return;
      stopWorker();
      if (data.error) return fail(problem,data.error);
      closeMedia();
      fail("globalError","");
      current = {...inputs,isExample};
      report = data;
      for (const row of report.items) { row.reviewed=false; row.note=""; }
      $("sample").hidden = !isExample;
      $("workspace").hidden = false;
      $("sources").textContent = plural(report.cues,"cue")+" · "+report.matched+" matched · "+report.flagged+" flagged";
      $("mediaButton").disabled = $("exportButton").disabled = false;
      $("restoreButton").disabled=false;
      $("jsonHint").textContent=report.input_sha256
        ? "All values and notes for a later review · JSON"
        : "Report only · Restoring requires Web Crypto";
      flagsOnly = report.flagged>0;
      index = report.items.findIndex(r=>!flagsOnly || isFlag(r));
      if ($("inputDialog").open) $("inputDialog").close();
      showList();
      setActive(index);
      $("updates").textContent = $("sources").textContent;
    };
    job.onerror = event => {
      event.preventDefault();
      if (!isCurrent()) return;
      stopWorker();
      fail(problem,"The offline engine could not start. Use a current browser with JavaScript, WebAssembly and local workers enabled.");
    };
    job.postMessage(inputs);
  } catch {
    stopWorker();
    fail(problem,"This browser could not start the offline engine. Check whether local workers are enabled.");
  } finally { URL.revokeObjectURL(url); }
}

function stopWorker() {
  worker?.terminate();
  worker = null;
  setChecking(false);
}

// Always use text nodes for file contents, names, and editor notes.
function explanation(side,m) {
  const value = $(side+"Value"), context = $(side+"Context"), where = $(side+"Where");
  value.textContent = m?.text ?? "—";
  if (!m) {
    context.textContent = side==="ref" ? "No paired script value." : "No paired caption value.";
    where.textContent = "Unpaired";
    return;
  }
  const from=m.context_offset;
  context.replaceChildren(m.context.slice(0,from), text("mark",m.text),m.context.slice(from+m.text.length));
  where.textContent = m.cue ? stamp(m.cue.start_ms)+" – "+stamp(m.cue.end_ms) : "Line "+m.line;
}

function shortValue(m) {
  if (!m) return "—";
  const [base,denominator]=m.unit.split("/");
  if (["USD","EUR","GBP"].includes(base)) {
    const whole = m.value.replace("-","");
    const [integer,frac=""] = whole.split(".");
    const symbol = {USD:"$",EUR:"€",GBP:"£"}[base];
    // Keep the decimal digits as text. Large amounts with fractional cents
    // lose precision if passed through Number for display.
    const grouped=integer.replace(/\B(?=(?:\d{3})+$)/g,",");
    const period=denominator ? "/"+denominator : "";
    return (m.value.startsWith("-")?"−":"")+symbol+grouped+"."+frac.padEnd(2,"0")+period;
  }
  return m.value+(m.unit && !["%","°","°C","°F"].includes(base)?" ":"")+m.unit;
}

function cueLabel(cue) {
  return cue ? (cue.first===cue.last ? "Cue "+pad(cue.first) : "Cues "+cue.first+"–"+cue.last) : "No paired cue";
}
function drawTrack(active) {
  const length = report.end_ms;
  const fragment = document.createDocumentFragment();
  // These are actual cue intervals. Combine numbers that share the same cue
  // and give the selected number priority over the other labels.
  const intervals = new Map();
  for (const [idx,row] of report.items.entries()) {
    const cue = row.caption?.cue;
    if (!cue) continue;
    const key=cue.start_ms+"/"+cue.end_ms;
    const block=intervals.get(key) || {cue,values:[],bad:false,chosen:false,idx};
    if (isFlag(row) && !block.bad) block.idx=idx;
    block.bad ||= isFlag(row);
    block.chosen ||= row===active;
    block.values.push(row.caption.text);
    intervals.set(key,block);
  }
  for (const {cue,values,bad,chosen,idx} of intervals.values()){
    const segment=text("button","","segment"+(bad?" bad":"")+(chosen?" chosen":""));
    const width=100*(cue.end_ms-cue.start_ms)/length;
    segment.style.left=100*cue.start_ms/length+"%";
    segment.style.width=width+"%";
    const label=values.join(" · ");
    segment.append(text("span",label));
    const name=cueLabel(cue)+", "+label+(bad?", flagged":", matched");
    segment.setAttribute("aria-label",name);
    segment.title=name;
    // The list below already provides one keyboard stop for every value.
    segment.tabIndex=-1;
    segment.onclick=()=>{
      if (!visible.includes(idx)) {flagsOnly=false;showList();}
      setActive(idx);
    };
    fragment.append(segment);
  }
  $("track").replaceChildren(fragment);
  sizeLabels();
  const ticks = Array.from({length:6},(_,i)=>text("span", brief(Math.round(i*length/5))));
  $("ticklabels").replaceChildren(...ticks);
}

function sizeLabels() {
  const width=$("track").clientWidth;
  for(const segment of $("track").children){
    const room=width*parseFloat(segment.style.width)/100;
    const label=segment.firstChild;
    const raw=label.textContent;
    const needed=raw.length*6.6+18;
    label.hidden=room<Math.min(needed,42) || (room<needed && raw.length>5);
    segment.classList.toggle("tight",room<68);
  }
}
new ResizeObserver(sizeLabels).observe($("track"));

function queueItem(i) {
  const item=report.items[i], cue=item.caption?.cue;
  const button=text("button","","item"+(isFlag(item)?" warn":""));
  button.dataset.index=String(i);
  button.setAttribute("aria-current",i===index?"true":"false");
  const line=text("span",cue?stamp(cue.start_ms):"Line "+item.script.line,"itemTime");
  const words=text("span","","itemText");
  const script=item.script?.text??"Missing";
  const caption=item.caption?.text??"Missing";
  line.append(item.reviewed ? icon("check") : text("i",""));
  words.append(text("span",script),icon("arrow"),text("span",caption));
  button.append(line,words);
  button.append(text("span",titles[item.status]+(item.reviewed?", reviewed":""),"sr"));
  button.addEventListener("click",()=>setActive(i));
  return button;
}

function showList() {
  $("flagCount").textContent=report.flagged;
  $("allCount").textContent=report.items.length;
  $("flagged").disabled=!report.flagged;
  $("flagged").setAttribute("aria-pressed",String(flagsOnly));
  $("showAll").setAttribute("aria-pressed",String(!flagsOnly));
  visible=[];
  const entries=document.createDocumentFragment();
  const options=document.createDocumentFragment();
  report.items.forEach((item,i)=>{
    if (flagsOnly && !isFlag(item)) return;
    visible.push(i);
    const li=text("div","");
    li.setAttribute("role","listitem");
    li.append(queueItem(i));
    entries.append(li);
    const cue=item.caption?.cue;
    const prefix=cue?stamp(cue.start_ms):"Line "+item.script.line;
    const values=shortValue(item.script)+(isFlag(item)?" → ":" = ")+shortValue(item.caption);
    const full=prefix+"   "+values;
    // A clipped price can change the apparent scale. Keep long pairs in
    // the wrapping detail heading and identify them here by index and time.
    const compact={changed:"Changed",unit_changed:"New unit",missing:"Missing",extra:"Extra",match:"Match"};
    const brief="#"+visible.length+" · "+prefix.split(".")[0]+" · "+compact[item.status];
    const option=text("option",full.length>30?brief:full);
    option.value=String(i);
    options.append(option);
  });
  $("items").replaceChildren(entries);
  $("mobileItems").replaceChildren(options);
}

function showReview() {
  const row=report.items[index];
  $("reviewed").textContent=report.flagged
    ? report.items.filter(it=>it.reviewed && isFlag(it)).length+" of "+plural(report.flagged,"flag")+" reviewed"
    : "No numeric differences";
  $("markDone").hidden=!isFlag(row);
  $("markDone").setAttribute("aria-pressed",String(row.reviewed));
  $("markDone").querySelector("span").textContent=row.reviewed ? "Reviewed" : "Mark reviewed";
  $("markDone").title=row.reviewed?"Undo review mark":"Mark reviewed without changing the caption";
}

function setActive(i) {
  const items=$("items");
  const old=items.querySelector('[aria-current="true"]');
  old?.setAttribute("aria-current","false");
  index=i;
  $("mobileItems").value=String(i);
  const selected=items.querySelector('[data-index="'+i+'"]');
  selected.setAttribute("aria-current","true");
  // Keep keyboard navigation in view without scrolling the entire document.
  const rect=selected.getBoundingClientRect(), bounds=items.getBoundingClientRect();
  if (rect.top<bounds.top+4) items.scrollTop-=bounds.top-rect.top+10;
  else if (rect.bottom>bounds.bottom-4) items.scrollTop+=rect.bottom-bounds.bottom+10;
  if (rect.left<bounds.left+4) items.scrollLeft-=bounds.left-rect.left+10;
  else if (rect.right>bounds.right-4) items.scrollLeft+=rect.right-bounds.right+10;
  const cursor=visible.indexOf(index), row=report.items[i], cue=row.caption?.cue;
  $("position").textContent=(cursor+1)+" / "+visible.length;
  $("previous").disabled=!cursor;
  $("following").disabled=cursor===visible.length-1;
  $("time").textContent=cue?stamp(cue.start_ms):"—";
  $("cue").textContent=cueLabel(cue);
  $("issueKind").textContent=titles[row.status];
  const left=shortValue(row.script), right=shortValue(row.caption);
  const finding=$("finding");
  finding.replaceChildren(text("span",left),isFlag(row)?" → ":" = ",text("span",right));
  finding.classList.toggle("long",Math.max(left.length,right.length)>19);
  finding.closest(".inspecthead").classList.toggle("wide",Math.max(left.length,right.length)>12);
  $("inspector").classList.toggle("match",!isFlag(row));
  $("explain").textContent=row.detail;
  $("note").value=row.note;
  $("updates").textContent=[cueLabel(cue),$("finding").textContent,row.detail].join(". ");
  explanation("ref",row.script);
  explanation("cap",row.caption);
  showReview();
  drawTrack(row);
  seekCue();
}

function filter(showFlags) {
  flagsOnly=showFlags;
  showList();
  setActive(visible.includes(index)?index:visible[0]);
}
function step(delta) {
  const next=visible[visible.indexOf(index)+delta];
  if (next!==undefined) setActive(next);
}

$("flagged").onclick=()=>filter(true);
$("mobileItems").onchange=event=>setActive(Number(event.target.value));
$("showAll").onclick=()=>filter(false);
$("previous").onclick=()=>step(-1);
$("following").onclick=()=>step(1);
$("items").onkeydown=event=>{
  if (!["ArrowDown","ArrowUp","ArrowLeft","ArrowRight"].includes(event.key)) return;
  event.preventDefault();
  step(["ArrowDown","ArrowRight"].includes(event.key)?1:-1);
  $("items").querySelector('[aria-current="true"]').focus({preventScroll:true});
};
$("note").oninput=event=>{report.items[index].note=event.target.value;};
$("markDone").onclick=()=>{
  const row=report.items[index];
  row.reviewed=!row.reviewed;
  $("items").querySelector('[aria-current="true"]').replaceWith(queueItem(index));
  showReview();
  $("updates").textContent=$("reviewed").textContent;
};

// A recording is optional and is only referenced by a temporary local URL.
function closeMedia() {
  player.pause();
  if (mediaUrl) {
    player.removeAttribute("src");
    player.load();
    URL.revokeObjectURL(mediaUrl);
    mediaUrl=null;
  }
  $("mediaFile").value="";
  $("playerWrap").hidden=true;
  $("mediaNotice").textContent="";
  $("mediaButton").querySelector("span").textContent="Open recording";
}
function seekCue(){
  if (!mediaUrl || player.readyState<1 || !report) return;
  player.pause();
  const cue=report.items[index].caption?.cue;
  if (!cue) {
    $("mediaNotice").textContent="No caption time is available for this script value.";
    return;
  }
  if (cue.start_ms>=player.duration*1000) {
    $("mediaNotice").textContent="The selected cue begins after this recording ends. Check the file and timing.";
    return;
  }
  player.currentTime=cue.start_ms/1000;
  $("mediaNotice").textContent="Positioned at "+stamp(cue.start_ms)+". Press play to check the recording.";
}
$("mediaButton").onclick=()=>$("mediaFile").click();
$("removeMedia").onclick=()=>{closeMedia();$("mediaButton").focus();};
$("mediaFile").onchange=event=>{
  const file=event.target.files[0];
  if (!file) return;
  closeMedia();
  mediaUrl=URL.createObjectURL(file);
  $("playerWrap").hidden=false;
  $("mediaLabel").textContent=file.name;
  $("mediaNotice").textContent="Reading this recording…";
  $("mediaButton").querySelector("span").textContent="Change recording";
  player.classList.toggle("audio",file.type.startsWith("audio/"));
  player.src=mediaUrl;
};
player.onloadedmetadata=seekCue;
player.onerror=()=>{
  if (mediaUrl) $("mediaNotice").textContent="The browser cannot play this file. Try a supported audio or video format.";
};

// Read each selected file into the editable draft. A late file read must
// never overwrite newer pasted text or the next selection.
const jobs={ref:0,cap:0},reading=new Set();
const parts=[["ref","reference","Plain text"],["cap","captions","SRT or WebVTT"]];
function pending(prefix,on) {
  if (on) reading.add(prefix); else reading.delete(prefix);
  $("runCheck").disabled=reading.size>0 || !!worker;
}
function changeInputs(input) {
  for (const [prefix,id,fallback] of parts) {
    jobs[prefix]++;
    pending(prefix,false);
    $(id).value=input?.[id]??"";
    $(prefix+"Name").textContent=input?.[prefix+"Name"]||fallback;
    $(prefix+"File").value="";
  }
  fail("inputError","");
}
for (const [prefix,key,fallback] of parts) {
  $(prefix+"Open").onclick=()=>$(prefix+"File").click();
  $(key).oninput=()=>{
    jobs[prefix]++;
    pending(prefix,false);
    $(prefix+"Name").textContent=fallback;
    $(prefix+"File").value="";
    fail("inputError","");
  };
  $(prefix+"File").onchange=async event=>{
    const file=event.target.files[0];
    if (!file) return;
    const job=++jobs[prefix];
    pending(prefix,true);
    $(key).value="";
    $(prefix+"Name").textContent=file.name;
    fail("inputError","");
    try {
      if (file.size>2**21) throw new RangeError();
      const content=new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
      if (job===jobs[prefix]) $(key).value=content;
    } catch (e) {
      if (job===jobs[prefix]) {
        fail("inputError",e instanceof RangeError?"Each file must be at most 2 MiB.":"Could not read "+file.name+". Check that it is a UTF-8 text file.");
        event.target.value="";
      }
    } finally {
      if (job===jobs[prefix]) pending(prefix,false);
    }
  };
}
$("compareButton").onclick=()=>{
  changeInputs(null);
  $("replace").checked=false;
  $("discardWarning").hidden=!hasNotes();
  $("editInputs").hidden=!current || current.isExample;
  $("inputDialog").showModal();
};
$("useSample").onclick=()=>changeInputs(sample);
$("editInputs").onclick=()=>changeInputs(current);
$("runCheck").onclick=()=>{
  if (hasNotes()&&!$("replace").checked) {
    fail("inputError","Export your review first, or confirm that you want to replace it.");
    $("replace").focus();
    return;
  }
  const input={reference:$("reference").value,captions:$("captions").value,
    refName:$("refName").textContent,capName:$("capName").textContent};
  const isSample=input.reference===sample.reference && input.captions===sample.captions;
  engine(input,isSample);
};
$("inputDialog").addEventListener("close",()=>{
  if ($("inputDialog").open) return;
  stopWorker();
  changeInputs(null);
});
for (const button of document.querySelectorAll("[data-close]")) {
  button.onclick=()=>button.closest("dialog").close();
}
for (const id of ["helpButton","noteHelp","about"]) $(id).onclick=()=>$("helpDialog").showModal();
$("exportButton").onclick=()=>$("exportDialog").showModal();

{{restore}}

function download(name,mime,content) {
  const link=document.createElement("a");
  const blob=new Blob([content],{type:mime+";charset=utf-8"});
  link.href=URL.createObjectURL(blob);
  link.download="CueDecimal-"+name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(()=>URL.revokeObjectURL(link.href),30000);
  $("exportDialog").close();
}
$("json").onclick=()=>download("review.json","application/json",JSON.stringify(report,null,2)+"\n");
function quoted(s){
  // Quote all CSV fields and keep user text from becoming a spreadsheet formula.
  let cell=String(s??"");
  if (/^[\s\uFEFF]*[=+@-]/.test(cell) || /^[\t\r\n]/.test(cell)) cell="'"+cell;
  return '"'+cell.replaceAll('"','""')+'"';
}
$("csv").onclick=()=>{
  const rows=[["Cue","Start","End","Script line","Finding","Approved","Caption","Script excerpt","Caption excerpt","Reviewed","Note"]];
  for (const row of report.items) {
    if (!isFlag(row)&&!row.note) continue;
    const c=row.caption?.cue;
    rows.push([c?.first,c?stamp(c.start_ms):"",c?stamp(c.end_ms):"",row.script?.line,titles[row.status],
      row.script?.text,row.caption?.text,row.script?.context,row.caption?.context,row.reviewed?"Yes":"No",row.note]);
  }
  download("edits.csv","text/csv","\ufeff"+rows.map(row=>row.map(quoted).join(",")).join("\r\n")+"\r\n");
};

engine(sample,true);
