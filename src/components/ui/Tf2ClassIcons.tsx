import { createContext, useContext, useMemo, type ReactNode } from 'react';
import type { HudTextureAsset } from '../../types';

const ClassEmblemContext = createContext<Record<string, string>>({});

function textureAssetToPngDataUrl(asset: HudTextureAsset): string | null {
  try {
    const bin = atob(asset.rgbaBase64);
    const bytes = new Uint8ClampedArray(bin.length);
    for (let i = 0; i < bin.length; i++) {
      bytes[i] = bin.charCodeAt(i);
    }
    const canvas = document.createElement('canvas');
    canvas.width = asset.width;
    canvas.height = asset.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    ctx.putImageData(new ImageData(bytes, asset.width, asset.height), 0, 0);
    return canvas.toDataURL('image/png');
  } catch {
    return null;
  }
}

export interface ClassEmblemProviderProps {
  emblems: Record<string, HudTextureAsset> | null;
  children: ReactNode;
}

/**
 * Provides alpha-masked class emblems extracted from the user's local TF2 VPKs.
 * When TF2 is not mounted (or an emblem is missing), `Tf2ClassIcon` falls back to SVG.
 */
export function ClassEmblemProvider({ emblems, children }: ClassEmblemProviderProps) {
  const urls = useMemo(() => {
    const map: Record<string, string> = {};
    if (!emblems) return map;
    for (const [classId, asset] of Object.entries(emblems)) {
      const url = textureAssetToPngDataUrl(asset);
      if (url) {
        map[classId.toLowerCase()] = url;
      }
    }
    return map;
  }, [emblems]);

  return (
    <ClassEmblemContext.Provider value={urls}>
      {children}
    </ClassEmblemContext.Provider>
  );
}

interface Tf2ClassIconProps {
  classId: string;
  className?: string;
}

/**
 * Renders the authentic TF2 class emblem loaded from local VPK (`filter_*_on.vtf`),
 * falling back to minimalist original SVG silhouettes when TF2 is not installed.
 */
export function Tf2ClassIcon({ classId, className = 'w-4 h-4' }: Tf2ClassIconProps) {
  const id = classId.toLowerCase();
  const emblems = useContext(ClassEmblemContext);
  const vpkUrl = emblems[id];

  if (vpkUrl) {
    return (
      <span
        className={`inline-block shrink-0 bg-current ${className}`}
        style={{
          WebkitMaskImage: `url("${vpkUrl}")`,
          WebkitMaskSize: 'contain',
          WebkitMaskRepeat: 'no-repeat',
          WebkitMaskPosition: 'center',
          maskImage: `url("${vpkUrl}")`,
          maskSize: 'contain',
          maskRepeat: 'no-repeat',
          maskPosition: 'center',
        }}
        aria-hidden="true"
      />
    );
  }

  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      aria-hidden="true"
    >
      {id === 'scout' && (
        <path d="M21.5 4.2c-6.8-.1-13.2 2.3-18.7 7.6l-.6.6h6.4c3.4 0 6.8-.9 9.5-2.7 1.5-1 2.8-2.3 3.7-3.8l.4-.8-.7-.9ZM20.2 10.1c-5.4.1-10.7 1.7-15.2 5l-.7.5h5.8c3.1 0 6.1-.8 8.5-2.4.9-.6 1.7-1.3 2.3-2.1l-.7-1ZM16.8 15.6c-3.5.1-6.9 1-9.9 2.7l-.7.4h4.7c2.4 0 4.8-.6 6.7-1.9l-.8-1.2Z" />
      )}
      {id === 'soldier' && (
        <g transform="rotate(45 12 12)">
          <path
            fillRule="evenodd"
            d="M12 1.8c2.4 2.1 3.7 5.1 3.7 8.4v2.1l3.6 3.8-.5 1.8-3.4-1.2-.8 1.3H9.4l-.8-1.3-3.4 1.2-.5-1.8 3.6-3.8v-2.1c0-3.3 1.3-6.3 3.7-8.4ZM9.7 9.4h4.6v1.3H9.7V9.4Zm1.5 9.8h1.6l-.8 3.2-.8-3.2Z"
          />
        </g>
      )}
      {id === 'pyro' && (
        <path
          fillRule="evenodd"
          d="M12.6 2c.7 3.2 2.5 5 4.2 6.8 1.7 1.8 3.2 3.7 3.2 6.4 0 4.1-3.5 7.2-8 7.2s-8-3.1-8-7.2c0-2.5 1.2-4.6 3.1-6.5.2 1.6.9 2.7 1.9 3.1-.5-2.6.1-5.7 3.6-9.8Zm-.7 10.6c-1.8 1.7-2.6 3.3-2.6 4.6 0 1.7 1.2 2.9 2.8 2.9s2.8-1.2 2.8-2.9c0-1-.5-2-1.4-2.8-.2.9-.7 1.4-1.3 1.5.2-1.1 0-2.2-.3-3.3Z"
        />
      )}
      {id === 'demoman' && (
        <g transform="translate(-0.4 0.3)">
          <path
            fillRule="evenodd"
            d="M14.3 4.3a4.6 4.6 0 0 1 3.6 1l-1.2 1.5a2.6 2.6 0 0 0-2-.5l-.9 1.6a7.3 7.3 0 1 1-2.5-1.5l1.1-1.9c.5-.2 1.2-.2 1.9-.2Zm5-2.2.7 1.9 1.9.7-1.9.7-.7 1.9-.7-1.9-1.9-.7 1.9-.7.7-1.9ZM8.2 10.1a4.7 4.7 0 0 0-3.1 4.1h1.6a3.1 3.1 0 0 1 2.2-2.7l-.7-1.4Z"
          />
        </g>
      )}
      {id === 'heavy' && (
        <path
          fillRule="evenodd"
          d="M12 2.2c1.6 1.5 2.4 3.4 2.4 5.6v.4H9.6v-.4c0-2.2.8-4.1 2.4-5.6ZM9.6 9.5h4.8v9.4H9.6V9.5Zm-.3 10.5h5.4v1.6H9.3V20ZM5.6 5.2c1.3 1.2 1.9 2.7 1.9 4.5v.3H3.7v-.3c0-1.8.6-3.3 1.9-4.5Zm-1.9 6h3.8v7.7H3.7v-7.7Zm-.3 8.8h4.4v1.6H3.4V20Zm15-14.8c1.3 1.2 1.9 2.7 1.9 4.5v.3h-3.8v-.3c0-1.8.6-3.3 1.9-4.5Zm-1.9 6h3.8v7.7h-3.8v-7.7Zm-.3 8.8h4.4v1.6h-4.4V20Z"
        />
      )}
      {id === 'engineer' && (
        <g transform="rotate(45 12 12)">
          <path
            fillRule="evenodd"
            d="M9.6 2.1a4.4 4.4 0 0 0-1.4 6.5l.6.8v6.2a3.8 3.8 0 1 0 6.4 0V9.4l.6-.8a4.4 4.4 0 0 0-1.4-6.5l-.6 3.2-1.8.8-1.8-.8-.6-3.2ZM12 16.5a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8Z"
          />
        </g>
      )}
      {id === 'medic' && (
        <g transform="translate(12 12) scale(0.86) translate(-12 -12)">
          <path d="M9.1 3.2h5.8c.5 0 .9.4.9.9v4.1h4.1c.5 0 .9.4.9.9v5.8c0 .5-.4.9-.9.9h-4.1v4.1c0 .5-.4.9-.9.9H9.1a.9.9 0 0 1-.9-.9v-4.1H4.1a.9.9 0 0 1-.9-.9V9.1c0-.5.4-.9.9-.9h4.1V4.1c0-.5.4-.9.9-.9Z" />
        </g>
      )}
      {id === 'sniper' && (
        <path
          fillRule="evenodd"
          d="M11.1 1.6h1.8v2.5a7.9 7.9 0 0 1 7 7h2.5v1.8h-2.5a7.9 7.9 0 0 1-7 7v2.5h-1.8v-2.5a7.9 7.9 0 0 1-7-7H1.6v-1.8h2.5a7.9 7.9 0 0 1 7-7V1.6Zm0 4.6v2.6h1.8V6.2a5.8 5.8 0 0 1 4.9 4.9h-2.6v1.8h2.6a5.8 5.8 0 0 1-4.9 4.9v-2.6h-1.8v2.6a5.8 5.8 0 0 1-4.9-4.9h2.6v-1.8H6.2a5.8 5.8 0 0 1 4.9-4.9ZM12 10.2a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6Z"
        />
      )}
      {id === 'spy' && (
        <>
          <path
            fillRule="evenodd"
            d="M7.6 9.8 8.9 4.2c.2-.6.8-1 1.4-.9L12 3.7l1.7-.4c.6-.1 1.2.3 1.4.9l1.3 5.6h4.2c.7 0 .8 1 .1 1.2-2.6.9-5.5 1.4-8.7 1.4s-6.1-.5-8.7-1.4c-.7-.2-.6-1.2.1-1.2h4.2Z"
          />
          <path
            fillRule="evenodd"
            d="M4.2 13.8c2.3.7 5 1 7.8 1s5.5-.3 7.8-1c-.5 3.1-2.4 5.2-5 5.2-1.2 0-2.1-.6-2.8-1.6-.7 1-1.6 1.6-2.8 1.6-2.6 0-4.5-2.1-5-5.2Zm2.5 1.5c.3 1 1.2 1.6 2.5 1.5.7-.1 1.2-.5 1.4-1-1.2-.7-2.6-.9-3.9-.5Zm10.6 0c-1.3-.4-2.7-.2-3.9.5.2.5.7.9 1.4 1 1.3.1 2.2-.5 2.5-1.5Z"
          />
        </>
      )}
    </svg>
  );
}
