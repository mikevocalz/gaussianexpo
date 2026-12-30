// Fails unless every export of the built package has JSDoc, on itself and on each member, and an
// entry in docs/api-reference.md. Run after `npm run build`; it reads the emitted declarations,
// whose layout tsc normalizes.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const root = join(dirname(new URL(import.meta.url).pathname), '..');
const reference = readFileSync(join(root, 'docs/api-reference.md'), 'utf8');
const problems = [];

function declarations(from) {
  const path = join(root, 'lib', `${from.replace(/^\.\//, '')}.d.ts`);
  if (!existsSync(path)) throw new Error(`${path} is missing; run npm run build first`);
  return readFileSync(path, 'utf8').split('\n');
}

const documented = (lines, index) => {
  let above = index - 1;
  while (above >= 0 && lines[above].trim().startsWith('@')) above -= 1;
  return above >= 0 && lines[above].trim().endsWith('*/');
};

const exports = [];
for (const line of readFileSync(join(root, 'lib/index.d.ts'), 'utf8').split('\n')) {
  const match = /^export (?:type )?\{ ([^}]+) \} from '([^']+)';$/.exec(line);
  if (!match) continue;
  for (const name of match[1].split(',').map((n) => n.trim().replace(/^type /, ''))) exports.push({ name, from: match[2] });
}
if (exports.length === 0) problems.push('lib/index.d.ts re-exports nothing');

for (const { name, from } of exports) {
  const lines = declarations(from);
  const start = lines.findIndex((l) =>
    new RegExp(`^export (?:declare )?(?:abstract )?(?:interface|type|class|const|function|enum) ${name}\\b`).test(l));
  if (start < 0) {
    problems.push(`${name}: no declaration in ${from}`);
    continue;
  }
  if (!documented(lines, start)) problems.push(`${name}: no JSDoc`);
  if (lines[start].trimEnd().endsWith('{')) {
    for (let i = start + 1; i < lines.length && lines[i] !== '}'; i += 1) {
      const member = /^ {4}(?:static |readonly )*['"]?([\w-]+)['"]?\??[(:<]/.exec(lines[i]);
      if (member && !documented(lines, i)) problems.push(`${name}.${member[1]}: no JSDoc`);
    }
  }
  if (!new RegExp(`\`[^\`\\n]*\\b${name}\\b[^\`\\n]*\`|^#+ .*\\b${name}\\b`, 'm').test(reference)) problems.push(`${name}: not in docs/api-reference.md`);
}

if (problems.length > 0) {
  console.error(problems.join('\n'));
  process.exit(1);
}
console.log(`${exports.length} exports documented`);
