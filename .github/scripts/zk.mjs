import {createHash,generateKeyPairSync,randomBytes,sign} from "node:crypto"; import {readFileSync,writeFileSync} from "node:fs"; import {draft,namesOf,sourceOf} from "./mac-release.mjs";
const {privateKey,publicKey}=generateKeyPairSync("ed25519"),id=randomBytes(8);
const wrap=(...p)=>Buffer.from(`untrusted comment: x\n${Buffer.concat(p).toString("base64")}\n`).toString("base64");
const f="app/src-tauri/tauri.conf.json",c=JSON.parse(readFileSync(f)); c.plugins.updater.pubkey=wrap(Buffer.from("Ed"),id,publicKey.export({format:"der",type:"spki"}).subarray(12)); writeFileSync(f,JSON.stringify(c));
const state={state:"building",version:c.version,source:sourceOf("."),started:new Date().toISOString()};
const store=draft({repo:process.env.GITHUB_REPOSITORY,token:process.env.GITHUB_TOKEN}); await store.clean(); const box=await store.create(state); const files={};
for(const a of ["aarch64","x64"]){const n=namesOf(c.version,a),app=randomBytes(2e7),sig=Buffer.from(wrap(Buffer.from("ED"),id,sign(null,createHash("blake2b512").update(app).digest(),privateKey)));
for(const [k,d] of [[n.dmg,randomBytes(1e6)],[n.app,app],[n.sig,sig]]){await box.upload(k,d);files[k]=createHash("sha256").update(d).digest("hex")}}
await box.set({...state,state:"done",files});
