// Restore annotations only. The new comparison remains the source of all
// values, excerpts and cue timings, even when a saved report is malformed.
function sameEvidence(current,saved) {
  if (current===saved) return true;
  if (!current || !saved || typeof current!=="object" || typeof saved!=="object" || Array.isArray(saved)) return false;
  const keys=Object.keys(current);
  return keys.length===Object.keys(saved).length && keys.every(k=>sameEvidence(current[k],saved[k]));
}

function planRestore(saved) {
  if (!report.input_sha256 || saved?.schema_version!==report.schema_version ||
      !saved.input_sha256 || !Array.isArray(saved.items)) {
    throw Error("Choose a full JSON report exported by this browser app.");
  }
  if (!sameEvidence(report.input_sha256,saved.input_sha256)) {
    throw Error("The script or captions have changed. Compare the original pair before restoring this review.");
  }
  if (saved.items.length!==report.items.length) throw Error("The comparison has a different number of values.");
  const changes=[];
  let notes=0, marks=0;
  for (const [i,current] of report.items.entries()) {
    const row=saved.items[i];
    if (!row || row.status!==current.status || !sameEvidence(current.script,row.script) ||
        !sameEvidence(current.caption,row.caption) || row.detail!==current.detail) {
      throw Error("Value "+(i+1)+" differs from the current comparison. Check the report and app version.");
    }
    if (typeof row.note!=="string" || row.note.length>2000 || /[\r\0]/.test(row.note) ||
        typeof row.reviewed!=="boolean" || (row.reviewed && !isFlag(current))) {
      throw Error("Invalid review decision at value "+(i+1)+".");
    }
    if (current.note && row.note && current.note!==row.note) {
      throw Error("Conflicting notes at value "+(i+1)+". Nothing was changed. Export this review to keep both versions.");
    }
    const addNote=row.note && !current.note, addMark=row.reviewed && !current.reviewed;
    if (addNote) notes++;
    if (addMark) marks++;
    if (addNote || addMark) changes.push({i,note:current.note || row.note,reviewed:current.reviewed || row.reviewed});
  }
  return {changes,notes,marks};
}

const restore=$("restoreDialog");
let restoreJob=0, plan;
function resetRestore() {
  restoreJob++;
  plan=null;
  $("applySaved").disabled=true;
  $("savedFile").value="";
  $("restoreStatus").textContent="";
  fail("restoreError","");
}
$("restoreButton").onclick=()=>{
  resetRestore();
  $("restoreSample").hidden=!current.isExample;
  $("chooseSaved").disabled=!report.input_sha256;
  if (!report.input_sha256) fail("restoreError","Restoring a review needs Web Crypto. Open the offline HTML file in a current browser or use HTTPS.");
  restore.showModal();
};
restore.addEventListener("close",()=>{if (!restore.open) resetRestore();});
$("chooseSaved").onclick=()=>$("savedFile").click();
$("savedFile").onchange=async event=>{
  const file=event.target.files[0];
  if (!file) return;
  resetRestore();
  const job=restoreJob;
  $("restoreStatus").textContent="Checking the saved review…";
  let saved;
  try {
    if (file.size>96*2**20) throw new RangeError();
    const bytes=await file.arrayBuffer();
    if (job!==restoreJob || !restore.open) return;
    saved=JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(bytes));
  } catch (error) {
    if (job!==restoreJob || !restore.open) return;
    $("restoreStatus").textContent="";
    fail("restoreError",error instanceof RangeError?"Choose a report up to 96 MiB.":"Could not read a UTF-8 JSON report. Choose the full comparison.");
    return;
  }
  try {
    plan=planRestore(saved);
    $("applySaved").disabled=!plan.changes.length;
    $("restoreStatus").textContent=plan.changes.length
      ? "Both inputs match. Add "+plural(plan.notes,"note")+" and "+plural(plan.marks,"review mark")+"?"
      : "Both inputs match. There are no new notes or review marks.";
  } catch (error) {
    $("restoreStatus").textContent="";
    fail("restoreError",error.message);
  }
};
$("applySaved").onclick=()=>{
  if (!plan?.changes.length) return;
  const {changes,marks,notes}=plan;
  for (const {i,note,reviewed} of changes) {
    report.items[i].note=note;
    report.items[i].reviewed=reviewed;
  }
  const next=report.items.findIndex(row=>isFlag(row) && !row.reviewed);
  const target=next<0 ? changes[0].i : next;
  if (!isFlag(report.items[target])) flagsOnly=false;
  restore.close();
  showList();
  setActive(target);
  $("updates").textContent="Restored "+plural(notes,"note")+" and "+plural(marks,"review mark")+". "+$("updates").textContent;
  $("finding").focus();
};
