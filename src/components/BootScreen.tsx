import { FolderOpen } from 'lucide-react';
import { useI18n } from '../i18n';
import { BrandMark, Button } from './ui';

export interface BootScreenProps {
  error: string | null;
  onSelectFolder: () => void;
}

export function BootScreen({ error, onSelectFolder }: BootScreenProps) {
  const { t } = useI18n();

  return (
    <main className="flex-1 flex items-center justify-center p-8 bg-surface-void">
      <div className="animate-studio-dialog max-w-md w-full rounded-[12px] bg-surface-raised border border-line-default p-6 space-y-5">
        <div className="flex items-start gap-3.5">
          <BrandMark className="w-11 h-11 text-fg-primary shrink-0" />
          <div className="space-y-1 min-w-0">
            <h2 className="text-base font-medium text-fg-primary leading-snug">
              {t.app.bootTitle}
            </h2>
            <p className="text-[13px] text-fg-secondary leading-relaxed">
              {t.app.bootBody}
            </p>
          </div>
        </div>

        {error && (
          <div className="text-xs font-mono text-status-err bg-status-err-soft border border-status-err-line rounded-[8px] px-3 py-2.5 break-words select-text">
            {error}
          </div>
        )}

        <div className="flex items-center justify-end pt-1 border-t border-line-subtle">
          <Button variant="primary" size="md" onClick={onSelectFolder} className="w-full justify-center">
            <FolderOpen className="w-4 h-4" strokeWidth={1.5} />
            {t.app.bootButton}
          </Button>
        </div>
      </div>
    </main>
  );
}
