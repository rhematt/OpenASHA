// SPDX-License-Identifier: MIT
import { build } from 'esbuild';
import { readFileSync, writeFileSync, readdirSync, existsSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

process.chdir(dirname(fileURLToPath(import.meta.url)));
const out = '../../build/native';
mkdirSync(out, { recursive: true });
const result = await build({
  entryPoints: ['main.jsx'], bundle: true, write: false, minify: true, metafile: true,
  legalComments: 'inline', target: 'edge120', define: { 'process.env.NODE_ENV': '"production"' },
});
const script = result.outputFiles[0].text.replace(/\r\n?/g,'\n').replace(/<\/script/gi,'<\\/script');
const hash = createHash('sha256').update(script).digest('base64');
const policy = "default-src 'none'; script-src 'sha256-" + hash + "'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'";
const doc = '<!doctype html><html lang="en"><head><meta charset="UTF-8"><meta http-equiv="Content-Security-Policy" content="'+ policy +
  '"><meta name="viewport" content="width=device-width,initial-scale=1"><title>OpenASHA</title><style>' +
  readFileSync('style.css','utf8') + '</style></head><body><div id="root"></div><script>' + script + '</script></body></html>';
if (Buffer.byteLength(doc)>2000000) throw new Error('WebView2 inline document exceeds the size limit.');
writeFileSync(out+'/fluent.html',doc);
const deps = new Set();
for (const name of Object.keys(result.metafile.outputs[Object.keys(result.metafile.outputs)[0]].inputs)) {
  if (!name.startsWith('node_modules/')) continue;
  let dir = dirname(resolve(name));
  while (dir!==dirname(dir)) {
    if (existsSync(dir+'/package.json')) {
      const pkg=JSON.parse(readFileSync(dir+'/package.json'));
      if (pkg.name && pkg.version) { deps.add(dir); break; }
    }
    dir = dirname(dir);
  }
  if (dir===dirname(dir)) throw new Error('Unknown source '+name);
}
const notices=[];
for (const dir of [...deps].sort()) {
  const pkg=JSON.parse(readFileSync(dir+'/package.json'));
  const files=readdirSync(dir).filter(x=>/^(licen[sc]e|notice)(\.txt|\.md)?$/i.test(x));
  // react-icons omits the license file. Use the license from the pinned gitHead.
  if (pkg.name==='@fluentui/react-icons' && pkg.version==='2.0.317' && !files.length) {
    notices.push(pkg.name+' '+pkg.version+' https://github.com/microsoft/fluentui-system-icons/blob/fb10df88729c16fa4906dd4756b29727883dd7a3/LICENSE',
      readFileSync('Fluent-System-Icons-LICENSE.txt','utf8'));
    continue;
  }
  if (!files.length) throw new Error('Review license for '+pkg.name);
  notices.push(pkg.name+' '+pkg.version+'  https://www.npmjs.com/package/'+pkg.name,
    ...files.map(file=>readFileSync(dir+'/'+file,'utf8')));
}
writeFileSync(out+'/fluent-notices.txt', notices.join('\n\n'));
console.log('Fluent UI',Buffer.byteLength(doc),'bytes,',deps.size,'bundled dependencies.');
