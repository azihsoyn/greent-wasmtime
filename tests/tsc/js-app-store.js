// A small state container with middleware, selectors, undo and a text view.
const { EventEmitter } = require('events'); const assert = require('assert');
const compose = (...fs) => fs.reduceRight((next, f) => f(next));
function combine(reducers) { const keys = Object.keys(reducers); return (state = {}, action) => { let changed = false; const next = {}; for (const k of keys) { next[k] = reducers[k](state[k], action); changed = changed || next[k] !== state[k]; } return changed ? next : state; }; }
function createStore(reducer, ...middleware) {
  let state = reducer(undefined, { type: '@@init' }); const bus = new EventEmitter();
  const store = { getState: () => state, subscribe(f) { bus.on('change', f); return () => bus.off('change', f); }, dispatch: null };
  const base = action => { const prev = state; state = reducer(state, action); if (prev !== state) bus.emit('change', state, prev, action); return action; };
  store.dispatch = compose(...middleware.map(m => m(store)), base);
  return store;
}
const todos = (state = [], { type, payload }) => { switch (type) { case 'add': return [...state, { id: state.length + 1, done: false, ...payload }]; case 'toggle': return state.map(t => t.id === payload ? { ...t, done: !t.done } : t); case 'clear': return state.some(t => t.done) ? state.filter(t => !t.done) : state; default: return state; } };
const filter = (state = 'all', a) => a.type === 'filter' ? a.payload : state;
const undoable = r => (s = { past: [], now: r(undefined, {}) }, a) => { if (a.type === 'undo') { if (!s.past.length) return s; const [now, ...past] = s.past; return { past, now }; } const now = r(s.now, a); return now === s.now ? s : { past: [s.now, ...s.past].slice(0, 3), now }; };
const thunk = store => next => a => typeof a === 'function' ? a(store.dispatch, store.getState) : next(a);
const log = []; const logger = () => next => a => { log.push(a.type); return next(a); };
const memo = f => { let last, value; return x => x === last ? value : (last = x, memo.misses = (memo.misses || 0) + 1, value = f(x)); };
const store = createStore(undoable(combine({ todos, filter })), thunk, logger);
const visible = memo(({ now: { todos, filter } }) => todos.filter({ all: () => true, open: t => !t.done, done: t => t.done }[filter]));
let changes = 0; const off = store.subscribe((s, p, a) => { changes++; if (a.type === 'filter') console.log('filter', p.now.filter, '=>', s.now.filter); });
store.dispatch({ type: 'add', payload: { text: 'milk' } }); store.dispatch({ type: 'add', payload: { text: 'tea', tags: ['hot'] } });
store.dispatch({ type: 'toggle', payload: 1 }); store.dispatch({ type: 'clear' + 'x' });
const view = s => visible(s).map(({ id, done, text, tags: [t] = ['-'] }) => `[${done ? 'x' : ' '}] ${id} ${text} #${t}`).join('\n');
console.log(view(store.getState())); store.dispatch({ type: 'filter', payload: 'open' }); console.log(view(store.getState())); view(store.getState());
store.dispatch({ type: 'undo' }); store.dispatch({ type: 'undo' }); console.log(view(store.getState())); off(); store.dispatch({ type: 'undo' });
store.dispatch((d, get) => { d({ type: 'add', payload: { text: `n${get().now.todos.length}` } }); }); console.log(changes, log.join(), memo.misses); console.log(store.getState());
try { assert.deepStrictEqual(store.getState().now.todos.map(t => t.text), ['milk', 'n1']); assert.strictEqual(1, 2); } catch (e) { console.log(e.name, e.code); }
