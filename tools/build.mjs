// Package a single portable HTML file with no runtime network dependencies.
import {readFile, mkdir, writeFile} from "node:fs/promises";
import {createHash} from "node:crypto";
import {fileURLToPath} from "node:url";
import {resolve} from "node:path";

const root=fileURLToPath(new URL("../",import.meta.url));
const load=path=>readFile(resolve(root,path),"utf8");
const binary=async path=>(await readFile(resolve(root,path))).toString("base64");
const {version}=JSON.parse(await load("package.json"));
if (!(await load("Cargo.toml")).includes(`version = "${version}"`)) throw Error("Versions differ");
const moduleBytes=await binary("target/wasm32-unknown-unknown/release/cuedecimal.wasm");
const worker=(await load("web/worker.js")).replace("{{wasm}}",()=>moduleBytes);
const defaults={reference:await load("examples/launch.txt"),captions:await load("examples/launch.srt")};
const restore=await load("web/restore.js");
const js=(await load("web/app.js"))
  .replace("{{restore}}",()=>restore)
  .replace("{{worker}}",()=>JSON.stringify(worker))
  .replace("{{sample}}",()=>JSON.stringify(defaults))
  .replaceAll(/<\/script/gi,"<\\/script");
const sheet=(await load("web/app.css"))
  .replace("{{manrope}}",await binary("web/fonts/manrope.woff2"))
  .replace("{{plex}}",await binary("web/fonts/plex-mono.woff2"));
const notices=(await Promise.all(["LICENSE","THIRD_PARTY.txt","web/fonts/manrope-OFL.txt","web/fonts/plex-mono-OFL.txt"].map(load))).join("\n\n");
const html=(await load("web/index.html"))
  .replaceAll("{{version}}",version)
  .replace("{{css}}",()=>sheet)
  .replace("{{app}}",()=>js)
  .replace("{{notices}}",()=>notices.replaceAll("&","&amp;").replaceAll("<","&lt;"));
if (/\{\{\w+\}\}/.test(html)) throw Error("Unexpanded template variable");
const target=resolve(root,"dist");
await mkdir(target,{recursive:true});
const digest=createHash("sha256").update(html).digest("hex");
await writeFile(resolve(target,"CueDecimal.html"),html);
await writeFile(resolve(target,"SHA256SUMS.txt"),digest+"  CueDecimal.html\n");
console.log(`${digest}  CueDecimal.html (${Buffer.byteLength(html)} bytes)`);
