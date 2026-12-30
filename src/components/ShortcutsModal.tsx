import React from 'react';
import { Keyboard } from 'lucide-react';
import { useI18n } from '../i18n';
import { Keycap, ModalShell } from './ui';

interface ShortcutsModalProps {
  open?: boolean;
  onClose: () => void;
}

export const ShortcutsModal: React.FC<ShortcutsModalProps> = ({ open = true, onClose }) => {
  const { t } = useI18n();

  const rows: { keys: string[]; label: string }[] = [
    { keys: ['W'], label: t.shortcuts.moveGizmo },
    { keys: ['E'], label: t.shortcuts.rotateGizmo },
    { keys: ['G'], label: t.shortcuts.toggleGhost },
    { keys: ['C'], label: t.shortcuts.compareStock },
    { keys: ['F'], label: t.shortcuts.toggleFlip },
    { keys: ['H'], label: t.shortcuts.toggleHud },
    { keys: ['Space'], label: t.shortcuts.playPause },
    { keys: ['Ctrl', 'Z'], label: t.shortcuts.undo },
    { keys: ['?'], label: t.shortcuts.openHelp },
    { keys: ['Esc'], label: t.shortcuts.closeModal },
  ];

  return (
    <ModalShell
      open={open}
      onClose={onClose}
      title={t.shortcuts.title}
      icon={<Keyboard className="w-4 h-4" strokeWidth={1.5} />}
      maxWidth="max-w-md"
      closeAriaLabel={t.settings.close}
      bodyClassName="px-5 py-2"
    >
      <div className="divide-y divide-line-subtle">
        {rows.map((r) => (
          <div
            key={r.label}
            className="py-2.5 flex items-center justify-between gap-4 text-xs"
          >
            <span className="text-fg-secondary">{r.label}</span>
            <div className="flex items-center gap-1 shrink-0">
              {r.keys.map((k) => (
                <Keycap key={k}>{k}</Keycap>
              ))}
            </div>
          </div>
        ))}
      </div>
    </ModalShell>
  );
};
