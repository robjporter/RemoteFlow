import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import ts from 'typescript';
const source = readFileSync(new URL('../src/utils/starterGroups.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext } });
const { localizeStarterGroup } = await import(`data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`);
const dict = JSON.parse(readFileSync(new URL('../src/i18n/en.json', import.meta.url), 'utf8'));
const english = key => { assert.ok(key in dict, `Missing translation: ${key}`); return dict[key]; };
for (const [id, pl, en] of [
  ['group-prod', 'Produkcja (Linux/SSH)', 'Production (Linux/SSH)'],
  ['group-rdp', 'Serwery Windows (RDP)', 'Windows Servers (RDP)'],
  ['group-tunnels', 'Tunele & Bastion', 'Tunnels & Bastion'],
  ['group-tunnels', 'Tunele & SOCKS5 Proxy', 'Tunnels & SOCKS5 Proxy'],
]) {
  const original = { id, name: pl, parentId: null, color: '#123456' };
  const translated = localizeStarterGroup(original, english);
  assert.deepEqual(translated, { ...original, name: en });
  assert.equal(original.name, pl); // Display translation never mutates stored data.
  assert.equal(localizeStarterGroup(translated, key => key).name, pl);
  const custom = { ...original, name: 'My Production Servers' };
  assert.equal(localizeStarterGroup(custom, english), custom);
  const userGroup = { ...original, id: 'user-created' };
  assert.equal(localizeStarterGroup(userGroup, english), userGroup);
}
console.log('Starter group translations, language switching, and custom-name preservation passed.');
