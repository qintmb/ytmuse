import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const rootCargo = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8');
const tuiCargo = readFileSync(new URL('../apps/ytune-tui/Cargo.toml', import.meta.url), 'utf8');
const readme = readFileSync(new URL('../README.md', import.meta.url), 'utf8');

assert.match(tuiCargo, /name = "ytmuse-tui"/);
assert.match(tuiCargo, /name = "ytmuse"/);
assert.match(readme, /ytmuse/);

console.log('ytmuse baseline checks passed');
