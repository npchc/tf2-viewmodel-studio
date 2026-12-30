import React, { useEffect, useMemo, useState } from 'react';
import { useI18n } from '../i18n';
import type {
  HudElement,
  HudFontDef,
  HudKillfeedConfig,
  HudPanel,
  HudPreviewPayload,
  HudTextureAsset,
} from '../types';

interface Tf2HudOverlayProps {
  classId: string;
  classNameLabel: string;
  weaponLabel: string;
  teamSkin: 0 | 1;
  frameWidth: number;
  frameHeight: number;
  hudData: HudPreviewPayload | null;
}

const CLASS_HP: Record<string, number> = {
  scout: 125,
  soldier: 200,
  pyro: 175,
  demoman: 175,
  heavy: 300,
  engineer: 125,
  medic: 150,
  sniper: 125,
  spy: 125,
};

const CLASS_AMMO: Record<string, [string, string]> = {
  scout: ['6', '32'],
  soldier: ['4', '20'],
  pyro: ['200', ''],
  demoman: ['4', '16'],
  heavy: ['200', ''],
  engineer: ['6', '32'],
  medic: ['40', '150'],
  sniper: ['25', ''],
  spy: ['6', '24'],
};

const HIDDEN_STATUS_FIELDS = new Set([
  'playerstatushealthbonusimage',
  'playerstatusmaxhealthvalue',
  'playerstatusmaxhealthvalueshadow',
  'playerstatusbleedimage',
  'playerstatushookbleedimage',
  'playerstatusmilkimage',
  'playerstatusgasimage',
  'playerstatusmarkedfordeathimage',
  'playerstatusmarkedfordeathsilentimage',
  'playerstatus_medicuberbulletresistimage',
  'playerstatus_medicuberblastresistimage',
  'playerstatus_medicuberfireresistimage',
  'playerstatus_medicsmallbulletresistimage',
  'playerstatus_medicsmallblastresistimage',
  'playerstatus_medicsmallfireresistimage',
  'playerstatus_wheelofdoom',
  'playerstatus_spyoutlineimage',
  'playerstatusspyimage',
  'playerstatusspyoutlineimage',
  'playerstatus_soldieroffensebuff',
  'playerstatus_soldierdefensebuff',
  'playerstatus_soldierhealonhitbuff',
  'playerstatus_parachute',
  'playerstatus_gas',
  'playerstatus_slowed',
  'playerstatusslowed',
  'playerstatus_virus',
  'playerstatus_healing',
  'playerstatus_halloweenghost',
  'playerstatus_halloweenbombhead',
  'playerstatus_halloweenkart',
  'playerstatus_halloweenkartnoturn',
  'playerstatus_halloweenkartcage',
  'classmodelpanel',
  'classmodelpanelbg',
  'nopipespresentpanel',
  'carryingweapon',
  'individualchargeslabel',
  'chargemeter1',
  'chargemeter2',
  'chargemeter3',
  'chargemeter4',
  'resisticonanchor',
  'resisticon',
]);

// ============================================================================
// VGUI2 480p Coordinate & Pinning Math
// ============================================================================

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

function resolveVguiDim(raw: string, parentDim: number): number {
  const s = raw.trim().toLowerCase();
  if (!s) return 0;
  if (s.startsWith('f')) {
    const n = parseFloat(s.slice(1));
    return Math.max(0, parentDim - (Number.isFinite(n) ? n : 0));
  }
  if (s.startsWith('p')) {
    const n = parseFloat(s.slice(1));
    return Math.max(0, parentDim * (Number.isFinite(n) ? n : 0));
  }
  const n = parseFloat(s);
  return Number.isFinite(n) ? Math.max(0, n) : 0;
}

function resolveVguiPos(raw: string, parentDim: number, selfDim: number): number {
  const s = raw.trim().toLowerCase();
  if (!s) return 0;
  if (s.startsWith('cs')) {
    const n = parseFloat(s.slice(2));
    return parentDim * 0.5 + (Number.isFinite(n) ? n : 0) * selfDim;
  }
  if (s.startsWith('rs')) {
    const n = parseFloat(s.slice(2));
    return parentDim - (Number.isFinite(n) ? n : 0) * selfDim;
  }
  if (s.startsWith('c')) {
    const n = parseFloat(s.slice(1));
    return parentDim * 0.5 + (Number.isFinite(n) ? n : 0);
  }
  if (s.startsWith('r')) {
    const n = parseFloat(s.slice(1));
    return parentDim - (Number.isFinite(n) ? n : 0);
  }
  if (s.startsWith('p')) {
    const n = parseFloat(s.slice(1));
    return parentDim * (Number.isFinite(n) ? n : 0);
  }
  const n = parseFloat(s);
  return Number.isFinite(n) ? n : 0;
}

function parsePinCorner(raw: string | null): [number, number] {
  if (!raw) return [0, 0];
  const s = raw.trim().toUpperCase();
  switch (s) {
    case '0':
    case 'PIN_TOPLEFT':
      return [0, 0];
    case '1':
    case 'PIN_TOPRIGHT':
      return [1, 0];
    case '2':
    case 'PIN_BOTTOMLEFT':
      return [0, 1];
    case '3':
    case 'PIN_BOTTOMRIGHT':
      return [1, 1];
    case '4':
    case 'PIN_CENTER_TOP':
      return [0.5, 0];
    case '5':
    case 'PIN_CENTER_RIGHT':
      return [1, 0.5];
    case '6':
    case 'PIN_CENTER_BOTTOM':
      return [0.5, 1];
    case '7':
    case 'PIN_CENTER_LEFT':
      return [0, 0.5];
    default:
      return [0, 0];
  }
}

function resolveSiblingRects(
  elements: HudElement[],
  parentW: number,
  parentH: number
): Map<string, Rect> {
  const rects = new Map<string, Rect>();

  // Pass 1: independent positions
  for (const el of elements) {
    const w = resolveVguiDim(el.wide, parentW);
    const h = resolveVguiDim(el.tall, parentH);
    const x = resolveVguiPos(el.xpos, parentW, w);
    const y = resolveVguiPos(el.ypos, parentH, h);
    rects.set(el.fieldName.toLowerCase(), { x, y, w, h });
  }

  // Pass 2+: resolve pin_to_sibling chains
  for (let iter = 0; iter < 4; iter++) {
    let changed = false;
    for (const el of elements) {
      if (!el.pinToSibling) continue;
      const target = rects.get(el.pinToSibling.toLowerCase());
      const cur = rects.get(el.fieldName.toLowerCase());
      if (!target || !cur) continue;

      const [selfCx, selfCy] = parsePinCorner(el.pinCornerToSibling);
      const [sibCx, sibCy] = parsePinCorner(el.pinToSiblingCorner);

      const offX = parseFloat(el.xpos) || 0;
      const offY = parseFloat(el.ypos) || 0;

      const anchorX = target.x + sibCx * target.w;
      const anchorY = target.y + sibCy * target.h;

      const nextX =
        selfCx === 1
          ? anchorX - cur.w - offX
          : anchorX - selfCx * cur.w + offX;
      const nextY =
        selfCy === 1
          ? anchorY - cur.h - offY
          : anchorY - selfCy * cur.h + offY;

      if (Math.abs(nextX - cur.x) > 0.01 || Math.abs(nextY - cur.y) > 0.01) {
        cur.x = nextX;
        cur.y = nextY;
        changed = true;
      }
    }
    if (!changed) break;
  }

  return rects;
}

// ============================================================================
// Color, Font & Texture Helpers
// ============================================================================

function rgbaCss(c: [number, number, number, number] | null | undefined, alphaMul = 1): string | undefined {
  if (!c) return undefined;
  const a = (c[3] / 255) * alphaMul;
  if (a <= 0.001) return 'transparent';
  return `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${a.toFixed(3)})`;
}

function rgbaToDataUrl(
  asset: HudTextureAsset,
  tint?: [number, number, number, number] | null
): string {
  const binary = atob(asset.rgbaBase64);
  const len = binary.length;
  const rgba = new Uint8ClampedArray(len);
  const tr = tint ? tint[0] / 255 : 1;
  const tg = tint ? tint[1] / 255 : 1;
  const tb = tint ? tint[2] / 255 : 1;
  const ta = tint ? tint[3] / 255 : 1;

  for (let i = 0; i < len; i += 4) {
    rgba[i] = Math.round(binary.charCodeAt(i) * tr);
    rgba[i + 1] = Math.round(binary.charCodeAt(i + 1) * tg);
    rgba[i + 2] = Math.round(binary.charCodeAt(i + 2) * tb);
    rgba[i + 3] = Math.round(binary.charCodeAt(i + 3) * ta);
  }

  const canvas = document.createElement('canvas');
  canvas.width = asset.width;
  canvas.height = asset.height;
  const ctx = canvas.getContext('2d');
  if (!ctx) return '';
  ctx.putImageData(new ImageData(rgba, asset.width, asset.height), 0, 0);
  return canvas.toDataURL('image/png');
}

const loadedFontFaces = new Set<string>();

function useHudFonts(hudData: HudPreviewPayload | null): number {
  const [fontRev, setFontRev] = useState(0);

  useEffect(() => {
    if (!hudData || hudData.fontAssets.length === 0) return;
    let cancelled = false;
    const promises: Promise<void>[] = [];

    for (const asset of hudData.fontAssets) {
      const cacheKey = `${hudData.hudId}::${asset.family.toLowerCase()}`;
      if (loadedFontFaces.has(cacheKey)) continue;
      loadedFontFaces.add(cacheKey);

      try {
        const face = new FontFace(
          asset.family,
          `url(data:${asset.mime};base64,${asset.dataBase64})`,
          { weight: '100 900' }
        );
        promises.push(
          face
            .load()
            .then((loaded) => {
              document.fonts.add(loaded);
            })
            .catch(() => {
              // Ignore malformed/unsupported font files gracefully
            })
        );
      } catch {
        // Ignore FontFace construction errors
      }
    }

    if (promises.length > 0) {
      Promise.all(promises).then(() => {
        if (!cancelled) setFontRev((r) => r + 1);
      });
    }

    return () => {
      cancelled = true;
    };
  }, [hudData]);

  return fontRev;
}

function mapTextAlignment(align: string | null): {
  justifyContent: React.CSSProperties['justifyContent'];
  alignItems: React.CSSProperties['alignItems'];
  textAlign: React.CSSProperties['textAlign'];
} {
  switch (align) {
    case 'west':
      return { justifyContent: 'flex-start', alignItems: 'center', textAlign: 'left' };
    case 'east':
      return { justifyContent: 'flex-end', alignItems: 'center', textAlign: 'right' };
    case 'north':
      return { justifyContent: 'center', alignItems: 'flex-start', textAlign: 'center' };
    case 'south':
      return { justifyContent: 'center', alignItems: 'flex-end', textAlign: 'center' };
    case 'north-west':
      return { justifyContent: 'flex-start', alignItems: 'flex-start', textAlign: 'left' };
    case 'north-east':
      return { justifyContent: 'flex-end', alignItems: 'flex-start', textAlign: 'right' };
    case 'south-west':
      return { justifyContent: 'flex-start', alignItems: 'flex-end', textAlign: 'left' };
    case 'south-east':
      return { justifyContent: 'flex-end', alignItems: 'flex-end', textAlign: 'right' };
    case 'center':
    default:
      return { justifyContent: 'center', alignItems: 'center', textAlign: 'center' };
  }
}

// ============================================================================
// Dynamic TF2 Combat State Substitution
// ============================================================================

interface HudSimContext {
  classId: string;
  teamSkin: 0 | 1;
  hp: number;
  clip: string;
  reserve: string;
  hasClip: boolean;
  fonts: Record<string, HudFontDef>;
  getTextureUrl: (texId: string | null, tint?: [number, number, number, number] | null) => string | null;
  classPortraitTexId: string | null;
}

function resolveLabelTokens(raw: string, ctx: HudSimContext): string {
  let out = raw
    .replace(/%Health%/gi, String(ctx.hp))
    .replace(/%MaxHealth%/gi, String(ctx.hp))
    .replace(/%Ammo%/gi, ctx.clip)
    .replace(/%AmmoInReserve%/gi, ctx.reserve)
    .replace(/%charge%/gi, '100')
    .replace(/%activepipes%/gi, '8')
    .replace(/%metal%/gi, '200')
    .replace(/#TF_UberchargeMinHUD/gi, '100%')
    .replace(/#TF_IndividualUberchargesMinHUD/gi, '4')
    .replace(/#TF_Medic_Charge/gi, 'UBERCHARGE')
    .replace(/#TF_IndividualUbercharges/gi, 'UBERCHARGE')
    .replace(/#TF_Ubercharge/gi, 'UBERCHARGE 100%')
    .replace(/#TF_Charge/gi, 'CHARGE')
    .replace(/#TF_Metal/gi, 'METAL');

  if (out.startsWith('#TF_')) {
    out = out.slice(4).replace(/_/g, ' ');
  }
  return out;
}

function isElementVisibleInSim(
  panelId: string,
  el: HudElement,
  ctx: HudSimContext
): boolean {
  const fl = el.fieldName.toLowerCase();
  if (HIDDEN_STATUS_FIELDS.has(fl) || fl.startsWith('playerstatus_rune')) {
    return false;
  }
  if (el.alpha === 0) return false;

  if (panelId === 'HudWeaponAmmo') {
    if (fl === 'ammoinclip' || fl === 'ammoinclipshadow') {
      return ctx.hasClip;
    }
    if (fl === 'ammoinreserve' || fl === 'ammoinreserveshadow') {
      return ctx.hasClip && ctx.reserve.length > 0;
    }
    if (fl === 'ammonoclip' || fl === 'ammonoclipshadow') {
      return !ctx.hasClip;
    }
  }

  if (panelId === 'HudDemomanPipes' && fl === 'pipespresentpanel') {
    return true;
  }

  return el.visible;
}

// ============================================================================
// Recursive VGUI2 Element Renderer
// ============================================================================

function renderElementList(
  panelId: string,
  elements: HudElement[],
  parentW: number,
  parentH: number,
  scale: number,
  ctx: HudSimContext
): React.ReactNode {
  const rects = resolveSiblingRects(elements, parentW, parentH);

  // Stable sort by zpos (preserving declaration order on ties)
  const ordered = elements
    .map((el, idx) => ({ el, idx }))
    .sort((a, b) => a.el.zpos - b.el.zpos || a.idx - b.idx);

  return ordered.map(({ el, idx }) => {
    if (!isElementVisibleInSim(panelId, el, ctx)) return null;
    const rect = rects.get(el.fieldName.toLowerCase());
    if (!rect) return null;

    // Cull offscreen / zero-sized elements (standard TF2 HUD hiding trick: xpos 9999)
    if (
      rect.w <= 0.25 ||
      rect.h <= 0.25 ||
      Math.abs(rect.x) > 3500 ||
      Math.abs(rect.y) > 3500
    ) {
      return null;
    }

    const ctrl = el.controlName.toLowerCase();
    const fl = el.fieldName.toLowerCase();
    const alphaMul = el.alpha / 255;

    // Pick team-specific or neutral image; always override class portrait with active class+team
    const isClassPortrait =
      ctrl === 'ctfclassimage' ||
      fl === 'playerstatusclassimage' ||
      ctrl === 'ctfplayermodelpanel' ||
      fl === 'classmodelpanel';
    const rawTexId = isClassPortrait
      ? (ctx.classPortraitTexId ?? el.image)
      : (ctx.teamSkin === 0 ? el.imageRed : el.imageBlu) || el.image;

    const imgUrl = ctx.getTextureUrl(rawTexId, el.drawColor);

    const isLabel =
      ctrl === 'cexlabel' ||
      ctrl === 'label' ||
      ctrl === 'c_tf_label' ||
      (el.labelText !== null && ctrl !== 'ceximagebutton' && ctrl !== 'imagepanel');
    const isProgressBar = ctrl === 'continuousprogressbar';
    const isButtonBg = ctrl === 'ceximagebutton';

    const bgColor =
      el.paintBackground
        ? rgbaCss(el.fillColor ?? el.bgColor ?? el.borderColor, alphaMul)
        : undefined;

    const borderRadius =
      el.paintBackgroundType === 2 ? `${Math.round(4 * scale)}px` : undefined;

    const fontDef = el.font ? ctx.fonts[el.font.toLowerCase()] : undefined;
    const fontSizePx = fontDef ? Math.max(6, fontDef.tall480 * 0.9 * scale) : Math.max(8, 12 * scale);

    const textShadow = fontDef?.outline
      ? `0 0 ${Math.max(1, scale)}px rgba(0,0,0,0.95), 0 ${Math.max(1, scale)}px ${Math.max(1, scale)}px rgba(0,0,0,0.9)`
      : fontDef?.dropshadow
        ? `${Math.max(1, scale)}px ${Math.max(1, scale)}px 0 rgba(0,0,0,0.85)`
        : undefined;

    const alignStyles = mapTextAlignment(el.textAlignment);

    const showLabelText =
      isLabel &&
      el.labelText !== null &&
      el.labelText.length > 0 &&
      !(isButtonBg && el.textInsetY >= 40);

    const resolvedText = showLabelText ? resolveLabelTokens(el.labelText!, ctx) : null;

    const style: React.CSSProperties = {
      position: 'absolute',
      left: `${rect.x * scale}px`,
      top: `${rect.y * scale}px`,
      width: `${rect.w * scale}px`,
      height: `${rect.h * scale}px`,
      zIndex: el.zpos + 10,
      backgroundColor: bgColor,
      borderRadius,
      opacity: alphaMul < 0.999 && !bgColor ? alphaMul : undefined,
      overflow: ctrl === 'editablepanel' || ctrl === 'panel' ? 'visible' : 'hidden',
    };

    if (isProgressBar) {
      const barBg = rgbaCss(el.bgColor, alphaMul) ?? 'rgba(0, 0, 0, 0.55)';
      const barFg = rgbaCss(el.fgColor, alphaMul) ?? 'rgba(235, 226, 202, 0.92)';
      return (
        <div
          key={`${el.fieldName}-${idx}`}
          style={{
            ...style,
            backgroundColor: barBg,
            overflow: 'hidden',
          }}
        >
          <div
            style={{
              width: '100%',
              height: '100%',
              backgroundColor: barFg,
            }}
          />
        </div>
      );
    }

    return (
      <div key={`${el.fieldName}-${idx}`} style={style}>
        {imgUrl && (
          <img
            src={imgUrl}
            alt=""
            draggable={false}
            style={{
              position: 'absolute',
              inset: 0,
              width: '100%',
              height: '100%',
              objectFit:
                ctrl === 'ctfclassimage' || ctrl === 'ctfplayermodelpanel'
                  ? 'contain'
                  : 'fill',
              opacity: alphaMul,
            }}
          />
        )}

        {resolvedText && (
          <div
            style={{
              position: 'absolute',
              inset: 0,
              display: 'flex',
              ...alignStyles,
              paddingLeft: el.textInsetX > 0 ? `${el.textInsetX * scale}px` : undefined,
              paddingTop: el.textInsetY > 0 ? `${el.textInsetY * scale}px` : undefined,
              fontFamily: fontDef
                ? `"${fontDef.family}", "TF2 Build", "TF2 Secondary", system-ui, sans-serif`
                : '"TF2 Build", "TF2 Secondary", system-ui, sans-serif',
              fontSize: `${fontSizePx}px`,
              fontWeight: fontDef?.weight ?? 400,
              fontStyle: fontDef?.italic ? 'italic' : 'normal',
              lineHeight: 1,
              color: rgbaCss(el.fgColor, alphaMul) ?? 'rgba(235, 226, 202, 0.95)',
              textShadow,
              whiteSpace: 'nowrap',
            }}
          >
            {resolvedText}
          </div>
        )}

        {el.children.length > 0 &&
          renderElementList(panelId, el.children, rect.w, rect.h, scale, ctx)}
      </div>
    );
  });
}

// ============================================================================
// Killfeed Renderer (driven by HudDeathNotice from hudlayout.res)
// ============================================================================

function KillfeedOverlay({
  cfg,
  virtualW,
  virtualH,
  scale,
  teamSkin,
  classId,
  fonts,
  killicons,
  getTextureUrl,
  youLabel,
  targetLabel,
}: {
  cfg: HudKillfeedConfig;
  virtualW: number;
  virtualH: number;
  scale: number;
  teamSkin: 0 | 1;
  classId: string;
  fonts: Record<string, HudFontDef>;
  killicons: Record<string, string>;
  getTextureUrl: (texId: string | null) => string | null;
  youLabel: string;
  targetLabel: string;
}) {
  if (!cfg.visible) return null;

  const w = resolveVguiDim(cfg.wide, virtualW);
  const h = resolveVguiDim(cfg.tall, virtualH);
  const x = resolveVguiPos(cfg.xpos, virtualW, w);
  const y = resolveVguiPos(cfg.ypos, virtualH, h);

  if (w <= 0 || h <= 0 || Math.abs(x) > 3500 || Math.abs(y) > 3500) {
    return null;
  }

  const fontDef = cfg.textFont ? fonts[cfg.textFont.toLowerCase()] : undefined;
  const rowHeight = Math.max(15, cfg.lineHeight * scale);
  const fontSize = fontDef
    ? Math.max(8.5, Math.min(rowHeight * 0.68, fontDef.tall480 * 0.92 * scale))
    : Math.max(9, rowHeight * 0.62);

  const redColor = rgbaCss(cfg.teamRed) ?? 'rgb(189, 59, 59)';
  const blueColor = rgbaCss(cfg.teamBlue) ?? 'rgb(91, 122, 140)';
  const killerColor = teamSkin === 0 ? redColor : blueColor;
  const victimColor = teamSkin === 0 ? blueColor : redColor;

  const localIconUrl = getTextureUrl(
    killicons[`${classId}_local`] ?? killicons['scout_local'] ?? null
  );
  const ambientClass = classId === 'soldier' ? 'demoman' : 'soldier';
  const ambientIconUrl = getTextureUrl(
    killicons[`${ambientClass}_normal`] ?? killicons['soldier_normal'] ?? null
  );

  const iconHeight = Math.max(10, rowHeight * 0.72);
  const fontFamily = fontDef
    ? `"${fontDef.family}", Verdana, system-ui, sans-serif`
    : 'Verdana, system-ui, sans-serif';

  const rowBaseStyle: React.CSSProperties = {
    height: `${rowHeight}px`,
    padding: `0 ${Math.max(6, 7 * scale)}px`,
    borderRadius: `${Math.max(1, cfg.cornerRadius * scale)}px`,
    display: 'inline-flex',
    alignItems: 'center',
    gap: `${Math.max(5, 6 * scale)}px`,
    fontFamily,
    fontSize: `${fontSize}px`,
    fontWeight: fontDef?.weight && fontDef.weight >= 600 ? 700 : 600,
    lineHeight: 1,
    whiteSpace: 'nowrap',
    letterSpacing: '0.01em',
  };

  return (
    <div
      style={{
        position: 'absolute',
        left: `${x * scale}px`,
        top: `${y * scale}px`,
        width: `${w * scale}px`,
        display: 'flex',
        flexDirection: 'column',
        alignItems: cfg.rightJustify ? 'flex-end' : 'flex-start',
        gap: `${Math.max(2, cfg.lineSpacing * scale)}px`,
        zIndex: 25,
      }}
    >
      {/* Ambient normal killfeed row (dark BaseBackgroundColor) */}
      <div
        style={{
          ...rowBaseStyle,
          backgroundColor: rgbaCss(cfg.baseBg),
        }}
      >
        <span style={{ color: victimColor }}>b4nny</span>
        {ambientIconUrl && (
          <img
            src={ambientIconUrl}
            alt=""
            draggable={false}
            style={{
              height: `${iconHeight}px`,
              width: 'auto',
              objectFit: 'contain',
              display: 'block',
            }}
          />
        )}
        <span style={{ color: killerColor }}>habib</span>
      </div>

      {/* Local player killfeed row (highlighted LocalBackgroundColor) */}
      <div
        style={{
          ...rowBaseStyle,
          backgroundColor: rgbaCss(cfg.localBg),
        }}
      >
        <span style={{ color: killerColor }}>{youLabel}</span>
        {localIconUrl && (
          <img
            src={localIconUrl}
            alt=""
            draggable={false}
            style={{
              height: `${iconHeight}px`,
              width: 'auto',
              objectFit: 'contain',
              display: 'block',
            }}
          />
        )}
        <span style={{ color: victimColor }}>{targetLabel}</span>
      </div>
    </div>
  );
}

// ============================================================================
// Main Component
// ============================================================================

export const Tf2HudOverlay: React.FC<Tf2HudOverlayProps> = ({
  classId,
  classNameLabel,
  weaponLabel,
  teamSkin,
  frameWidth,
  frameHeight,
  hudData,
}) => {
  const { t } = useI18n();
  const fontRev = useHudFonts(hudData);

  // Cache texture data URLs per HUD payload
  const textureMap = useMemo(() => {
    const map = new Map<string, HudTextureAsset>();
    if (hudData) {
      for (const tex of hudData.textures) {
        map.set(tex.id, tex);
      }
    }
    return map;
  }, [hudData]);

  const urlCache = useMemo(() => new Map<string, string>(), [hudData]);

  const getTextureUrl = useMemo(() => {
    return (
      texId: string | null,
      tint?: [number, number, number, number] | null
    ): string | null => {
      if (!texId) return null;
      const asset = textureMap.get(texId);
      if (!asset) return null;
      const key = tint ? `${texId}:${tint.join(',')}` : texId;
      let url = urlCache.get(key);
      if (!url) {
        url = rgbaToDataUrl(asset, tint);
        urlCache.set(key, url);
      }
      return url || null;
    };
  }, [textureMap, urlCache]);

  const hp = CLASS_HP[classId] ?? 125;
  const [clip, reserve] = CLASS_AMMO[classId] ?? ['6', '32'];
  const hasClip = reserve.length > 0;

  // Fallback schematic overlay when TF2 is not mounted / hudData is still loading
  if (!hudData || frameHeight <= 0 || frameWidth <= 0) {
    const teamBg =
      teamSkin === 0
        ? 'bg-team-red/78 border-white/15'
        : 'bg-team-blu/78 border-white/15';
    return (
      <div className="pointer-events-none absolute inset-0 select-none overflow-hidden isolate z-0" aria-hidden="true">
        <div className="absolute top-3 right-3 flex flex-col items-end opacity-65">
          <div className="px-2.5 py-1 rounded-[6px] bg-surface-void/72 border border-line-subtle text-[11px] text-fg-primary">
            <span className={teamSkin === 0 ? 'text-team-red font-medium' : 'text-team-blu font-medium'}>
              {t.viewport.hudYou}
            </span>
            <span className="text-fg-muted mx-1.5">· {weaponLabel} ·</span>
            <span className={teamSkin === 0 ? 'text-team-blu font-medium' : 'text-team-red font-medium'}>
              {t.viewport.hudTarget}
            </span>
          </div>
        </div>
        <div className="absolute bottom-[6%] left-[5%] opacity-85">
          <div className={`px-3 py-2 rounded-[8px] border flex items-center gap-2.5 ${teamBg}`}>
            <svg viewBox="0 0 24 24" className="w-6 h-6 text-fg-primary/95 shrink-0" fill="currentColor">
              <path d="M9 3h6v6h6v6h-6v6H9v-6H3V9h6z" />
            </svg>
            <div className="leading-none">
              <div className="text-2xl font-semibold tracking-tight text-fg-primary tabular-nums">{hp}</div>
              <div className="text-[11px] font-medium text-fg-primary/80 mt-0.5">{classNameLabel}</div>
            </div>
          </div>
        </div>
        <div className="absolute bottom-[6%] right-[5%] opacity-85">
          <div className={`px-3.5 py-2 rounded-[8px] border flex items-baseline gap-1.5 ${teamBg}`}>
            <span className="text-2xl font-semibold tracking-tight text-fg-primary tabular-nums leading-none">{clip}</span>
            {reserve && (
              <span className="text-sm font-medium text-fg-primary/75 tabular-nums leading-none">/ {reserve}</span>
            )}
          </div>
        </div>
      </div>
    );
  }

  const scale = frameHeight / 480;
  const virtualH = 480;
  const virtualW = frameWidth / scale;

  const portraitKey = `${classId}_${teamSkin === 0 ? 'red' : 'blu'}`;
  const classPortraitTexId = hudData.classPortraits[portraitKey] ?? null;

  const simCtx: HudSimContext = {
    classId,
    teamSkin,
    hp,
    clip,
    reserve,
    hasClip,
    fonts: hudData.fonts,
    getTextureUrl,
    classPortraitTexId,
  };

  const isPanelActiveForClass = (panel: HudPanel): boolean => {
    if (!panel.visible) return false;
    if (panel.id === 'HudMedicCharge') return classId === 'medic';
    if (panel.id === 'HudDemomanPipes') return classId === 'demoman';
    if (panel.id === 'HudAccount') return classId === 'engineer';
    return true;
  };

  return (
    <div
      data-hud-id={hudData.hudId}
      data-font-rev={fontRev}
      className="pointer-events-none absolute inset-0 select-none overflow-hidden isolate z-0"
      aria-hidden="true"
    >
      {hudData.panels.map((panel) => {
        if (!isPanelActiveForClass(panel)) return null;
        const pw = resolveVguiDim(panel.wide, virtualW);
        const ph = resolveVguiDim(panel.tall, virtualH);
        const px = resolveVguiPos(panel.xpos, virtualW, pw);
        const py = resolveVguiPos(panel.ypos, virtualH, ph);

        if (pw <= 0 || ph <= 0 || Math.abs(px) > 3500 || Math.abs(py) > 3500) {
          return null;
        }

        return (
          <div
            key={panel.id}
            data-hud-panel={panel.id}
            style={{
              position: 'absolute',
              left: `${px * scale}px`,
              top: `${py * scale}px`,
              width: `${pw * scale}px`,
              height: `${ph * scale}px`,
              zIndex: panel.zpos + 10,
              overflow: 'visible',
            }}
          >
            {renderElementList(panel.id, panel.elements, pw, ph, scale, simCtx)}
          </div>
        );
      })}

      <KillfeedOverlay
        cfg={hudData.killfeed}
        virtualW={virtualW}
        virtualH={virtualH}
        scale={scale}
        teamSkin={teamSkin}
        classId={classId}
        fonts={hudData.fonts}
        killicons={hudData.killicons ?? {}}
        getTextureUrl={getTextureUrl}
        youLabel={t.viewport.hudYou}
        targetLabel={t.viewport.hudTarget}
      />
    </div>
  );
};
