import React, { createContext, useContext, useEffect, useMemo } from 'react';
import { en } from './en';
import { ru } from './ru';
import type { ExtraKeyMeta, I18nDict, Language, UiMode } from './types';

export type { Language, UiMode, I18nDict, ExtraKeyMeta };

export const DICTS: Record<Language, I18nDict> = {
  ru,
  en,
};

export function interpolate(
  template: string,
  vars?: Record<string, string | number>
): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (_, k) =>
    vars[k] !== undefined ? String(vars[k]) : `{${k}}`
  );
}

interface I18nContextValue {
  language: Language;
  setLanguage: (lang: Language) => void;
  uiMode: UiMode;
  setUiMode: (mode: UiMode) => void;
  t: I18nDict;
  fmt: (template: string, vars?: Record<string, string | number>) => string;
  getClassName: (classId: string, fallback: string) => string;
  getGroupLabel: (classId: string, tag: string, fallback: string) => string;
  getSlotLabel: (slot: string) => string;
  getExtraMeta: (key: string) => ExtraKeyMeta;
}

const I18nContext = createContext<I18nContextValue | null>(null);

interface I18nProviderProps {
  language: Language;
  setLanguage: (lang: Language) => void;
  uiMode: UiMode;
  setUiMode: (mode: UiMode) => void;
  children: React.ReactNode;
}

function fallbackExtraMeta(key: string): ExtraKeyMeta {
  return {
    label: key
      .replace(/\(y\/n\)$/i, '')
      .replace(/\(.*\)$/, '')
      .replace(/_/g, ' '),
    desc: '',
    category: 'misc',
  };
}

export const I18nProvider: React.FC<I18nProviderProps> = ({
  language,
  setLanguage,
  uiMode,
  setUiMode,
  children,
}) => {
  const t = DICTS[language] ?? ru;

  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = language;
    }
  }, [language]);

  const value = useMemo<I18nContextValue>(() => {
    return {
      language,
      setLanguage,
      uiMode,
      setUiMode,
      t,
      fmt: interpolate,
      getClassName: (classId, fallback) => t.classes[classId] ?? fallback,
      getGroupLabel: (classId, tag, fallback) =>
        t.groups[`${classId}.${tag}`] ?? fallback,
      getSlotLabel: (slot) =>
        (t.slots as Record<string, string>)[slot] ?? slot,
      getExtraMeta: (key) => t.extraKeys[key] ?? fallbackExtraMeta(key),
    };
  }, [language, setLanguage, uiMode, setUiMode, t]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error('useI18n must be used inside I18nProvider');
  }
  return ctx;
}
