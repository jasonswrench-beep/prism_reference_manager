// Makes the program's copy of OpenStage Studio's demo-mode hook (app/ui/js/demohook/demo-hook.js and demo-protocol.js) from Studio's own
// source (demo-hook/hook.ts and demo-hook/protocol.ts), so the copy is never edited by hand. The program has no build step, so the copy is plain
// JavaScript: Node's own type stripping takes the types out and nothing else changes. Studio is Apache-2.0, by the same owner (see NOTICE).
//
//   node tools/demo-hook-sync.mjs [--studio <folder of OpenStage Studio>]     (default: OpenStage_Studio beside this repository)
//
// Run it again whenever Studio's hook changes, and commit the two files with the Studio commit they name.
import {execFileSync} from 'node:child_process';
import fs from 'node:fs/promises';
import {stripTypeScriptTypes} from 'node:module';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');/* the repository: tools/ is one below it */
const i=process.argv.indexOf('--studio');
const studio=path.resolve(i>=0?process.argv[i+1]:path.join(root,'..','OpenStage_Studio'));
const from=path.join(studio,'demo-hook');

let commit='unknown';
try{
  commit=execFileSync('git',['-C',studio,'log','-1','--format=%h','--','demo-hook'],{encoding:'utf8'}).trim()||'unknown';
  const dirty=execFileSync('git',['-C',studio,'status','--porcelain','--','demo-hook'],{encoding:'utf8'}).trim();
  if(dirty)commit+=' with changes not yet committed';
}catch{/* not a git checkout: the header says unknown */}

const files=[['protocol.ts','demo-protocol.js'],['hook.ts','demo-hook.js']];
for(const [source,target] of files){
  const ts=await fs.readFile(path.join(from,source),'utf8');
  let js=stripTypeScriptTypes(ts,{mode:'strip'});
  js=js.replaceAll('"./protocol.ts"','"./demo-protocol.js"');
  const code=js.split('\n').filter(line=>!/^\s*(\/\/|\*|\/\*)/.test(line)).join('\n');
  if(/from\s+["'][^"']+\.ts["']/.test(code))throw new Error(`${source} imports a TypeScript file this script does not know how to point at.`);
  const header=`// @ts-nocheck\n// Made by tools/demo-hook-sync.mjs from OpenStage Studio's demo-hook/${source} (Studio commit ${commit}). Do not edit: change\n// Studio's file and run the script again. Apache-2.0, the same owner as this program (see NOTICE).\n`;
  await fs.writeFile(path.join(root,'app','ui','js','demohook',target),header+js.replace(/\r\n/g,'\n'),'utf8');
  console.log(`app/ui/js/demohook/${target} made from ${path.join(from,source)} (Studio commit ${commit}).`);
}
