# Database Tag Filter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The database filter popover becomes a searchable, multi-select list of the database's tags; a row passes when it carries any checked tag of a property.

**Architecture:** One new filter operator, `anyOf`, with an option-id list (`values`), stored per view like every other filter. Pure functions in `src/utils/database.ts` compute what the popover shows and the next `filters` after a toggle; a new `TagFilter` component renders them inside the existing `Popover` of `ViewToolbar`.

**Tech Stack:** React 19, Tailwind 4 + daisyUI 5, `node:test`. No new dependency, no Rust change, no migration.

**Spec:** `docs/superpowers/specs/2026-12-01-database-tag-filter-design.md`

## Global Constraints

- Branch `feature/find-in-page` (the user asked for this work on the current branch). Commits: `<prefix>: <subject>`.
- Run `node`/`yarn` through mise.
- "Tags" are the options of `select` and `multiSelect` properties. The old `tags` property type is not listed.
- Inside one property: any checked tag passes. Across properties and with other filters: all must pass.
- Stored filters keep their meaning. A filter this UI cannot edit stays applied and is shown with a remove button.
- An unknown operator still passes every row (existing rule); deleted option ids in `values` are ignored.
- Colors from existing tokens only; strings in `src/shared/i18n/{en,ko}.ts` under `database`; rows are real checkboxes with accessible names.
- Follow `docs/agents/conventions/` and `docs/agents/libs/`.

## Review Focus

1. A view imported from Notion with two `contains` filters on the same tag column: both show checked, rows are still "both tags" until a box is toggled, then they become one `anyOf` filter. → Task 1 test.
2. An option deleted after it was checked: the row list must not go empty because of a dead id. → Task 1 test.
3. A database with no select/multi-select property, or with options but none matching the search text: an explanatory line, not an empty box. → Task 2 step 4.
4. Ninety tags: the list scrolls inside the popover; the search field and the popover stay on screen. → Task 2 step 4.
5. Typing Korean in the tag search must not lose characters (the field keeps its own state; nothing is saved per keystroke). → Task 2 step 4.

---

### Task 1: `anyOf` and the tag-filter model

**Files:**
- Modify: `src/utils/database.ts`
- Test: `src/utils/database.test.ts`

**Interfaces — Produces:**
- `Filter` gains `values?: string[]`; `FilterOp` gains `'anyOf'`; `opsFor('select' | 'multiSelect')` includes `'anyOf'`.
- `interface TagFacet { propertyId: string; propertyName: string; optionId: string; name: string; color: string; selected: boolean; count: number }`
- `tagFacets(db: DatabaseDef, view: ViewDef, rows: RowLike[]): TagFacet[]` — every option of every select/multiSelect property, in property then option order. `selected`: named by an `anyOf` filter's `values`, or by a `contains` (multiSelect) / `is` (select) filter's `value`, on that property. `count`: rows whose cell holds the option.
- `toggleTag(db: DatabaseDef, view: ViewDef, propertyId: string, optionId: string): Filter[]` — the next `filters`: that property's tag filters (the three kinds above) are replaced by one `anyOf` filter holding the selected ids in option order, at the position of the first one replaced (appended if there was none), or by nothing when no id is left. Every other filter is untouched.
- `clearTags(db: DatabaseDef, view: ViewDef): Filter[]` — `filters` without any tag filter.
- `otherFilters(db: DatabaseDef, view: ViewDef): { index: number; filter: Filter; property: PropertyDef }[]` — filters on an existing property that are not tag filters, with their index in `view.filters`.

- [ ] **Step 1: Write the failing tests** in `database.test.ts`, with the file's fixtures (`db`, `rows`, `view`, `filtered`, `ids`; `kinds` options `a`/`b`, `status` options `todo`/`done`):

```ts
const anyOf = (propertyId: string, values: string[]) =>
  ids(applyView(rows, db, view({ filters: [{ propertyId, op: 'anyOf', values }] }), ctx));

test('anyOf keeps rows that hold any of the options', () => {
  assert.deepEqual(anyOf('kinds', ['b']), ['r2']);
  assert.deepEqual(anyOf('kinds', ['a', 'b']), ['r1', 'r2']); // r1 holds a (see fixtures)
  assert.deepEqual(anyOf('status', ['todo', 'done']), ['r1', 'r2', 'r3']);
  // Nothing chosen, or only options that no longer exist: no filter at all.
  assert.deepEqual(anyOf('kinds', []), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(anyOf('kinds', ['gone']), ['r1', 'r2', 'r3', 'r4']);
  assert.deepEqual(anyOf('kinds', ['gone', 'b']), ['r2']);
});

test('anyOf on one property and another filter both have to match', () => {
  const both = view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['a', 'b'] }, { propertyId: 'status', op: 'anyOf', values: ['done'] }] });
  assert.deepEqual(ids(applyView(rows, db, both, ctx)), ['r2']);
});

test('tagFacets lists select and multi-select options with what is checked and how many rows hold each', () => {
  const facets = tagFacets(db, view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['b'] }, { propertyId: 'status', op: 'is', value: 'done' }] }), rows);
  assert.deepEqual(facets.map((f) => [f.propertyId, f.optionId, f.selected, f.count]), [
    ['status', 'todo', false, <rows with todo>], ['status', 'done', true, 2],
    ['kinds', 'a', false, <rows with a>], ['kinds', 'b', true, 1],
  ]);
});

test('toggleTag folds a property’s tag filters into one anyOf and leaves the rest alone', () => {
  const start = view({ filters: [
    { propertyId: 'note', op: 'isNotEmpty' },
    { propertyId: 'kinds', op: 'contains', value: 'a' },
    { propertyId: 'kinds', op: 'contains', value: 'b' },
  ] });
  // Unchecking b: the two imported filters become one.
  assert.deepEqual(toggleTag(db, start, 'kinds', 'b'), [{ propertyId: 'note', op: 'isNotEmpty' }, { propertyId: 'kinds', op: 'anyOf', values: ['a'] }]);
  // Checking in another property appends.
  assert.deepEqual(toggleTag(db, start, 'status', 'done').at(-1), { propertyId: 'status', op: 'anyOf', values: ['done'] });
  // Unchecking the last one removes the filter.
  assert.deepEqual(toggleTag(db, view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['a'] }] }), 'kinds', 'a'), []);
  // Values keep option order, not click order.
  assert.deepEqual(toggleTag(db, view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['b'] }] }), 'kinds', 'a'), [{ propertyId: 'kinds', op: 'anyOf', values: ['a', 'b'] }]);
});

test('clearTags removes tag filters only; otherFilters lists the rest with their index', () => {
  const v = view({ filters: [{ propertyId: 'kinds', op: 'anyOf', values: ['a'] }, { propertyId: 'note', op: 'contains', value: 'x' }, { propertyId: 'status', op: 'is', value: 'done' }, { propertyId: 'kinds', op: 'notContains', value: 'a' }, { propertyId: 'gone', op: 'is', value: 'x' }] });
  assert.deepEqual(clearTags(db, v).map((f) => f.op), ['contains', 'notContains', 'is']);
  assert.deepEqual(otherFilters(db, v).map((f) => [f.index, f.filter.op]), [[1, 'contains'], [3, 'notContains']]);
});
```

Replace the `<rows with …>` placeholders with the counts read from the `rows` fixture before running, and adjust the `anyOf('kinds', ['a','b'])` expectation to the fixture.

- [ ] **Step 2: Run** `mise exec -- yarn test` — Expected: FAIL (missing exports).
- [ ] **Step 3: Implement** the Interfaces above. `clearTags` keeps a filter on a property that no longer exists (it is inert and not this function's to drop).
- [ ] **Step 4: Run** `mise exec -- yarn test` — Expected: PASS, including every existing database test.
- [ ] **Step 5: Commit** `feat: anyOf filter — a row passes when it holds any of the chosen options`

---

### Task 2: Tag filter popover

**Files:**
- Create: `src/domain/pages/components/database/TagFilter.tsx`
- Modify: `src/domain/pages/components/database/ViewToolbar.tsx` (filter popover body → `TagFilter`; new prop `rows: RowLike[]`; delete the filter-row code and what only it used)
- Modify: `src/domain/pages/components/database/DatabaseView.tsx` (pass `allRows`)
- Modify: `src/shared/i18n/en.ts`, `ko.ts`
- Modify: `docs/ui-scenarios/14-databases.md`

**Interfaces:**
- Consumes: `tagFacets`, `toggleTag`, `clearTags`, `otherFilters`, `TagFacet` from Task 1.
- Produces: `TagFilter(props: { db: DatabaseDef; view: ViewDef; rows: RowLike[]; onChange: (filters: Filter[]) => void })`.

- [ ] **Step 1: Strings** under `database` (remove keys that end up unused):

| key | en | ko |
|---|---|---|
| `tagSearch` | `Search tags` | `태그 검색` |
| `tagsSelected` | ``(count) => `Selected · ${count}` `` | ``(count) => `선택됨 · ${count}` `` |
| `clearTags` | `Clear all` | `모두 지우기` |
| `noTags` | `This database has no tags yet.` | `이 데이터베이스에는 태그가 없어요.` |
| `noTagMatch` | `No matching tags.` | `일치하는 태그가 없어요.` |
| `ops.anyOf` | `is any of` | `다음 중 하나` |

- [ ] **Step 2: Write `TagFilter`** (mockup C in the spec):
  - Top: a full-width text field (`aria-label` and placeholder `tagSearch`, own state, case-insensitive match on the option name).
  - Then `otherFilters` rows: `property name · operator label · value` (an option id shown by its name) as muted text with a remove button (`removeFilter`); they are not editable.
  - Then, when anything is checked: a header `tagsSelected(n)` with a `clearTags` button on its right, and the checked facets.
  - Then one group per property that still has unchecked facets, headed by the property name: the unchecked facets in option order.
  - A facet row is a `<label>` 32px high holding a native checkbox (same classes as the checkbox in this toolbar's Properties popover), the tag as a chip in its color (`tagStyle`), and the count right-aligned in `text-muted tabular-nums`. The search text narrows both the checked and the unchecked rows.
  - The rows live in a `max-h-[320px] overflow-y-auto` box; the search field stays above it.
  - `noTags` when the database has no facet at all; `noTagMatch` when the search hides every row.
- [ ] **Step 3: Wire it**: the popover's count is checked facets + `otherFilters`; `onChange` → `onViewChange({ filters })`.
- [ ] **Step 4: Five checks**, then the running app in light/dark and ko/en: check and uncheck tags in one and in two properties and watch the rows; search a tag in Korean; a database without tags; a property with many options scrolls; reload and the selection is still there; a list and a board view filter the same way.
- [ ] **Step 5: Commit** `feat: the database filter is a list of tags — check several, rows with any of them stay`
