# Find in Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `Cmd+F` on a document page opens a find bar that highlights every match in the editor body and steps through them.

**Architecture:** A pure `findMatches` function finds ranges in a string. A BlockNote extension wraps one ProseMirror plugin that holds the find state (query, matches, current index) and paints inline decorations; it never changes the document. A `FindBar` component drives the plugin through three commands and is rendered by `PageEditor`.

**Tech Stack:** React 19, BlockNote 0.57 (`createExtension`), `prosemirror-state`, `prosemirror-view`, Tailwind 4 + daisyUI 5, `node:test`.

**Spec:** `docs/superpowers/specs/2026-12-01-find-in-page-design.md`

## Global Constraints

- Branch `feature/find-in-page`; PR targets `main`. Commit messages: `<prefix>: <subject>` (`docs/agents/workflow/commit-messages.md`).
- Run every `node`/`yarn` command through mise (`mise exec -- yarn …`).
- Dependencies: add exactly `prosemirror-state` `^1.4.4` and `prosemirror-view` `^1.42.5` (approved by the user 2026-12-01). No others. After `yarn install`, `yarn why prosemirror-view` and `yarn why prosemirror-state` must each show one version.
- Find never changes the document, never adds an undo step, never triggers autosave, and nothing of it reaches the saved file.
- Scope: editor body only. Not the title, row properties, database pages, or blocks without text. No replace, regex, case or whole-word options.
- No hex/rgb in components; no new color tokens. Match = `--tag-yellow-bg` / `--tag-yellow-fg`; current match = `--color-warning` / `--color-warning-content`.
- Every user-visible string lives in `src/shared/i18n/{en,ko}.ts`. Icon-only buttons get an `aria-label`. Keep the `:focus-visible` ring.
- Follow `docs/agents/conventions/` (react-sections, naming, typescript, module-aliases) and `docs/agents/libs/` (i18n, tailwind-daisyui).
- Code and comments in English.

## Review Focus

1. **Korean IME:** `Enter` pressed while a Hangul syllable is still composing must not step to the next match (`isComposing`). Typing `배포` must end with the query `배포`, not a half-composed one. → Task 3 step 5.
2. **Autosave / undo:** typing in the find bar on an untouched page must not save the page or make `Cmd+Z` do anything in the editor. → Task 2 step 5.
3. **Case folding offsets:** a query matched against text containing `İ` (whose lowercase is two code units) must return ranges that index the original text. → Task 1 test.
4. **Code blocks:** a match inside a code block (dark in both themes, syntax-colored spans) must be readable in light and dark. → Task 2 step 4, Task 3 step 5.
5. **Other shortcuts:** `Cmd+F` while the `Cmd+K` search dialog is open does nothing; `Esc` in the find bar closes only the find bar. → Task 3 step 5.

---

### Task 1: `findMatches`

**Files:**
- Create: `src/utils/findMatches.ts`
- Test: `src/utils/findMatches.test.ts`

**Interfaces:**
- Produces: `export interface MatchRange { from: number; to: number }` and `export function findMatches(text: string, query: string): MatchRange[]` — offsets into `text`, in order, non-overlapping, case-insensitive; `[]` for an empty query.

- [ ] **Step 1: Write the failing tests** (same style as `src/utils/outline.test.ts`, import from `./findMatches.ts`)

```ts
test('finds every occurrence, ignoring case', () => {
  assert.deepEqual(findMatches('Deploy, then deploy again', 'DEPLOY'), [
    { from: 0, to: 6 },
    { from: 13, to: 19 },
  ]);
});
test('finds Korean text', () => {
  assert.deepEqual(findMatches('다음 배포 전에 배포', '배포'), [
    { from: 3, to: 5 },
    { from: 9, to: 11 },
  ]);
});
test('an empty query matches nothing', () => {
  assert.deepEqual(findMatches('abc', ''), []);
});
test('matches do not overlap', () => {
  assert.deepEqual(findMatches('aaaa', 'aa'), [
    { from: 0, to: 2 },
    { from: 2, to: 4 },
  ]);
});
test('regex characters in the query are literal', () => {
  assert.deepEqual(findMatches('a.b axb (c)', '.'), [{ from: 1, to: 2 }]);
  assert.deepEqual(findMatches('a.b axb (c)', '(c)'), [{ from: 8, to: 11 }]);
});
test('offsets index the original text when lowercasing changes its length', () => {
  assert.deepEqual(findMatches('İ x', 'x'), [{ from: 2, to: 3 }]);
});
```

- [ ] **Step 2: Run** `mise exec -- yarn test` — Expected: FAIL, cannot find `./findMatches.ts`.
- [ ] **Step 3: Implement** with `text.matchAll(new RegExp(<query with regex characters escaped>, 'gi'))`, not `toLowerCase().indexOf` (that breaks the last test).
- [ ] **Step 4: Run** `mise exec -- yarn test` — Expected: PASS.
- [ ] **Step 5: Commit** `feat: findMatches — case-insensitive ranges of a query in a string`

---

### Task 2: Find extension (plugin, commands, highlight CSS)

**Files:**
- Modify: `package.json`, `yarn.lock` (the two dependencies in Global Constraints)
- Create: `src/domain/pages/components/findExtension.ts`
- Modify: `src/app/globals.css` (editor section, after the code-block rules)
- Modify: `src/domain/pages/components/PageEditor.tsx` (`extensions: [syntaxHighlighter, findExtension]`)

**Interfaces:**
- Consumes: `findMatches`, `MatchRange` from Task 1.
- Produces (all from `findExtension.ts`):
  - `findExtension` — `createExtension({ key: 'find', prosemirrorPlugins: [plugin] })`
  - `interface FindInfo { query: string; total: number; current: number }` — `current` is 1-based, `0` when there is no match
  - `getFindInfo(editor: DamdaEditor): FindInfo`
  - `setFindQuery(editor: DamdaEditor, query: string): void`
  - `stepFind(editor: DamdaEditor, delta: 1 | -1): void`
  - `closeFind(editor: DamdaEditor): void`
  - `DamdaEditor` is the type exported by `editorSchema.ts`.

- [ ] **Step 1: Add the dependencies** — `mise exec -- yarn add prosemirror-state@^1.4.4 prosemirror-view@^1.42.5`, then run both `yarn why` checks from Global Constraints. If either shows two versions, stop and report.

- [ ] **Step 2: Write the plugin.** Decisions:
  - Plugin state: `{ query: string; matches: MatchRange[]; index: number; decorations: DecorationSet }`, `index` is `-1` when there are no matches. `matches` hold document positions.
  - Collecting matches: walk `doc.descendants`; for each `node.isTextblock`, take `node.textBetween(0, node.content.size, undefined, '￼')` (one placeholder character per non-text inline node keeps offsets equal to positions), run `findMatches`, add `pos + 1` to each offset, and return `false` so the walk does not descend. This is what makes a match cross bold/link boundaries inside one block and never cross blocks.
  - `apply`: a transaction with find meta `{ query }` recomputes matches and sets `index` to `0` (or `-1`); meta `{ step }` moves `index` by `step`, wrapping at both ends; otherwise, if `tr.docChanged` and `query` is not empty, recompute matches and clamp `index`; otherwise return the old state.
  - Decorations: `Decoration.inline(from, to, { class })`, class `find-match` for every match and `find-match find-current` for the one at `index`. Exposed through `props.decorations`.
  - Commands dispatch with `editor.transact((tr) => tr.setMeta(findKey, …).setMeta('addToHistory', false))`.
  - `setFindQuery` and `stepFind` then scroll the current match into view: `editor.domElement?.querySelector('.find-current')?.scrollIntoView({ block: 'center', behavior })`, where `behavior` is `'auto'` under `prefers-reduced-motion: reduce` and `'smooth'` otherwise (same test as `handleOutlineSelect` in `PageEditor.tsx`).
  - `closeFind`: read the current match, set the query to `''`, and if there was a current match set the editor selection to a `TextSelection` over it; then `editor.focus()`.

- [ ] **Step 3: Add the CSS** to `globals.css`:

```css
/* Find in page: every match, and the one the find bar is on. Colors are forced because a
   match can sit on syntax-colored spans in a code block, which is dark in both themes. */
.damda-editor .find-match,
.damda-editor .find-match * {
  background-color: var(--tag-yellow-bg);
  color: var(--tag-yellow-fg) !important;
}

.damda-editor .find-current,
.damda-editor .find-current * {
  background-color: var(--color-warning);
  color: var(--color-warning-content) !important;
}
```

- [ ] **Step 4: Register the extension** in `useCreateBlockNote` and run `mise exec -- yarn typecheck && mise exec -- yarn lint` — Expected: both pass.

- [ ] **Step 5: Check it in the running app** (`yarn dotenv -e .env.development.local -- yarn tauri dev`). There is no bar yet, so temporarily call `setFindQuery(editor, '<a word on the page>')` from a `useEffect` in `LoadedEditor`. Confirm: matches are painted, including one inside a code block and one that is half bold; the page file's modified time does not change (no autosave); `Cmd+Z` in the editor does nothing. If a meta-only transaction does trigger `onChange`, guard `handleChange` so it ignores transactions that did not change the document, and say so in the commit body. Remove the temporary call.

- [ ] **Step 6: Commit** `feat: find extension — highlights matches in the editor without touching the document`

---

### Task 3: Find bar, shortcut, strings, UI scenario

**Files:**
- Create: `src/domain/pages/components/FindBar.tsx`
- Modify: `src/domain/pages/components/PageEditor.tsx` (state, `Cmd+F` listener, render)
- Modify: `src/shared/i18n/en.ts`, `src/shared/i18n/ko.ts` (under `editor`)
- Modify: `docs/ui-scenarios/09-editor.md` (one find scenario, in that file's existing format)

**Interfaces:**
- Consumes: `getFindInfo`, `setFindQuery`, `stepFind`, `closeFind`, `DamdaEditor` from Task 2.
- Produces: `export default function FindBar(props: { editor: DamdaEditor; initialQuery: string; focusTick: number; onClose: () => void })`.

- [ ] **Step 1: Add the strings** (same keys in both files):

| key | en | ko |
|---|---|---|
| `editor.find` | `Find in page` | `페이지에서 찾기` |
| `editor.findPrevious` | `Previous match` | `이전 결과` |
| `editor.findNext` | `Next match` | `다음 결과` |
| `editor.findClose` | `Close find` | `찾기 닫기` |
| `editor.findNone` | `No results` | `결과 없음` |

`editor.find` is both the input's placeholder and its `aria-label`.

- [ ] **Step 2: Write `FindBar`.** Decisions:
  - Layout, left to right: search icon, text input, count, divider, previous, next, close. Card: `bg-card border-base-300 border rounded-xl shadow-lg motion-safe:animate-pop pointer-events-auto`, about 300px wide. Icons the way the other components in this folder draw theirs (inline SVG, `aria-hidden`).
  - The input holds its own `query` state, starting at `initialQuery`; every change calls `setFindQuery`. On mount, and whenever `focusTick` changes, focus the input and select its text. On mount with a non-empty `initialQuery`, call `setFindQuery` once.
  - Count: `{current} / {total}` with `tabular-nums` in `text-muted`; `t.editor.findNone` when the query is not empty and `total` is `0`; nothing when the query is empty. The count sits in an `aria-live="polite"` element.
  - The count must follow edits made in the document while the bar is open: re-read `getFindInfo(editor)` after each own command and on editor changes (`useEditorChange` from `@blocknote/react`, or `editor.onChange`; check the 0.57 docs with `ctx7` for which one returns an unsubscribe).
  - Keys on the input: `Enter` → `stepFind(editor, 1)`, `Shift+Enter` → `stepFind(editor, -1)`, both ignored while `e.nativeEvent.isComposing`; `Escape` → `closeFind(editor)` then `onClose()`, with `stopPropagation`. Previous/next buttons are disabled when `total` is `0`.
  - Unmounting for any reason clears the highlights (`setFindQuery(editor, '')` in the effect cleanup is not needed when the editor itself unmounts; do not call into a destroyed editor).

- [ ] **Step 3: Wire it into `LoadedEditor`.**
  - State: `find?: { initialQuery: string; focusTick: number }`.
  - A `window` `keydown` listener: `e.metaKey && !e.shiftKey && !e.altKey && (e.key === 'f' || e.code === 'KeyF')` and `!useStore.getState().search` → `preventDefault`, open the bar with `initialQuery = editor.getSelectedText()` when that is non-empty and has no line break, or bump `focusTick` if already open.
  - Render: one container `pointer-events-none sticky bottom-4 flex flex-col items-center gap-2` replacing the bookmark offer's wrapper; the bookmark offer first, the find bar under it.

- [ ] **Step 4: Run the five checks** — `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `mise exec -- yarn test`, `mise exec -- yarn typecheck`, `mise exec -- yarn lint` — Expected: all pass.

- [ ] **Step 5: Check it in the running app**, in light and dark and in 한국어 and English:
  - `Cmd+F` opens the bar with focus in the input; with text selected in the body, the input starts with that text; `Cmd+F` again selects the input's text. Also works with the Korean input source active.
  - Typing `배포` with the Korean IME gives the query `배포`; `Enter` while a syllable is composing does not step.
  - `Enter` / `Shift+Enter` / the two buttons step and wrap; the current match is centered; the count reads `2 / 3`; a query with no match shows the "no results" text.
  - A match inside a code block is readable in both themes.
  - Editing the body while the bar is open updates highlights and count.
  - `Esc` closes the bar, removes the highlights, and leaves the cursor on the last current match. The `Cmd+K` dialog does not close or open because of it.
  - `Cmd+F` does nothing on a database page and while the `Cmd+K` dialog is open.
  - Switching tabs closes the bar; coming back shows no leftover highlights.
  - Pasting a URL into an empty paragraph while the bar is open shows the bookmark offer above the bar.
  - The page file is not rewritten by finding alone.

- [ ] **Step 6: Commit** `feat: Cmd+F finds text in the open page — a bar at the bottom steps through highlighted matches`

---

### After the tasks

Whole-branch review, then the `better-interface` review scoped to `FindBar` and the highlight styles (AGENTS.md, "Before finishing a branch"), then `superpowers:finishing-a-development-branch`.
