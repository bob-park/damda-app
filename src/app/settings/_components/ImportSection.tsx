import { useEffect, useRef, useState } from 'react';

import type { ImportItem } from '@/domain/notion/apis/notion.dto';
import { useNotionImport, useNotionRoots } from '@/domain/notion/queries/notion';
import { useWorkspaces } from '@/domain/workspaces/queries/workspaces';
import type { AppError } from '@/shared/api/common.dto';
import Button from '@/shared/components/settings/Button';
import SettingRow from '@/shared/components/settings/SettingRow';
import SettingSection from '@/shared/components/settings/SettingSection';
import Switch from '@/shared/components/settings/Switch';
import { useI18n } from '@/shared/providers/i18n/I18nProvider';

import cx from 'classnames';

const FIELD = 'border-base-300 bg-base-100 placeholder:text-muted min-w-0 rounded-xl border px-3 py-2';

type StepState = 'done' | 'now' | 'stopped' | 'waiting';

/** One step of the import: a mark for its state, then its words. */
function Step({ state, children }: { state: StepState; children: React.ReactNode }) {
  return (
    <li
      aria-current={state === 'now' ? 'step' : undefined}
      className={cx('flex items-center gap-2', state === 'waiting' ? 'text-muted' : 'text-base-content')}
    >
      <span
        aria-hidden="true"
        className={cx('flex size-4 shrink-0 items-center justify-center rounded-full border-2 text-[10px]', {
          'border-primary bg-primary text-primary-content': state === 'done',
          'border-primary border-t-transparent motion-safe:animate-spin': state === 'now',
          'border-error bg-error text-error-content': state === 'stopped',
          'border-base-300': state === 'waiting',
        })}
      >
        {state === 'done' ? '✓' : state === 'stopped' ? '!' : ''}
      </span>
      <span className={cx({ 'font-semibold': state === 'now' })}>{children}</span>
    </li>
  );
}

/** Brings pages and databases over from Notion. The token stays in this component's state. */
export default function ImportSection() {
  // ref
  const resultRef = useRef<HTMLDivElement>(null);

  // state
  const [token, setToken] = useState('');
  const [chosen, setChosen] = useState<string[]>([]);
  const [workspaceId, setWorkspaceId] = useState<string>();
  const [overwriteEdited, setOverwriteEdited] = useState(false);
  // How many pages and databases the running (or last) import started from.
  const [startedWith, setStartedWith] = useState<number>();

  // hooks
  const { t } = useI18n();

  // queries
  const { workspaces } = useWorkspaces();
  const {
    findRoots,
    roots,
    error: findError,
    isLoading: isFinding,
  } = useNotionRoots({
    onSuccess: (found) => setChosen(found.map((root) => root.id)),
  });
  const { startImport, cancelImport, progress, report, error: startError, isRunning } = useNotionImport();

  const target = workspaceId ?? workspaces[0]?.id;
  // A wrong or expired token is the one failure worth its own words.
  const explain = (error: AppError) =>
    error.message.startsWith('401') ? t.importer.badToken : `${t.importer.failed} (${error.message})`;

  // useEffect
  useEffect(() => {
    // The result appears below the fold of this small window: bring it into view.
    if (report) {
      resultRef.current?.scrollIntoView({ block: 'nearest' });
    }
  }, [report]);

  // Where the import stands. When it has finished well, everything found was done.
  const finishedWell = report !== undefined && !report.cancelled && !report.error;
  const done = finishedWell ? (progress?.found ?? report.pages) : (progress?.done ?? 0);
  // Before the first report, what the import started from is what has been found.
  const found = progress?.found ?? Math.max(done, startedWith ?? 0);

  // handle
  const handleImport = () => {
    if (roots && target) {
      setStartedWith(chosen.length);
      startImport({
        token,
        workspaceId: target,
        roots: roots.filter((root) => chosen.includes(root.id)),
        overwriteEdited,
      });
    }
  };

  const list = (items: ImportItem[], word: (item: ImportItem) => string, lang?: string) => (
    <ul lang={lang} className="text-muted mt-1 text-[12px] break-words select-text">
      {items.map((item, i) => (
        <li key={i} className="py-0.5">
          <span className="text-base-content">{item.page || t.pages.untitled}</span> · {word(item)}
        </li>
      ))}
    </ul>
  );

  return (
    <>
      <SettingSection>
        <div className="py-3">
          <h3 className="font-semibold">{t.importer.title}</h3>
          <ol className="text-muted mt-1 list-decimal pl-4 text-[12px]">
            {t.importer.steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          <form
            className="mt-3 flex gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              findRoots(token);
            }}
          >
            <input
              type="password"
              aria-label={t.importer.token}
              placeholder={t.importer.token}
              autoComplete="off"
              spellCheck={false}
              className={`${FIELD} flex-1`}
              value={token}
              disabled={isRunning}
              onChange={(e) => setToken(e.target.value)}
            />
            <Button type="submit" disabled={!token.trim() || isFinding || isRunning}>
              {isFinding ? t.importer.finding : t.importer.find}
            </Button>
          </form>
          {findError && (
            <p role="alert" className="text-error mt-2 text-[12px] break-words">
              {explain(findError)}
            </p>
          )}
        </div>
      </SettingSection>
      {roots && (
        <SettingSection>
          {roots.length === 0 ? (
            <p className="text-muted py-3 text-[12px]">{t.importer.nothingFound}</p>
          ) : (
            <fieldset className="border-divider min-w-0 border-b py-3" disabled={isRunning}>
              <legend className="font-semibold">{t.importer.choose}</legend>
              <button
                type="button"
                className="text-primary hover:bg-accent-subtle mt-1 cursor-pointer rounded-md px-1.5 py-0.5 text-[12px] font-semibold"
                onClick={() => setChosen(chosen.length === roots.length ? [] : roots.map((root) => root.id))}
              >
                {chosen.length === roots.length ? t.importer.deselectAll : t.importer.selectAll}
              </button>
              <ul>
                {roots.map((root) => (
                  <li key={root.id}>
                    <label className="flex cursor-pointer items-center gap-2 py-1">
                      <input
                        type="checkbox"
                        className="accent-primary size-4 shrink-0"
                        checked={chosen.includes(root.id)}
                        onChange={(e) =>
                          setChosen(e.target.checked ? [...chosen, root.id] : chosen.filter((id) => id !== root.id))
                        }
                      />
                      <span aria-hidden="true" className="w-4 shrink-0 text-center">
                        {root.icon ?? ''}
                      </span>
                      <span className="min-w-0 flex-1 break-words">{root.title || t.pages.untitled}</span>
                      <small className="text-muted shrink-0 text-[11px]">{t.importer.kinds[root.kind]}</small>
                    </label>
                  </li>
                ))}
              </ul>
            </fieldset>
          )}
          {roots.length > 0 && (
            <>
              <SettingRow label={t.importer.into}>
                <select
                  aria-label={t.importer.into}
                  className={FIELD}
                  value={target}
                  disabled={isRunning}
                  onChange={(e) => setWorkspaceId(e.target.value)}
                >
                  {workspaces.map((workspace) => (
                    <option key={workspace.id} value={workspace.id}>
                      {workspace.name}
                    </option>
                  ))}
                </select>
              </SettingRow>
              <SettingRow label={t.importer.overwrite} hint={t.importer.overwriteHint}>
                <Switch
                  ariaLabel={t.importer.overwrite}
                  checked={overwriteEdited}
                  disabled={isRunning}
                  onChange={setOverwriteEdited}
                />
              </SettingRow>
              {(isRunning || (report && startedWith !== undefined)) && (
                <div className="border-divider border-b py-3">
                  <div className="flex items-center justify-between gap-2">
                    {isRunning && <h3 className="font-semibold">{t.importer.importing}</h3>}
                    {isRunning && <Button onClick={cancelImport}>{t.importer.cancel}</Button>}
                  </div>
                  <ol className="mt-2.5 flex flex-col gap-1.5 text-[12px]">
                    <Step state="done">{t.importer.stepCheck(startedWith ?? 0)}</Step>
                    <Step state={isRunning ? 'now' : finishedWell ? 'done' : 'stopped'}>
                      {t.importer.stepImport}{' '}
                      <span className="tabular-nums">
                        {done} / {found}
                      </span>
                      {isRunning && <span className="text-muted font-normal"> · {t.importer.stillFinding}</span>}
                    </Step>
                    <Step state={finishedWell ? 'done' : 'waiting'}>{t.importer.stepFinish}</Step>
                  </ol>
                  <div
                    role="progressbar"
                    aria-label={t.importer.stepImport}
                    aria-valuemin={0}
                    aria-valuemax={found}
                    aria-valuenow={done}
                    className="bg-base-300 mt-3 h-1.5 overflow-hidden rounded-full"
                  >
                    <div
                      className="bg-primary h-full rounded-full motion-safe:transition-[width] motion-safe:duration-300 motion-safe:ease-(--ease-out-quint)"
                      style={{ width: `${found > 0 ? Math.round((done / found) * 100) : 0}%` }}
                    />
                  </div>
                  {isRunning && (
                    <p className="text-muted mt-1.5 truncate text-[11px]" title={progress?.current}>
                      {progress?.current || '…'}
                    </p>
                  )}
                </div>
              )}
              {!isRunning && (
                <SettingRow label={t.importer.ready(chosen.length)}>
                  <Button disabled={chosen.length === 0 || !target} onClick={handleImport}>
                    {t.importer.start}
                  </Button>
                </SettingRow>
              )}
              {startError && (
                <p role="alert" className="text-error pb-3 text-[12px] break-words">
                  {explain(startError)}
                </p>
              )}
            </>
          )}
        </SettingSection>
      )}
      {report && (
        <SettingSection>
          <div ref={resultRef} role="status" className="py-3">
            <h3 className="font-semibold">
              {report.error ? t.importer.stopped : report.cancelled ? t.importer.cancelled : t.importer.done}
            </h3>
            <p className="text-muted mt-0.5 text-[12px]">{t.importer.imported(report.pages)}</p>
            {report.error && <p className="text-error mt-1 text-[12px] break-words">{report.error}</p>}
            {report.skipped.length > 0 && (
              <>
                <h4 className="mt-3">{t.importer.skipped(report.skipped.length)}</h4>
                {list(report.skipped, (item) =>
                  item.text === 'elsewhere'
                    ? t.importer.reasons.elsewhere
                    : item.text === 'trashed'
                      ? t.importer.reasons.trashed
                      : t.importer.reasons.changedHere,
                )}
              </>
            )}
            {report.notes.length > 0 && (
              <>
                <h4 className="mt-3">{t.importer.notes(report.notes.length)}</h4>
                <p className="text-muted text-[11px]">{t.importer.notesHint}</p>
                {list(report.notes, (item) => item.text, 'en')}
              </>
            )}
          </div>
        </SettingSection>
      )}
    </>
  );
}
