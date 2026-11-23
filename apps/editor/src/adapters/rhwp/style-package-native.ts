import { validateStylePackage, validatePortableShapes, portableCharacters, type PortableStyle, type StylePackage } from '../../modules/document/public/style-package.ts';
import { verifyPreservedExport } from './preservation.ts';
import {exportNumberingMarkers,importNumberingWithMarkers} from './numbering-marker-styles.ts';
const parsed = (value: any): any => typeof value === 'string' ? JSON.parse(value) : value;
const raw = (wasm: any) => wasm.borrowDocumentHandle?.() ?? wasm;
const canonical = (value: any): any => Array.isArray(value) ? value.map(canonical) : value && typeof value === 'object' ? Object.fromEntries(Object.keys(value).sort().map(key => [key, canonical(value[key])])) : value;
const same = (left: any, right: any) => JSON.stringify(canonical(left)) === JSON.stringify(canonical(right));
// The studio's effective style view may borrow direct numbering from the first
// paragraph using the style. Only the stored ParaShape belongs in an export.
function storedDetail(doc: any, id: number) {
  return parsed(typeof doc.getStoredStyleDetail === 'function' ? doc.getStoredStyleDetail(id) : doc.getStyleDetail(id));
}
function sectionOutlineDefinition(doc: any) {
  const sections = doc.getSectionCount();
  if (!Number.isInteger(sections) || sections < 1 || sections > 4096) throw new Error('개요가 연결된 구역을 확인할 수 없습니다.');
  const ids = new Set<number>();
  for (let section=0; section<sections; section++) {
    const {definitionId} = parsed(doc.getAgentOutlineDefinition(section));
    if (!Number.isInteger(definitionId) || definitionId < 1 || definitionId > 65535) throw new Error('구역 개요 번호 정의가 없습니다.');
    ids.add(definitionId);
  }
  const definitions = [...ids].map(id => parsed(doc.getPortableStyleNumbering(id)));
  if (definitions.some(value => !same(value, definitions[0]))) throw new Error('구역마다 개요 번호 정의가 달라 문서 전체 스타일로 교환할 수 없습니다.');
  return definitions[0];
}
function numberingReference(doc: any, paragraph: any): Record<string, any> {
  if (paragraph.headType === 'None') return {};
  if (typeof doc.getPortableStyleNumbering !== 'function') {
    throw new Error('이 번호·개요 스타일의 원본 정의를 교환할 수 없습니다.');
  }
  try {
    if (paragraph.headType === 'Outline' && paragraph.numberingId === 0) {
      return {outline: {level: paragraph.paraLevel, definition: sectionOutlineDefinition(doc)}};
    }
    if (paragraph.headType !== 'Number' || !Number.isInteger(paragraph.numberingId) || paragraph.numberingId < 1 || paragraph.numberingId > 65535) {
      throw new Error('이 문단 머리의 정의 종류를 지원하지 않습니다.');
    }
    return {numbering: {level: paragraph.paraLevel, definition: parsed(doc.getPortableStyleNumbering(paragraph.numberingId))}};
  } catch (error) {
    throw new Error(`번호·개요 스타일을 내보낼 수 없습니다. ${String(error)}`);
  }
}
const borderKeys = ['borderLeft', 'borderRight', 'borderTop', 'borderBottom'] as const;
const activeBorderFill = (p: any) => p.fillType !== 'none' || borderKeys.some(key => p[key]?.type || p[key]?.width);
function portableCharReference(p: any): Record<string, any> {
  if (!activeBorderFill(p)) return {};
  const decoration = { ...Object.fromEntries(borderKeys.map(key => [key, p[key]])), fillType: p.fillType, fillColor: p.fillColor, patternColor: p.patternColor, patternType: p.patternType };
  const basePara = { alignment:'justify',lineSpacingType:'Percent',lineSpacing:160,marginLeft:0,marginRight:0,indent:0,spacingBefore:0,spacingAfter:0,widowOrphan:false,keepWithNext:false,keepLines:false,pageBreakBefore:false,fontLineHeight:false,singleLine:false,autoSpaceKrEn:false,autoSpaceKrNum:false,verticalAlign:0,englishBreakUnit:0,koreanBreakUnit:1,borderConnect:false,borderIgnoreMargin:false };
  try { return { decoration: validatePortableShapes({ ...p, decoration }, basePara).char.decoration }; }
  catch { throw new Error('글자 스타일의 고급 테두리·무늬·그라데이션 배경은 안전하게 교환할 수 없습니다. 원본 정의는 유지합니다.'); }
}
const activeTabs = (p: any) => Boolean(p.tabAutoLeft || p.tabAutoRight || p.tabStops?.length);
const activeDecoration = (p: any) => p.fillType !== 'none' || borderKeys.some(key => p[key]?.type || p[key]?.width) || p.borderSpacing?.some((v: number) => v !== 0);
function portableReferences(p: any): Record<string, any> {
  const value: Record<string, any> = {};
  if (activeTabs(p)) value.tabs = { autoLeft: p.tabAutoLeft, autoRight: p.tabAutoRight, stops: p.tabStops };
  if (activeDecoration(p)) value.decoration = { ...Object.fromEntries(borderKeys.map(key => [key, p[key]])), fillType: p.fillType, fillColor: p.fillColor, patternColor: p.patternColor, patternType: p.patternType, borderSpacing: p.borderSpacing };
  return value;
}
function certifyPortableReferences(doc: any, styleId: number, detail: any): Record<string, any> {
  const references = portableReferences(detail.paraProps);
  const canCertify = typeof doc.getAgentParagraphTabs === 'function' && typeof doc.getAgentParagraphDecoration === 'function';
  if (!canCertify && !Object.keys(references).length) return references;
  if (!canCertify) throw new Error('사용자 탭·문단 테두리·배경의 원본 참조를 검사하는 최신 문서 엔진이 필요합니다.');
  const checkpoint = doc.saveSnapshot(); let failure: unknown;
  try {
    const section = doc.getSectionCount() - 1, count = doc.getParagraphCount(section), inserted = parsed(doc.insertParagraph(section, count - 1)), paragraph = inserted?.paraIdx;
    if (inserted?.ok !== true || !Number.isInteger(paragraph) || paragraph < 0 || paragraph >= count + 1 || doc.getParagraphCount(section) !== count + 1) throw new Error('스타일 참조 검사 문단을 만들지 못했습니다.');
    if (parsed(doc.applyStyle(section, paragraph, styleId))?.ok !== true) throw new Error('스타일 참조를 검사 문단에 연결하지 못했습니다.');
    let actual = parsed(doc.getParaPropertiesAt(section, paragraph));
    const storedShape = detail.paraProps.paraShapeId;
    // Applying a style preserves direct overrides inherited by the temporary
    // paragraph. Inspect the stored shape itself when the two IDs differ.
    if (Number.isInteger(storedShape) && actual.paraShapeId !== storedShape) {
      if (typeof doc.setParaShapeId !== 'function' ||
          parsed(doc.setParaShapeId(section, paragraph, storedShape))?.ok !== true) {
        throw new Error('원본 스타일의 문단 모양을 검사 문단에 연결하지 못했습니다.');
      }
      actual = parsed(doc.getParaPropertiesAt(section, paragraph));
      if (actual.paraShapeId !== storedShape) throw new Error('검사 문단의 원본 스타일 모양을 확인하지 못했습니다.');
    }
    const tabEvidence = parsed(doc.getAgentParagraphTabs(section, paragraph));
    if (tabEvidence?.editable !== true || !same(tabEvidence.stops, detail.paraProps.tabStops) || tabEvidence.autoLeft !== detail.paraProps.tabAutoLeft || tabEvidence.autoRight !== detail.paraProps.tabAutoRight) throw new Error('스타일 사용자 탭의 원본 참조에 해석되지 않은 속성이 있습니다.');
    if (parsed(doc.getAgentParagraphDecoration(section, paragraph))?.editable !== true) throw new Error('스타일 테두리·배경의 원본 참조에 고급 효과 또는 해석되지 않은 속성이 있습니다.');
    if (!same(portableReferences(actual), references)) throw new Error('스타일 참조 검사 결과가 원본 정의와 다릅니다.');
  } catch (error) { failure = error; }
  finally {
    try { if (parsed(doc.restoreSnapshot(checkpoint))?.ok === false) throw new Error('스타일 참조 검사 뒤 문서를 복원하지 못했습니다.'); }
    catch (error) { failure = error; }
    doc.discardSnapshot(checkpoint);
  }
  if (failure) throw failure;
  return references;
}
function readPortableStyleShapes(doc: any, styleId: number, type: PortableStyle['type']) {
  const detail = storedDetail(doc, styleId);
  const char = { ...detail.charProps, ...portableCharReference(detail.charProps) };
  if (type === 1) return { char: portableCharacters(char), para: {} };
  return validatePortableShapes(char, { ...detail.paraProps, ...numberingReference(doc, detail.paraProps), ...portableReferences(detail.paraProps) });
}

/** Compare the stored native shapes without applying the style or opening a history snapshot. */
export function matchesImportedStyleShape(wasm: any, styleId: number, expected: PortableStyle): boolean {
  const doc = raw(wasm);
  if (typeof doc?.getStoredStyleDetail !== 'function') return false;
  try {
    const actual = readPortableStyleShapes(doc, styleId, expected.type);
    return same(actual.char, expected.char) && (expected.type === 1 || same(actual.para, expected.para));
  } catch {
    return false;
  }
}

export function exportStylePackage(wasm: any, selected: number[]): StylePackage {
  const doc = raw(wasm), list = parsed(doc.getStyleList()), ids: number[] = [];
  for (const id of selected) {
    let at = id;
    while (!ids.includes(at)) {
      const style = list.find((style: any) => style.id === at);
      if (!style) throw new Error('내보낼 스타일을 다시 선택하세요.');
      ids.push(at);
      if (ids.length > 64) throw new Error('다음 스타일 연결을 포함해 64개 이하로 선택하세요.');
      if (style.type !== 0) break;
      at = style.nextStyleId;
    }
  }
  const normalIndex = ids.indexOf(0);
  const markerSources:{numberingId:number;levels:{marker:string|null}[]}[]=[];
  const styles=ids.map((id,index) => {
    const style = list.find((style: any) => style.id === id), detail = storedDetail(doc, id);
    const para = style.type === 0 ? { ...detail.paraProps, ...numberingReference(doc, detail.paraProps), ...certifyPortableReferences(doc, id, detail) } : detail.paraProps;
    const char = { ...detail.charProps, ...portableCharReference(detail.charProps) };
    if(para.numbering)markerSources.push({numberingId:detail.paraProps.numberingId,levels:para.numbering.definition.levels});
    // The v1 field is mandatory, though only paragraph styles use it on import.
    const next=style.type===0?ids.indexOf(style.nextStyleId):normalIndex>=0?normalIndex:index;
    return { name: style.name, englishName: style.englishName, type: style.type, next, ...validatePortableShapes(char, para) };
  });
  const markerStyles=exportNumberingMarkers(doc,markerSources,portableCharReference);
  return validateStylePackage({format:'jueony-styles',version:1,styles,...(markerStyles.length?{markerStyles}:{})});
}
export function importStyleNames(wasm: any, value: StylePackage): { name: string; englishName: string }[] {
  const packageValue = validateStylePackage(value), list = parsed(raw(wasm).getStyleList());
  if (list.length + packageValue.styles.length > 256) throw new Error('가져온 스타일을 포함하면 256개를 넘습니다.');
  const names = new Set<string>(list.map((style: any) => style.name.normalize('NFC'))), english = new Set<string>(list.map((style: any) => style.englishName.normalize('NFC')));
  const unique = (value: string, used: Set<string>) => {
    if (!value) return '';
    // Keep the existing prefix limit without splitting a supplementary character.
    const prefix = value.slice(0, 225).replace(/[\ud800-\udbff]$/u, '');
    let result = value;
    let copy = 1;
    while (used.has(result.normalize('NFC'))) result = `${prefix} (가져옴 ${copy++})`;
    used.add(result.normalize('NFC'));
    return result;
  };
  return packageValue.styles.map(style => ({ name: unique(style.name, names), englishName: unique(style.englishName, english) }));
}
/** Appends definitions only. Existing names and every body/style reference remain unchanged. */
export function importStylePackage(wasm: any, value: StylePackage): number[] {
  const doc = raw(wasm), packageValue = validateStylePackage(value), names = importStyleNames(doc, packageValue), existing = parsed(doc.getStyleList()), beforeText = doc.getTextFileUnicode();
  const defaultDetail = storedDetail(doc, 0);
  const hasParagraphStyles = packageValue.styles.some(style => style.type === 0);
  if (hasParagraphStyles) {
    if (defaultDetail.paraProps.headType !== 'None') throw new Error('번호·개요를 쓰는 바탕글은 새 스타일의 기본 참조로 사용할 수 없습니다.');
    certifyPortableReferences(doc, 0, defaultDetail);
    if (Object.keys(portableReferences(defaultDetail.paraProps)).length) throw new Error('현재 문서의 바탕글에 사용자 탭·테두리·배경이 있어 새 스타일의 기본 참조로 사용할 수 없습니다.');
  }
  if (Object.keys(portableCharReference(defaultDetail.charProps)).length) throw new Error('현재 문서의 바탕글에 글자 테두리·배경이 있어 새 스타일의 기본 참조로 사용할 수 없습니다.');
  const checkpoint = doc.saveSnapshot();
  try {
    const body = () => JSON.stringify(Array.from({ length: doc.getSectionCount() }, (_, section) => Array.from({ length: doc.getParagraphCount(section) }, (_, paragraph) => doc.getTextRange(section, paragraph, 0, doc.getParagraphLength(section, paragraph)))));
    const nativePara = (portable: Record<string, any>, references = true) => {
      const {tabs, decoration, numbering, outline, ...para} = portable;
      for (const key of ['marginLeft', 'marginRight', 'indent']) para[key] = Math.round(para[key] * 150);
      for (const key of ['spacingBefore', 'spacingAfter']) para[key] = Math.round(para[key] * 75);
      para.lineSpacing = Math.round(para.lineSpacing * (para.lineSpacingType === 'Percent' ? 1 : 75));
      if (references && tabs) Object.assign(para, {tabStops: tabs.stops, tabAutoLeft: tabs.autoLeft, tabAutoRight: tabs.autoRight});
      if (references && decoration) Object.assign(para, decoration);
      return {...para, headType: 'None', paraLevel: 0, numberingId: 0};
    };
    const baseParaShapeIds = packageValue.styles.map(style => {
      // A character-only Style record needs a ParaShape ID, but never applies it.
      if (!hasParagraphStyles) return 0;
      if (style.type !== 0 || !style.para.tabs && !style.para.decoration) return existing[0].paraShapeId;
      const before = body(), section = doc.getSectionCount() - 1, count = doc.getParagraphCount(section), inserted = parsed(doc.insertParagraph(section, count - 1)), paragraph = inserted?.paraIdx;
      if (inserted?.ok !== true || !Number.isInteger(paragraph) || paragraph < 0 || paragraph >= count + 1 || doc.getParagraphCount(section) !== count + 1) throw new Error('스타일 참조 자원을 만들 임시 문단을 추가하지 못했습니다.');
      if (parsed(doc.applyParaFormat(section, paragraph, JSON.stringify(nativePara(style.para))))?.ok !== true) throw new Error('스타일 참조 자원을 만들지 못했습니다.');
      const shape = parsed(doc.getParaPropertiesAt(section, paragraph)), actual = portableReferences(shape), expected = Object.fromEntries(['tabs', 'decoration'].filter(key => style.para[key]).map(key => [key, style.para[key]]));
      if (!Number.isInteger(shape.paraShapeId) || shape.paraShapeId < 0 || !same(actual, expected)) throw new Error('스타일 참조 자원의 생성 결과가 파일과 다릅니다.');
      if (parsed(doc.deleteParagraph(section, paragraph))?.ok !== true || body() !== before) throw new Error('스타일 참조 자원 생성 뒤 임시 문단을 제거하지 못했습니다.');
      return shape.paraShapeId;
    });
    const baseCharShapeIds = packageValue.styles.map(style => {
      if (!style.char.decoration) return existing[0].charShapeId;
      const before = body(), section = doc.getSectionCount() - 1, count = doc.getParagraphCount(section), inserted = parsed(doc.insertParagraph(section, count - 1)), paragraph = inserted?.paraIdx;
      if (inserted?.ok !== true || !Number.isInteger(paragraph) || paragraph < 0 || paragraph >= count + 1 || doc.getParagraphCount(section) !== count + 1) throw new Error('글자 스타일 테두리·배경 참조를 만들 임시 문단을 추가하지 못했습니다.');
      if (parsed(doc.insertText(section, paragraph, 0, '가'))?.ok !== true || parsed(doc.applyCharFormat(section, paragraph, 0, 1, JSON.stringify(style.char.decoration)))?.ok !== true) throw new Error('글자 스타일 테두리·배경 참조를 만들지 못했습니다.');
      const shape = parsed(doc.getCharPropertiesAt(section, paragraph, 0)), actual = portableCharReference(shape);
      if (!Number.isInteger(shape.charShapeId) || shape.charShapeId < 0 || !same(actual, { decoration: style.char.decoration })) throw new Error('글자 스타일 테두리·배경 참조 생성 결과가 파일과 다릅니다.');
      if (parsed(doc.deleteParagraph(section, paragraph))?.ok !== true || body() !== before) throw new Error('글자 스타일 참조 생성 뒤 임시 문단을 제거하지 못했습니다.');
      return shape.charShapeId;
    });
    const ids = packageValue.styles.map((style, index) => { const id = doc.createStyle(JSON.stringify({ ...names[index], type: style.type, nextStyleId: 0, baseCharShapeId: baseCharShapeIds[index], baseParaShapeId: baseParaShapeIds[index] })); if (!Number.isInteger(id) || id < existing.length || id > 255) throw new Error('스타일을 만들지 못했습니다.'); return id; });
    packageValue.styles.forEach((style, index) => {
      const { fontFamilies, decoration, ...char } = style.char, fontIds = fontFamilies.map((name: string, language: number) => doc.findOrCreateFontIdForLang(language, name));
      if (fontIds.some((id: number) => !Number.isInteger(id) || id < 0 || id > 65535)) throw new Error('스타일의 언어별 글꼴을 등록하지 못했습니다.');
      const para = nativePara(style.para, false);
      if (style.para.numbering) {
        const {definition, level} = style.para.numbering;
        if (typeof doc.ensurePortableStyleNumbering !== 'function') throw new Error('번호 스타일을 가져오려면 최신 문서 엔진이 필요합니다.');
        const id = importNumberingWithMarkers(doc,definition,packageValue.markerStyles);
        if (!Number.isInteger(id) || id < 1 || id > 200 || !same(parsed(doc.getPortableStyleNumbering(id)), definition)) {
          throw new Error('가져온 번호 정의를 확인하지 못했습니다.');
        }
        Object.assign(para, {headType: 'Number', paraLevel: level, numberingId: id});
      }
      if (style.para.outline) {
        if (!same(sectionOutlineDefinition(doc), style.para.outline.definition)) throw new Error('대상 문서의 구역 개요 번호가 가져올 스타일의 정의와 다릅니다.');
        Object.assign(para, {headType:'Outline', paraLevel:style.para.outline.level, numberingId:0});
      }
      if (!doc.updateStyle(ids[index], JSON.stringify({ ...names[index], nextStyleId: style.type === 0 ? ids[style.next] : 0 })) || !doc.updateStyleShapes(ids[index], JSON.stringify({ ...char, fontIds }), style.type === 0 ? JSON.stringify(para) : '{}')) throw new Error('스타일의 모양 또는 다음 스타일을 연결하지 못했습니다.');
      const actual = readPortableStyleShapes(doc, ids[index], style.type);
      if (JSON.stringify(actual.char) !== JSON.stringify(style.char) || style.type === 0 && JSON.stringify(actual.para) !== JSON.stringify(style.para)) throw new Error('가져온 스타일 모양이 파일과 다릅니다.');
    });
    const imported = parsed(doc.getStyleList());
    if (!hasParagraphStyles && ids.some(id => imported[id]?.paraShapeId !== 0)) throw new Error('가져온 글자 스타일에 대상 바탕글의 문단 모양이 연결됐습니다.');
    if (doc.getTextFileUnicode() !== beforeText || JSON.stringify(imported.slice(0, existing.length)) !== JSON.stringify(existing)) throw new Error('스타일 가져오기 중 기존 문서나 정의가 바뀌었습니다.');
    return ids;
  } catch (error) {
    const restored = parsed(doc.restoreSnapshot(checkpoint));
    if (restored?.ok === false) throw new Error('실패한 스타일 가져오기를 원래 문서로 되돌리지 못했습니다.');
    throw error;
  } finally { doc.discardSnapshot(checkpoint); }
}
export function preflightStylePackage(wasm: any, value: StylePackage): void {
  const { HwpDocument } = wasm.getWasmModuleExports(), format = /\.hwpx$/iu.test(wasm.fileName) ? 'hwpx' : 'hwp', open = (bytes: Uint8Array) => new HwpDocument(bytes);
  const save = (doc: any) => { const artifact = doc[format === 'hwpx' ? 'exportHwpxWithReport' : 'exportHwpWithReport'](); try { const loss = artifact.contentLoss(), bytes = artifact.takeBytes(); verifyPreservedExport(doc, bytes, format, loss, open); return bytes; } finally { artifact.free(); } };
  let scratch:any, reopened:any;
  try {
    const portable=validateStylePackage(value);
    scratch=open(save(raw(wasm)));
    const ids=importStylePackage(scratch,portable), bytes=save(scratch);
    if(portable.styles.some(s=>s.para.numbering||s.para.outline)) {
      reopened=open(bytes);
      portable.styles.forEach((style,i)=>{
        const key=style.para.numbering?'numbering':style.para.outline?'outline':undefined;
        if(!key)return;
        const reference=numberingReference(reopened,storedDetail(reopened,ids[i]).paraProps);
        if(!same(reference[key],style.para[key]))throw Error('다시 연 파일의 번호·개요 정의가 가져올 원본과 다릅니다.');
      });
    }
  }finally{reopened?.free();scratch?.free();}
}
