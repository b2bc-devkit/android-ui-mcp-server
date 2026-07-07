import asar from '@electron/asar';
const buf = asar.extractFile('release/win-unpacked/resources/app.asar', 'electron/launcher.cjs');
const s = buf.toString('utf8');
console.log('deleteStalePortFile:', s.includes('deleteStalePortFile'));
console.log('isPortReachable:', s.includes('isPortReachable'));
console.log("net require:", s.includes("require('node:net')"));
console.log('deleteStalePortFile call in bootstrap:', s.includes('deleteStalePortFile();'));
