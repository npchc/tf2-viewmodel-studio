import React, { useState } from 'react';
import { Check, Copy, Download, FileText, FileUp } from 'lucide-react';
import { useI18n } from '../i18n';
import { Button, ModalShell } from './ui';

interface ImportExportModalProps {
  open?: boolean;
  mode: 'export' | 'import';
  classNameLabel: string;
  filename: string;
  initialContent: string;
  onClose: () => void;
  onSaveToFile: (content: string) => Promise<void>;
  onImportContent: (content: string) => Promise<void>;
  onLoadFromFile: () => Promise<boolean>;
}

export const ImportExportModal: React.FC<ImportExportModalProps> = ({
  open = true,
  mode,
  classNameLabel,
  filename,
  initialContent,
  onClose,
  onSaveToFile,
  onImportContent,
  onLoadFromFile,
}) => {
  const { t, fmt } = useI18n();
  const [text, setText] = useState(initialContent);
  const [copied, setCopied] = useState(false);
  const [busy, setBusy] = useState(false);
  const [prevOpen, setPrevOpen] = useState(open);

  if (open !== prevOpen) {
    setPrevOpen(open);
    if (open) {
      setText(initialContent);
      setCopied(false);
    }
  }

  const handleCopy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const title =
    mode === 'export'
      ? fmt(t.importExport.exportTitle, { className: classNameLabel })
      : fmt(t.importExport.importTitle, { className: classNameLabel });

  return (
    <ModalShell
      open={open}
      onClose={onClose}
      title={title}
      subtitle={filename}
      icon={<FileText className="w-4 h-4" strokeWidth={1.5} />}
      maxWidth="max-w-2xl"
      maxHeight="max-h-[84vh]"
      closeAriaLabel={t.importExport.close}
      bodyClassName="p-5 flex flex-col gap-3 min-h-0"
      footer={
        <>
          <Button variant="ghost" size="sm" onClick={onClose}>
            {t.importExport.close}
          </Button>
          <div className="flex items-center gap-2">
            {mode === 'export' ? (
              <>
                <Button variant="secondary" size="sm" onClick={handleCopy}>
                  {copied ? (
                    <>
                      <Check className="w-4 h-4 text-status-ok" strokeWidth={1.5} />
                      {t.importExport.copied}
                    </>
                  ) : (
                    <>
                      <Copy className="w-4 h-4" strokeWidth={1.5} />
                      {t.importExport.copy}
                    </>
                  )}
                </Button>
                <Button
                  variant="primary"
                  size="sm"
                  disabled={busy}
                  onClick={async () => {
                    setBusy(true);
                    try {
                      await onSaveToFile(text);
                    } finally {
                      setBusy(false);
                    }
                  }}
                >
                  <Download className="w-4 h-4" strokeWidth={1.5} />
                  {fmt(t.importExport.saveFile, { filename })}
                </Button>
              </>
            ) : (
              <Button
                variant="primary"
                size="sm"
                disabled={!text.trim() || busy}
                onClick={async () => {
                  setBusy(true);
                  try {
                    await onImportContent(text);
                    onClose();
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                {t.importExport.applyPasted}
              </Button>
            )}
          </div>
        </>
      }
    >
      {mode === 'import' && (
        <div className="flex items-center justify-between gap-3 pb-3 border-b border-line-subtle">
          <span className="text-xs text-fg-secondary leading-snug">
            {fmt(t.importExport.loadHint, { filename })}
          </span>
          <Button
            variant="secondary"
            size="sm"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                const loaded = await onLoadFromFile();
                if (loaded) onClose();
              } finally {
                setBusy(false);
              }
            }}
          >
            <FileUp className="w-4 h-4 text-fg-muted" strokeWidth={1.5} />
            {t.importExport.openFile}
          </Button>
        </div>
      )}

      <textarea
        value={text}
        onChange={(e) => setText(e.target.value)}
        readOnly={mode === 'export'}
        spellCheck={false}
        aria-label={title}
        placeholder={mode === 'import' ? t.importExport.pastePlaceholder : ''}
        className="flex-1 min-h-[300px] w-full rounded-[8px] bg-surface-void border border-line-subtle focus:border-accent-line p-3 font-mono text-xs leading-relaxed text-fg-primary placeholder:text-fg-muted resize-none transition-colors"
      />
    </ModalShell>
  );
};
