// The learning path's state logic, without a browser: static/learn.js (the
// progress store, unlocking, the paste check) and the trail layout in
// static/learn-trail.js. No Node needed; any JS shell with ES modules runs it.
// From the repository root, on macOS:
//
//   /System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc -m tests/learn/state.test.mjs
//
// Prints one line per check and "learn state: N checks, 0 failed"; a failed
// check throws, so the shell exits non-zero.

import { layout } from '../../static/learn-trail.js';

const say = typeof print === 'function' ? print : console.log;
load('static/learn.js');   // a classic script: with no document it sets globalThis.PELearnCore
const L = globalThis.PELearnCore;

let n = 0;
function check(what, ok) {
  n++;
  if (!ok) throw new Error('FAIL ' + what);
  say('ok   ' + what);
}
const eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// --- reading the store ---
check('garbage reads as empty', eq(L.parse('not json'), { done: {} }));
check('null reads as empty', eq(L.parse(null), { done: {} }));
check('the old shape (string date) reads as self',
  eq(L.parse('{"done":{"fuse":"2026-12-01T10:00:00Z"}}'), { done: { fuse: { at: '2026-12-01T10:00:00Z', level: 'self' } } }));
check('the new shape round-trips',
  eq(L.parse('{"done":{"fuse":{"at":"t","level":"verified"}}}'), { done: { fuse: { at: 't', level: 'verified' } } }));
check('an unknown level is dropped, not trusted',
  eq(L.parse('{"done":{"fuse":{"at":"t","level":"gold"}}}'), { done: {} }));
check('old and new shapes mix',
  eq(L.parse('{"done":{"a":"t1","b":{"at":"t2","level":"verified"}}}'), { done: { a: { at: 't1', level: 'self' }, b: { at: 't2', level: 'verified' } } }));

// --- unlocking ---
const empty = { done: {} };
check('no prerequisites: open', L.stateOf(empty, 'fuse', []) === 'open');
check('an unmet prerequisite: locked', L.stateOf(empty, 'optimize', ['fuse']) === 'locked');
const selfDone = L.mark(empty, 'fuse', 'self', 't');
check('self marks silver', L.stateOf(selfDone, 'fuse', []) === 'self');
check('self unlocks the next', L.stateOf(selfDone, 'optimize', ['fuse']) === 'open');
const gold = L.mark(empty, 'fuse', 'verified', 't');
check('verified marks gold', L.stateOf(gold, 'fuse', []) === 'verified');
check('verified unlocks the next', L.stateOf(gold, 'optimize', ['fuse']) === 'open');
check('two prerequisites, one met: locked', L.stateOf(gold, 'x', ['fuse', 'optimize']) === 'locked');
check('"I did it" after gold keeps gold', L.mark(gold, 'fuse', 'self', 't2').done.fuse.level === 'verified');
check('gold after silver upgrades', L.mark(selfDone, 'fuse', 'verified', 't2').done.fuse.level === 'verified');
check('undo removes either level', eq(L.unmark(gold, 'fuse'), { done: {} }));
check('mark does not change its input', eq(empty, { done: {} }));
check('an old-shape store upgrades on write',
  eq(L.mark(L.parse('{"done":{"a":"t1"}}'), 'b', 'self', 't2'), { done: { a: { at: 't1', level: 'self' }, b: { at: 't2', level: 'self' } } }));

// --- the paste check ---
const want = '✓ Optimized in <n> ms';
check('exact: the same line matches', L.matchLine(want, 'exact', want).ok);
check('exact: surrounding whitespace does not matter', L.matchLine('  ' + want, 'exact', '\t' + want + '  ').ok);
check('exact: any line of a pasted block', L.matchLine(want, 'exact', '🔧 LOOM Optimizer v1\r\n' + want + '\n').ok);
check('exact: one character off fails', !L.matchLine(want, 'exact', '✓ Optimized in <n> s').ok);
check('exact: a fragment of the line fails', !L.matchLine(want, 'exact', 'Optimized in').ok);
check('exact: the line inside a longer line fails', !L.matchLine(want, 'exact', 'log: ' + want).ok);
check('exact: empty paste fails', !L.matchLine(want, 'exact', '').ok);
check('no expected line: cannot check', L.matchLine('', 'exact', 'x').error === 'no expected line');
const pat = '✓ Optimized in \\d+ ms';
check('regex: a varying value matches', L.matchLine(pat, 'regex', '✓ Optimized in 42 ms').ok);
check('regex: whole line only', !L.matchLine(pat, 'regex', '✓ Optimized in 42 ms, twice').ok);
check('regex: alternation stays inside the anchors', !L.matchLine('a|b', 'regex', 'xa').ok && L.matchLine('a|b', 'regex', 'b').ok);
check('regex: a wrong value fails', !L.matchLine(pat, 'regex', '✓ Optimized in many ms').ok);
check('regex: a bad pattern reports, never matches', L.matchLine('(', 'regex', '(').error !== undefined);

// --- trail layout along `after` ---
const chain = layout([{ id: 'fuse', after: [] }, { id: 'optimize', after: ['fuse'] }, { id: 'transcode', after: ['optimize'] }]);
check('a chain: one column per step', chain.fuse[0] === 0 && chain.optimize[0] === 1 && chain.transcode[0] === 2);
const adjacent = (a, b) => {
  const dq = b[0] - a[0], dr = b[1] - a[1];
  return [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]].some(([q, r]) => q === dq && r === dr);
};
check('a chain: each step touches the one before (a honeycomb trail)', adjacent(chain.fuse, chain.optimize) && adjacent(chain.optimize, chain.transcode));
const fan = layout([{ id: 'a', after: [] }, { id: 'b', after: ['a'] }, { id: 'c', after: ['a'] }, { id: 'd', after: ['b', 'c'] }]);
check('a fan: siblings share a column on different rows', fan.b[0] === 1 && fan.c[0] === 1 && fan.b[1] !== fan.c[1]);
check('a join waits for its deepest prerequisite', fan.d[0] === 2);
const loop = layout([{ id: 'a', after: ['b'] }, { id: 'b', after: ['a'] }]);
check('a cycle does not hang the layout', loop.a !== undefined && loop.b !== undefined);

say('learn state: ' + n + ' checks, 0 failed');
