import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState } from 'react';
import { isTauriRuntime } from '../api';
import { useI18n } from '../i18n';

export interface WindowChromeState {
  isMaximized: boolean;
  isFocused: boolean;
}

export function useWindowChromeState(): WindowChromeState {
  const [state, setState] = useState<WindowChromeState>({
    isMaximized: false,
    isFocused: true,
  });

  useEffect(() => {
    if (!isTauriRuntime()) return;

    const appWindow = getCurrentWindow();
    let active = true;
    const unlisteners: Array<() => void> = [];

    const syncMaximized = () => {
      void appWindow
        .isMaximized()
        .then((isMaximized) => {
          if (active) {
            setState((prev) => (prev.isMaximized === isMaximized ? prev : { ...prev, isMaximized }));
          }
        })
        .catch(() => {});
    };

    const syncFocused = () => {
      void appWindow
        .isFocused()
        .then((isFocused) => {
          if (active) {
            setState((prev) => (prev.isFocused === isFocused ? prev : { ...prev, isFocused }));
          }
        })
        .catch(() => {});
    };

    syncMaximized();
    syncFocused();

    void appWindow
      .onResized(() => {
        syncMaximized();
      })
      .then((unlisten) => {
        if (active) unlisteners.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    void appWindow
      .onFocusChanged(({ payload: isFocused }) => {
        if (active) {
          setState((prev) => (prev.isFocused === isFocused ? prev : { ...prev, isFocused }));
        }
      })
      .then((unlisten) => {
        if (active) unlisteners.push(unlisten);
        else unlisten();
      })
      .catch(() => {});

    return () => {
      active = false;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  return state;
}

export interface WindowControlsProps {
  isMaximized: boolean;
  isFocused: boolean;
}

const controlButtonBase =
  'h-full w-11 inline-flex items-center justify-center rounded-none transition-colors duration-100 select-none shrink-0 focus-visible:outline-2 focus-visible:outline-accent focus-visible:-outline-offset-2';

export function WindowControls({ isMaximized, isFocused }: WindowControlsProps) {
  const { t } = useI18n();

  if (!isTauriRuntime()) return null;

  const toneClass = isFocused ? 'text-fg-secondary' : 'text-fg-muted/70';

  const handleMinimize = () => {
    void getCurrentWindow().minimize().catch(() => {});
  };

  const handleToggleMaximize = () => {
    void getCurrentWindow().toggleMaximize().catch(() => {});
  };

  const handleClose = () => {
    void getCurrentWindow().close().catch(() => {});
  };

  return (
    <div className="flex items-center h-full shrink-0">
      <button
        type="button"
        onClick={handleMinimize}
        title={t.app.minimizeWindow}
        aria-label={t.app.minimizeWindow}
        className={`${controlButtonBase} ${toneClass} hover:bg-surface-overlay hover:text-fg-primary active:bg-surface-active`}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
          <path d="M0.5 5H9.5" stroke="currentColor" strokeWidth="1" />
        </svg>
      </button>

      <button
        type="button"
        onClick={handleToggleMaximize}
        title={isMaximized ? t.app.restoreWindow : t.app.maximizeWindow}
        aria-label={isMaximized ? t.app.restoreWindow : t.app.maximizeWindow}
        className={`${controlButtonBase} ${toneClass} hover:bg-surface-overlay hover:text-fg-primary active:bg-surface-active`}
      >
        {isMaximized ? (
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
            <rect x="0.5" y="2.5" width="7" height="7" stroke="currentColor" strokeWidth="1" />
            <path d="M2.5 2.5V0.5H9.5V7.5H7.5" stroke="currentColor" strokeWidth="1" />
          </svg>
        ) : (
          <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
            <rect x="0.5" y="0.5" width="9" height="9" stroke="currentColor" strokeWidth="1" />
          </svg>
        )}
      </button>

      <button
        type="button"
        onClick={handleClose}
        title={t.app.closeWindow}
        aria-label={t.app.closeWindow}
        className={`${controlButtonBase} ${toneClass} hover:bg-[#c42b1c] hover:text-white active:bg-[#b5271a] active:text-white`}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
          <path d="M1 1L9 9M9 1L1 9" stroke="currentColor" strokeWidth="1" />
        </svg>
      </button>
    </div>
  );
}
