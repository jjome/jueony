// Rewrites build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json to list every engine/patches/*.patch.
// Only run after confirming the pinned sources equal base + all patches (procedure: docs/native-rust-handoff-20261202.md).
// Keeps the existing record's patch order convention and recomputes sourceId the way
// scripts/Build-DocumentEngine.ps1 does: SHA-256 of baseCommit + compressed patch JSON + the two
// script hashes (upper-case hex), first 16 lower-case hex characters.
import fs from 'node:fs'; import crypto from 'node:crypto'; import path from 'node:path';
const root = process.argv[2]; const rec = path.join(root, 'build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json');
const sha = b => crypto.createHash('sha256').update(b).digest('hex');
const old = JSON.parse(fs.readFileSync(rec, 'utf8').replace(/^﻿/, ''));
const names = fs.readdirSync(path.join(root, 'engine/patches')).filter(n => n.endsWith('.patch'));
const oldNames = old.patches.map(p => p.name);
const ordinal = [...oldNames].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const culture = [...oldNames].sort((a, b) => a.localeCompare(b, 'en', { sensitivity: 'base' }));
const conv = JSON.stringify(oldNames) === JSON.stringify(culture) ? 'culture' : JSON.stringify(oldNames) === JSON.stringify(ordinal) ? 'ordinal' : 'unknown';
const sorted = conv === 'culture' ? names.sort((a, b) => a.localeCompare(b, 'en', { sensitivity: 'base' })) : names.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const patches = sorted.map(n => ({ name: n, sha256: sha(fs.readFileSync(path.join(root, 'engine/patches', n))) }));
const s1 = sha(fs.readFileSync(path.join(root, 'scripts/Build-DocumentEngine.ps1'))).toUpperCase();
const s2 = sha(fs.readFileSync(path.join(root, 'scripts/build-document-engine-wsl.sh'))).toUpperCase();
const sourceId = sha(Buffer.from(old.baseCommit + JSON.stringify(patches) + s1 + s2, 'utf8')).slice(0, 16);
const out = { patches, baseCommit: old.baseCommit, sourceId };
fs.copyFileSync(rec, rec + '.before-stamp');
fs.writeFileSync(rec, JSON.stringify(out, null, 2).replace(/\n/g, '\r\n') + '\r\n');
console.log(`order=${conv} before=${oldNames.length} after=${patches.length} sourceId ${old.sourceId} -> ${sourceId}`);
