import assert from "node:assert/strict";
import {before,after,test} from "node:test";
import {readFile} from "node:fs/promises";
import {createHash} from "node:crypto";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {chromium} from "playwright";
import AxeBuilder from "@axe-core/playwright";

const pageURL = new URL("../dist/CueDecimal.html",import.meta.url);
const fixture = file=>fileURLToPath(new URL("../examples/"+file,import.meta.url));
let browser;
before(async()=>{ browser=await chromium.launch(); });
after(async()=>{ await browser?.close(); });

async function setup(t,width=1366){
  const context=await browser.newContext({offline:true,viewport:{width,height:825},acceptDownloads:true});
  const errors=[], network=[];
  t.after(async()=>{
    await context.close();
    assert.deepEqual(errors,[]);
    assert.deepEqual(network,[]);
  });
  const page=await context.newPage();
  page.setDefaultTimeout(6000);
  page.on("pageerror",err=>errors.push(err.message));
  page.on("request",req=>{if(/^https?:/.test(req.url()))network.push(req.url());});
  await page.goto(pageURL.href);
  await page.getByRole("heading",{name:"$0.25 → $25.00"}).waitFor();
  return page;
}
const button=(page,name)=>page.getByRole("button",{name,exact:true});
const click=(page,name)=>button(page,name).click();
async function compare(page,ref,caps) {
  await click(page,"Compare files");
  await page.locator("#reference").fill(ref);
  await page.locator("#captions").fill(caps);
  await click(page,"Compare numbers");
}
async function exportText(page,selector) {
  await click(page,"Export report");
  const ready=page.waitForEvent("download");
  await page.locator(selector).click();
  const download=await ready;
  const text=await readFile(await download.path(),"utf8");
  return [download.suggestedFilename(),text];
}
function sounds(seconds) {
  // Uncompressed mono PCM silence, no decoder dependencies or personal media.
  const data=Buffer.alloc(44+8000*2*seconds);
  data.write("RIFF",0);
  data.writeUInt32LE(data.length-8,4);
  data.write("WAVEfmt ",8);
  data.writeUInt32LE(16,16);
  data.writeUInt16LE(1,20);
  data.writeUInt16LE(1,22);
  data.writeUInt32LE(8000,24);
  data.writeUInt32LE(16000,28);
  data.writeUInt16LE(2,32);
  data.writeUInt16LE(16,34);
  data.write("data",36);
  data.writeUInt32LE(data.length-44,40);
  return {name:"check.wav",mimeType:"audio/wav",buffer:data};
}

test("single HTML opens offline and the JSON equals the native build",async t=>{
  const page=await setup(t);
  const {version}=JSON.parse(await readFile(new URL("../package.json",import.meta.url),"utf8"));
  const cli=execFileSync(process.platform==="win32"?"target/debug/cuedecimal.exe":"target/debug/cuedecimal",
    ["--version"],{encoding:"utf8"}).trim();
  assert.equal(cli,"cuedecimal "+version);
  assert.ok((await page.locator("footer").innerText()).includes("CueDecimal "+version+" "));
  assert.match(await page.locator("#explain").textContent(),/100×/);
  const [name,raw]=await exportText(page,"#json");
  assert.equal(name,"CueDecimal-review.json");
  const report=JSON.parse(raw);
  const clean=report.items.map(({note,reviewed,...rest})=>{
    assert.equal(note,"");assert.equal(reviewed,false);return rest;
  });
  let result;
  try{
    execFileSync(process.platform==="win32"?"target/debug/cuedecimal.exe":"target/debug/cuedecimal",
                 ["--json",fixture("launch.txt"),fixture("launch.srt")]);
    assert.fail("the demo must flag two changes");
  }catch(err){
    assert.equal(err.status,1); result=JSON.parse(err.stdout);
  }
  const {input_sha256,...native}=report;
  const hash=async file=>createHash("sha256").update(await readFile(fixture(file))).digest("hex");
  assert.deepEqual(input_sha256,{script:await hash("launch.txt"),captions:await hash("launch.srt")});
  assert.deepEqual({...native,items:clean},result);
  assert.equal(await page.evaluate(()=>window.localStorage.length),0);
});

test("file picker and WebVTT, then invalid input leaves the last result usable",async t=>{
  const page=await setup(t);
  await click(page,"Compare files");
  await page.locator("#refFile").setInputFiles(fixture("launch.txt"));
  await page.locator("#capFile").setInputFiles(fixture("corrected.vtt"));
  await click(page,"Compare numbers");
  await page.getByText("5 cues · 5 matched · 0 flagged",{exact:true}).first().waitFor();
  assert.equal(await button(page,"Flagged 0").isDisabled(),true);
  assert.equal(await page.locator("#reviewed").textContent(),"No numeric differences");
  assert.equal(await page.locator("#items button").count(),5);
  await compare(page,"ten bottles","plain text");
  await page.locator("#inputError").waitFor();
  assert.match(await page.locator("#inputError").textContent(),/line 1/);
  await click(page,"Cancel comparison");
  assert.equal(await page.locator("#flagCount").textContent(),"0");
  await click(page,"Compare files");
  await click(page,"Edit current inputs");
  assert.equal(await page.locator("#captions").inputValue(),await readFile(fixture("corrected.vtt"),"utf8"));
  await page.locator("#capFile").setInputFiles({name:"broken.srt",mimeType:"text/plain",buffer:Buffer.from([255,255])});
  await page.locator("#inputError").waitFor();
  assert.match(await page.locator("#inputError").textContent(),/UTF-8/);
  assert.equal(await page.locator("#captions").inputValue(),"");
});

test("review progress uses a singular label for one flag before and after marking it",async t=>{
  const page=await setup(t,360);
  const progress=page.locator("#reviewed");
  await compare(page,"The plan costs $15 a month.",
    "1\n00:00:00,000 --> 00:00:02,500\nThe plan costs $15 a week.");
  await page.getByRole("heading",{name:"$15.00/month → $15.00/week"}).waitFor();
  assert.equal(await progress.textContent(),"0 of 1 flag reviewed");
  await click(page,"Mark reviewed");
  assert.equal(await progress.textContent(),"1 of 1 flag reviewed");
  await click(page,"Reviewed");
  assert.equal(await progress.textContent(),"0 of 1 flag reviewed");
});

test("scaled prices and units keep their original spelling and exact exported values",async t=>{
  const page=await setup(t);
  await page.setViewportSize({width:320,height:700});
  await compare(page,"A two-million-dollar project. A five-hundred-meter run. Cost $123456789012345.678901.",
    "1\n00:00:00,000 --> 00:00:02,500\nA two-billion-dollar project.\n\n"+
    "2\n00:00:02,500 --> 00:00:05,000\nA five-hundred-kilometer run.\n\n"+
    "3\n00:00:05,000 --> 00:00:07,000\nCost $123456789012345.678902.");
  await page.getByRole("heading",{name:"$2,000,000.00 → $2,000,000,000.00"}).waitFor();
  assert.equal(await page.locator("#mobileItems option:checked").textContent(),"#1 · 00:00:00 · Changed");
  assert.equal(await page.locator("#refContext mark").innerText(),"two-million-dollar");
  await click(page,"Next value");
  assert.equal(await page.locator("#finding").textContent(),"500 m → 500 km");
  await click(page,"Next value");
  assert.equal(await page.locator("#finding").textContent(),"$123,456,789,012,345.678901 → $123,456,789,012,345.678902");
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  assert.equal(await page.locator("#finding span").evaluateAll(values=>values.every(v=>
    v.getBoundingClientRect().height<=parseFloat(getComputedStyle(v).lineHeight)+1)),true);
  const [,raw]=await exportText(page,"#json");
  const data=JSON.parse(raw);
  assert.equal(data.items[0].script.value,"2000000");
  assert.equal(data.items[0].caption.value,"2000000000");
  assert.equal(data.items[1].status,"unit_changed");
  assert.equal(data.items[2].script.value,"123456789012345.678901");
});

test("a reviewer can navigate, preserve notes and export edits without rewriting the input",async t=>{
  const page=await setup(t);
  const note='=Check "price", ask editor\nKeep $0.25';
  await page.locator("#note").fill(note);
  await click(page,"Mark reviewed");
  await click(page,"Next value");
  assert.equal(await page.locator("#note").inputValue(),"");
  await click(page,"Previous value");
  assert.equal(await page.locator("#note").inputValue(),note);
  await page.locator("#items").getByRole("button").first().press("ArrowDown");
  assert.equal(await page.locator("#finding").textContent(),"15% → 50%");
  assert.equal(await page.locator("#reviewed").textContent(),"1 of 2 flags reviewed");
  const [name,csv]=await exportText(page,"#csv");
  assert.equal(name,"CueDecimal-edits.csv");
  assert.match(csv,/"' =Check|"'=Check ""price"", ask editor/);
  assert.match(csv,/"Yes"/);
  assert.doesNotMatch(csv,/thirty-five dollars/);
  const [,json]=await exportText(page,"#json");
  assert.equal(JSON.parse(json).items[0].note,note);
  assert.equal(JSON.parse(json).items[0].reviewed,true);
  await click(page,"Compare files");
  await click(page,"Load example");
  await click(page,"Compare numbers");
  assert.match(await page.locator("#inputError").textContent(),/replace/);
  await page.locator("#replace").check();
  await click(page,"Compare numbers");
  await page.locator("#inputDialog").waitFor({state:"hidden"});
  assert.equal(await page.locator("#reviewed").textContent(),"0 of 2 flags reviewed");
});

test("timeline and optional recording seek by cue, with bounds checks",async t=>{
  const page=await setup(t);
  await page.locator("#mediaFile").setInputFiles(sounds(15));
  await page.waitForFunction(()=>document.querySelector("video").currentTime===1);
  await click(page,"Cue 04, 50%, flagged");
  await page.waitForFunction(()=>document.querySelector("video").currentTime===9.65);
  assert.equal(await page.locator("video").evaluate(el=>el.paused),true);
  await page.locator("#mediaFile").setInputFiles(sounds(4));
  await page.getByText(/after this recording ends/).waitFor();
  await click(page,"Close recording");
  assert.equal(await page.locator("video").getAttribute("src"),null);
  await click(page,"Cue 02, 12, matched");
  assert.equal(await page.locator("#finding").textContent(),"12 = 12");
  assert.equal(await button(page,"All values 5").getAttribute("aria-pressed"),"true");
});

test("a missing number has no invented time and two identical spans highlight separately",async t=>{
  const page=await setup(t);
  await compare(page,"🚲 5 boxes, 5 tickets, 17 carts.","1\n00:00:00,000 --> 00:00:01,500\n🚲 5 boxes, 5 tickets.");
  await page.getByText("Missing from captions",{exact:true}).first().waitFor();
  assert.equal(await page.locator("#time").textContent(),"—");
  await click(page,"All values 3");
  await click(page,"Previous value");
  assert.equal(await page.locator("#capContext mark").evaluate(el=>el.previousSibling.textContent),"🚲 5 boxes, ");
  assert.equal(await page.locator("#refContext mark").evaluate(el=>el.previousSibling.textContent),"🚲 5 boxes, ");
});

test("small screens have a reachable selector and no side scrolling",async t=>{
  const page=await setup(t,390);
  await page.getByRole("combobox").selectOption({index:1});
  assert.equal(await page.locator("#finding").textContent(),"15% → 50%");
  for (const width of [320,360,375,390,430,540,565,700,810,811,1024,1280,1440,1920]){
    await page.setViewportSize({width,height:800});
    const size=await page.evaluate(()=>[document.documentElement.scrollWidth,innerWidth]);
    assert.equal(size[0],size[1],"viewport "+width);
    assert.equal(await page.locator("#mobileItems").isVisible(),width<=810);
    assert.equal(await page.locator("#items").isVisible(),width>810);
    await click(page,"Compare files");
    assert.equal(await page.locator("#inputDialog").evaluate(d=>d.scrollWidth<=d.clientWidth+1),true,"dialog "+width);
    await page.keyboard.press("Escape");
  }
});

test("automated WCAG A and AA checks on the review and dialogs",async t=>{
  const page=await setup(t);
  for(const width of [1366,360]){
    await page.setViewportSize({width,height:844});
    for(const name of [null,"Compare files","How it works","Export report","Restore review"]){
      if(name)await click(page,name);
      const results=await new AxeBuilder({page}).setLegacyMode(true)
        .withTags(["wcag2a","wcag2aa","wcag21a","wcag21aa","wcag22aa"]).analyze();
      const problems=results.violations.map(v=>[v.id,v.nodes.slice(0,2).map(n=>[n.target,n.failureSummary])]);
      assert.deepEqual(problems,[],width+" "+(name||"review")+" "+JSON.stringify(problems));
      if(name)await page.keyboard.press("Escape");
    }
  }
});

test("a slow comparison locks the draft, remains cancellable and cannot replace a newer result",async t=>{
  const page=await setup(t);
  // Hold only the delivery of real worker results. No timers or CPU throttling.
  await page.evaluate(()=>{
    const NativeWorker=window.Worker;
    window.pendingComparisons=[];
    window.Worker=class extends NativeWorker {
      set onmessage(handler) {
        super.onmessage=e=>window.pendingComparisons.push(()=>handler(e));
      }
    };
  });
  const caps="1\n00:00:00,000 --> 00:00:01,500\n$5";
  await compare(page,"$5",caps);
  await page.waitForFunction(()=>window.pendingComparisons.length===1);
  const controls=page.locator("#inputDialog :is(textarea,input,button):not([data-close])");
  assert.ok(await controls.count()>=10);
  assert.equal(await controls.evaluateAll(elements=>elements.every(el=>el.disabled)),true);
  assert.equal(await button(page,"Cancel comparison").isEnabled(),true);
  await page.keyboard.press("Escape");
  await compare(page,"$20",caps);
  await page.waitForFunction(()=>window.pendingComparisons.length===2);
  await page.evaluate(()=>window.pendingComparisons.shift()());
  assert.equal(await page.locator("#inputDialog").isVisible(),true);
  assert.equal(await page.locator("#reference").inputValue(),"$20");
  await page.evaluate(()=>window.pendingComparisons.shift()());
  await page.locator("#inputDialog").waitFor({state:"hidden"});
  assert.equal(await page.locator("#sources").textContent(),"1 cue · 0 matched · 1 flagged");
  await click(page,"Compare files");
  await click(page,"Edit current inputs");
  assert.equal(await page.locator("#reference").inputValue(),"$20");
  assert.equal(await controls.evaluateAll(elements=>elements.every(el=>!el.disabled)),true);
});

const uploadSaved=(page,raw)=>page.locator("#savedFile").setInputFiles({
  name:"notes.json",mimeType:"application/json",buffer:Buffer.from(raw)
});
test("rate changes retain both cues, exact units and review history offline",async t=>{
  const page=await setup(t,320);
  const ref="The plan costs $15 a month. The speed is 40 km/h. The fee is 3% monthly.";
  const caps="1\n00:00:00,000 --> 00:00:01,000\nThe plan costs $15\n\n"+
    "2\n00:00:01,050 --> 00:00:02,000\nper week.\n\n"+
    "3\n00:00:02,000 --> 00:00:04,000\nThe speed is 40 km/s. The fee is 3% annual.";
  await compare(page,ref,caps);
  const first="$15.00/month → $15.00/week";
  await page.getByRole("heading",{name:first}).waitFor();
  assert.equal(await page.locator("#cue").textContent(),"Cues 1–2");
  assert.equal(await page.locator("#refContext mark").innerText(),"$15 a month");
  assert.equal(await page.locator("#capContext mark").innerText(),"$15 per week");
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  const note="Keep the monthly price.";
  await page.locator("#note").fill(note);
  await click(page,"Mark reviewed");
  await click(page,"Next value");
  assert.equal(await page.locator("#finding").textContent(),"40 km/h → 40 km/s");
  await click(page,"Next value");
  assert.equal(await page.locator("#finding").textContent(),"3%/month → 3%/year");
  const [,raw]=await exportText(page,"#json");
  const data=JSON.parse(raw);
  assert.deepEqual(data.items.map(i=>[i.status,i.script.unit,i.caption.unit]),[
    ["unit_changed","USD/month","USD/week"],
    ["unit_changed","km/h","km/s"],
    ["unit_changed","%/month","%/year"]
  ]);

  const next=await setup(t);
  await compare(next,ref,caps);
  await next.getByRole("heading",{name:first}).waitFor();
  await click(next,"Restore review");
  // Same input digests, but an older comparison lost the time period.
  data.items[0].script.unit="USD";
  await uploadSaved(next,JSON.stringify(data));
  await next.locator("#restoreError").filter({hasText:/Value 1 differs/}).waitFor();
  assert.equal(await next.locator("#applySaved").isDisabled(),true);
  assert.equal(await next.locator("#reviewed").textContent(),"0 of 3 flags reviewed");
  await uploadSaved(next,raw);
  await click(next,"Restore notes and marks");
  assert.equal(await next.locator("#reviewed").textContent(),"1 of 3 flags reviewed");
  assert.equal(await next.locator("#finding").textContent(),"40 km/h → 40 km/s");
  await click(next,"Previous value");
  assert.equal(await next.locator("#note").inputValue(),note);
});

test("a JSON handoff restores decisions, keeps live notes and advances to the next open flag",async t=>{
  const first=await setup(t);
  await first.locator("#note").fill("Price confirmed by the editor.");
  await click(first,"Mark reviewed");
  await click(first,"All values 5");
  await click(first,"Next value");
  await first.locator("#note").fill("This matched value is important.");
  const [,raw]=await exportText(first,"#json");
  const second=await setup(t,360);
  await click(second,"Next value");
  await second.locator("#note").fill("Still waiting on the discount.");
  await click(second,"Restore review");
  await uploadSaved(second,raw);
  await second.getByText("Both inputs match. Add 2 notes and 1 review mark?").waitFor();
  assert.equal(await second.locator("#reviewed").textContent(),"0 of 2 flags reviewed");
  await click(second,"Restore notes and marks");
  assert.equal(await second.locator("#reviewed").textContent(),"1 of 2 flags reviewed");
  assert.equal(await second.locator("#finding").textContent(),"15% → 50%");
  assert.equal(await second.locator("#note").inputValue(),"Still waiting on the discount.");
  await click(second,"Previous value");
  assert.equal(await second.locator("#note").inputValue(),"Price confirmed by the editor.");
  await click(second,"All values 5");
  await click(second,"Next value");
  assert.equal(await second.locator("#note").inputValue(),"This matched value is important.");
  await click(second,"Restore review");
  await uploadSaved(second,raw);
  await second.getByText(/no new notes/).waitFor();
  assert.equal(await second.locator("#applySaved").isDisabled(),true);
});

test("differing inputs, altered evidence, invalid marks and conflicting notes leave the entire review intact",async t=>{
  const page=await setup(t);
  await page.locator("#note").fill("Keep this one");
  const [,raw]=await exportText(page,"#json");
  await click(page,"Restore review");
  await uploadSaved(page,"broken");
  await page.locator("#restoreError").waitFor();
  for (const [modify,message] of [
    [r=>{r.items[0].note="Discard this";},/Conflicting notes/],
    [r=>{r.items[4].caption.cue.end_ms++;},/differs/],
    [r=>{r.items[4].note="x".repeat(2001);},/Invalid review/],
    [r=>{r.items[4].reviewed=true;},/Invalid review/],
    [r=>{r.items.reverse();},/differs/],
    [r=>{r.items[4].reviewed="true";},/Invalid review/],
    [r=>{delete r.input_sha256;},/full JSON report/]
  ]) {
    const draft=JSON.parse(raw);
    draft.items[0].reviewed=true;
    modify(draft);
    await uploadSaved(page,JSON.stringify(draft));
    await page.locator("#restoreError").filter({hasText:message}).waitFor();
    assert.equal(await page.locator("#applySaved").isDisabled(),true);
  }
  await click(page,"Cancel restore");
  assert.equal(await page.locator("#reviewed").textContent(),"0 of 2 flags reviewed");
  assert.equal(await page.locator("#note").inputValue(),"Keep this one");
  // Same numbers and identical evidence lines, different text elsewhere.
  const other=await setup(t);
  const ref=await readFile(fixture("launch.txt"),"utf8");
  await compare(other,ref+"\nAnother page.",await readFile(fixture("launch.srt"),"utf8"));
  await other.locator("#inputDialog").waitFor({state:"hidden"});
  await click(other,"Restore review");
  await uploadSaved(other,raw);
  await other.getByText(/script or captions have changed/).waitFor();
  assert.equal(await other.locator("#applySaved").isDisabled(),true);
});
