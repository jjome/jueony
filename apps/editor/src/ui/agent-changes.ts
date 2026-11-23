import type { AgentPageBackground, Cell, NestedTable, Receipt, Structure, Table } from '../modules/document/public/types.ts';
import {tablePaginationLabels,type VerifiedStructurePreview} from '../modules/document/public/index.ts';

type DisplayTable = (Table | NestedTable) & {label:string; datum:string};
export type ReviewedCellText={target:string;row:number;column:number};
type StructureChangeInput=Pick<Receipt,'beforeStructure'|'afterStructure'|'shapeFill'|'nestedCaption'|'storedCharacterStyle'|'metadata'|'sectionSplit'|'sectionRemoval'> &
  Partial<Pick<Receipt,'before'|'after'>> & {nestedCaptionPreview?:VerifiedStructurePreview['nestedCaption'];nestedCaptionAttachmentPreview?:VerifiedStructurePreview['nestedCaptionAttachment'];nestedCaptionRemovalPreview?:VerifiedStructurePreview['nestedCaptionRemoval'];reviewedCellTexts?:readonly ReviewedCellText[]};
const cached = new WeakMap<Receipt,readonly string[]>();
const equal = (left:unknown,right:unknown) => JSON.stringify(left)===JSON.stringify(right);
const dimension = (table:Pick<Table,'rows'|'columns'>) => `${table.rows}행 × ${table.columns}열`;
const cellAddress = (cell:{row:number;column:number}) => `${cell.row+1}행 ${cell.column+1}열`;

type PageHideParagraph=Structure['paragraphs'][number];
const pageHideFields=[
  ['hideHeader','머리말'],['hideFooter','꼬리말'],['hideMasterPage','바탕쪽'],
  ['hideBorder','쪽 테두리'],['hideFill','쪽 배경'],['hidePageNum','쪽 번호'],
] as const;

function pageHideSettings(value:PageHideParagraph['pageHide']) {
  if(value?.ok!==true)return;
  if(value.exists===false&&pageHideFields.every(([key])=>value[key]===undefined))return pageHideFields.map(()=>false);
  if(value.exists!==true)return;
  const flags=pageHideFields.map(([key])=>value[key]);
  if(flags.every(flag=>typeof flag==='boolean'))return flags;
}

export function describePageHideChange(before:PageHideParagraph|undefined,after:PageHideParagraph|undefined) {
  if(!before||!after||before.id!==after.id)return;
  const page=before.pageIndex;
  if(page===undefined||!Number.isSafeInteger(page)||page<0||after.pageIndex!==page)return;
  const previous=pageHideSettings(before.pageHide),current=pageHideSettings(after.pageHide);
  if(!previous||!current)return;
  const state=(hidden:boolean)=>hidden?'켜짐':'꺼짐';
  const changes=pageHideFields.flatMap(([,label],index)=>previous[index]!==current[index]
    ?[`${label} 감추기 ${state(previous[index])} → ${state(current[index])}`]:[]);
  return {page:page+1,changes};
}

function describeTablePolicyChanges(before:DisplayTable,after:DisplayTable):string[] {
  const changes:string[]=[];
  if('headerRows' in before&&'headerRows' in after&&before.headerRows!==after.headerRows){
    changes.push(typeof before.headerRows==='number'&&typeof after.headerRows==='number'
      ?`제목 행 ${before.headerRows}행 → ${after.headerRows}행`:'제목 행');
  }
  if('pagination' in before&&'pagination' in after&&!equal(before.pagination,after.pagination)){
    const previous=before.pagination,current=after.pagination;
    if(!previous||!current){
      changes.push('쪽 나눔·제목 반복');
      return changes;
    }
    if(previous.mode!==current.mode)changes.push(`쪽 나눔 ${tablePaginationLabels[previous.mode]} → ${tablePaginationLabels[current.mode]}`);
    if(previous.repeatHeader!==current.repeatHeader){
      changes.push(typeof previous.repeatHeader==='boolean'&&typeof current.repeatHeader==='boolean'
        ?`쪽마다 제목 반복 ${previous.repeatHeader?'켜짐':'꺼짐'} → ${current.repeatHeader?'켜짐':'꺼짐'}`:'쪽마다 제목 반복');
    }
  }
  return changes;
}

function cellObjects(cell: Cell | NestedTable['cells'][number]) {
  const formula = 'axisFormula' in cell ? cell.axisFormula : undefined;
  const image = 'axisPicture' in cell ? cell.axisPicture : undefined;
  // Use only displayed, measured facts. Native IDs, paint hashes and glyph
  // resources can change when a file is reopened without a visible change.
  const pictures = image && (image.pictures ?? [image]);
  const placements = Array.isArray(pictures) && pictures.every(p => p && Number.isFinite(p.left) && Number.isFinite(p.top)) ? pictures.map(picture => ({
    left:Math.round(picture.left * 10) / 10, top:Math.round(picture.top * 10) / 10,
  })) : undefined;
  return {formula:formula && typeof formula.expression === 'string' && typeof formula.resultFormat === 'string'
    ? [formula.expression, formula.resultFormat] : undefined, placements};
}

function changedCellObjects(before: Cell | NestedTable['cells'][number], after: Cell | NestedTable['cells'][number]): string[] {
  const a = cellObjects(before), b = cellObjects(after), changes: string[] = [];
  if (a.formula && b.formula) {
    if (a.formula[0] !== b.formula[0]) {
      const [from,to] = changedTextExcerpts(a.formula[0],b.formula[0],80);
      changes.push(`계산식 “${from}” → “${to}”`);
    }
    if (a.formula[1] !== b.formula[1]) changes.push(`계산 결과 형식 ${a.formula[1]} → ${b.formula[1]}`);
  } else if (a.formula || b.formula) changes.push(a.formula ? '변경 전 사본에서만 계산식 확인' : '변경 후 사본에서만 계산식 확인');
  if (a.placements && b.placements) {
    if (a.placements.length !== b.placements.length) changes.push(`확인된 그림 ${a.placements.length}개 → ${b.placements.length}개`);
    else a.placements.forEach((from, i) => {
      const to = b.placements![i];
      if (from.left !== to.left || from.top !== to.top) changes.push(`그림 ${i+1}의 셀 안 위치 (가로, 세로) (${from.left}, ${from.top}) → (${to.left}, ${to.top}) px`);
    });
  } else if (a.placements || b.placements) changes.push(a.placements ? '변경 전 사본에서만 그림 배치 확인' : '변경 후 사본에서만 그림 배치 확인');
  return changes;
}
function textExcerpt(text:string,empty:string):string {
  if(!text)return empty;
  const characters=Array.from(text.replace(/\r?\n/gu,'↵'));
  return `“${characters.slice(0,48).join('')}${characters.length>48?'…':''}”`;
}
/** Keep the first actual edit in view, even past a long common prefix.
 * All offsets and clipping boundaries count Unicode code points. */
export function changedTextExcerpts(before:string, after:string, limit:number): [string,string] {
  const left = Array.from(before), right = Array.from(after);
  let first = 0;
  while (first < left.length && first < right.length && left[first] === right[first]) first++;
  const extract = (chars: string[]) => {
    if (chars.length <= limit) return chars.join('');
    const start = Math.min(Math.max(0,first-Math.floor(limit/3)), chars.length-limit);
    return (start?'…':'') + chars.slice(start,start+limit).join('') + (start+limit<chars.length?'…':'');
  };
  return [extract(left),extract(right)];
}
export function describeTableLocation(table:Pick<NestedTable,'section'|'paragraph'|'control'>&Partial<Pick<NestedTable,'ancestors'>>){
  const owner=table.ancestors?` ${table.ancestors.map(step=>`${step.controlIndex+1}번 표의 ${step.cellIndex+1}번째 셀`).join(' → ')}의 중첩 표`:' 표';
  return `${table.section+1}구역 ${table.paragraph+1}문단${owner} (${table.control+1}번)`;
}
export function describeShapeFillLocation({section,paragraph,control}:Pick<NonNullable<Receipt['shapeFill']>,'section'|'paragraph'|'control'>){
  return `${section+1}구역 ${paragraph+1}문단 도형 (개체 ${control+1}번) · 채우기`;
}

function tables(structure:Structure):DisplayTable[] {
  return [...structure.tables,...(structure.nestedTables ?? [])].map(table=>{
    const fields=table.cells.map(cell=>[cell.row,cell.column,cell.rowSpan,cell.columnSpan,cell.text,
      'properties' in cell ? cell.properties : undefined,'characters' in cell ? cell.characters : undefined,
      'paragraphProperties' in cell ? cell.paragraphProperties : undefined, cellObjects(cell)]);
    const label=describeTableLocation(table);
    return {...table,label,datum:JSON.stringify(['ancestors' in table,dimension(table),fields,'pagination' in table?table.pagination:null,'headerRows' in table?table.headerRows:null])};
  });
}

export function describeAgentChanges(receipt:Receipt):readonly string[] {
  const previous=cached.get(receipt);
  if(previous)return previous;
  const lines=describeStructureChanges(receipt);
  cached.set(receipt,lines);
  return lines;
}

const contentOnly=<T extends {editable:boolean;reason?:string}>({editable,reason,...content}:T)=>content;
function sectionSettings(section:Structure['sections'][number]){
  return {
    '용지·여백':section.page,'다단':section.columns,'기본 탭':section.defaultTabSpacingPt,
    '머리말·꼬리말':section.headerFooters?.map(({deletable,creatable,...item})=>contentOnly(item)),
    '쪽 배경':section.pageBackgrounds?.map(({gradientEditable,...item})=>contentOnly(item)),
    '쪽 테두리 머리말·꼬리말 포함':section.pageBorderInclusion?.entries,
    '저장된 바탕쪽':section.masterPages&&{hiddenOnFirstPage:section.masterPages.hiddenOnFirstPage,pages:section.masterPages.pages.map(contentOnly)},
    '줄 번호':section.lineNumbers&&contentOnly(section.lineNumbers),
  };
}

const mm=new Intl.NumberFormat('ko-KR',{maximumFractionDigits:2});
function describePageChanges(before:Structure['sections'][number]['page'],after:Structure['sections'][number]['page']){
  const dimensions=[['width','용지 너비'],['height','용지 높이'],['marginLeft','왼쪽 여백'],['marginRight','오른쪽 여백'],
    ['marginTop','위 여백'],['marginBottom','아래 여백'],['marginHeader','머리말 여백'],['marginFooter','꼬리말 여백']] as const;
  const details=dimensions.flatMap(([key,label])=>{
    const from=before[key],to=after[key];
    return typeof from==='number'&&typeof to==='number'&&from!==to?[`${label} ${mm.format(from*25.4/7200)} → ${mm.format(to*25.4/7200)} mm`]:[];
  });
  if(typeof before.landscape==='boolean'&&typeof after.landscape==='boolean'&&before.landscape!==after.landscape){
    details.unshift(`방향 ${before.landscape?'가로':'세로'} → ${after.landscape?'가로':'세로'}`);
  }
  return details;
}
function changedSectionSettings(before:Structure['sections'][number],after:Structure['sections'][number]){
  const old=sectionSettings(before),next=sectionSettings(after);
  return Object.keys(old).filter(label=>!equal(old[label as keyof typeof old],next[label as keyof typeof next]));
}

function backgroundLabel(background:AgentPageBackground):string|undefined{
  if(background.fillType==='none')return '없음';
  if(background.fillType==='solid'&&background.color)return `단색 ${background.color}`;
  if(background.fillType==='gradient'&&background.linearGradient){
    const {colors,angle}=background.linearGradient;
    return `그러데이션 ${colors.join(' ~ ')} · ${angle}°`;
  }
}

function describeBackgroundChanges(before:Structure['sections'][number],after:Structure['sections'][number]):string[]{
  const parity={both:'기본',even:'짝수 쪽',odd:'홀수 쪽'} as const;
  const changes=(after.pageBackgrounds??[]).flatMap(next=>{
    const previous=before.pageBackgrounds?.find(item=>item.kind===next.kind);
    if(!previous)return [];
    const from=backgroundLabel(previous),to=backgroundLabel(next);
    return from&&to&&from!==to?[{kind:next.kind,text:`${from} → ${to}`}]:[];
  });
  if(changes.length===3&&changes.every(change=>change.text===changes[0].text)){
    return [`쪽 배경 (양쪽) ${changes[0].text}`];
  }
  return changes.map(change=>`쪽 배경 (${parity[change.kind]}) ${change.text}`);
}

const pageKinds={both:'양쪽 기본',even:'짝수 쪽',odd:'홀수 쪽'} as const;
type Section=Structure['sections'][number];
const storedMm=new Intl.NumberFormat('ko-KR',{maximumFractionDigits:3});
export const lineNumberRestartLabels={page:'쪽마다 새 번호',section:'구역마다 새 번호',continuous:'이어 매기기'} as const;

function describeColumnChanges(before:Section,after:Section):string[]{
  if(!before.columns||!after.columns)return [];
  const types:Readonly<Record<number,string>>={0:'일반',1:'배분',2:'평행'};
  const typeLabel=(value:unknown)=>typeof value==='number'?types[value]:undefined;
  const countLabel=(value:unknown)=>typeof value==='number'&&Number.isSafeInteger(value)&&value>0?`${value}단`:undefined;
  const widthLabel=(value:unknown)=>typeof value==='boolean'?(value?'같음':'다름'):undefined;
  const gapLabel=(value:unknown)=>typeof value==='number'&&Number.isSafeInteger(value)?`${storedMm.format(value*25.4/7200)} mm`:undefined;
  const {columns:old}=before,{columns:next}=after;
  const details=[
    ['단 수',countLabel(old.columnCount),countLabel(next.columnCount)],
    ['단 종류',typeLabel(old.columnType),typeLabel(next.columnType)],
    ['단 너비',widthLabel(old.sameWidth),widthLabel(next.sameWidth)],
    ['저장된 단 간격',gapLabel(old.spacing),gapLabel(next.spacing)],
  ].flatMap(([label,from,to])=>from&&to&&from!==to?[`${label} ${from} → ${to}`]:[]);
  return details.length?[`다단 · ${details.join(', ')}`]:[];
}

function describeSectionTabChanges(before:Section,after:Section):string[]{
  const from=before.defaultTabSpacingPt,to=after.defaultTabSpacingPt;
  return from!==undefined&&to!==undefined&&from!==to?[`기본 탭 ${from} → ${to} pt`]:[];
}

function describeLineNumberChanges(before:Section,after:Section):string[]{
  const old=before.lineNumbers,next=after.lineNumbers;
  if(!old||!next)return [];
  const details:string[]=[];
  if(old.enabled!==next.enabled)details.push(next.enabled?'꺼짐 → 켜짐':'켜짐 → 꺼짐');
  if(next.enabled){
    const fields=[
      ['매기기',old.restart&&lineNumberRestartLabels[old.restart],next.restart&&lineNumberRestartLabels[next.restart]],
      ['표시 간격',`${old.countBy}줄`,`${next.countBy}줄`],
      ['시작 번호',String(old.startNumber),String(next.startNumber)],
      ['본문과의 간격',`${storedMm.format(old.distanceMm)} mm`,`${storedMm.format(next.distanceMm)} mm`],
    ];
    for(const [label,from,to] of fields){
      if(!to)continue;
      if(!old.enabled)details.push(`${label} ${to}`);
      else if(from&&from!==to)details.push(`${label} ${from} → ${to}`);
    }
  }
  return details.length?[`줄 번호 · ${details.join(', ')}`]:[];
}

function describeHeaderFooterChanges(before:Section,after:Section):string[]{
  return (after.headerFooters??[]).flatMap(next=>{
    const old=before.headerFooters?.find(item=>item.story===next.story&&item.pageKind===next.pageKind);
    if(!old||old.exists===null||next.exists===null)return [];
    const label=`${next.story==='header'?'머리말':'꼬리말'} (${pageKinds[next.pageKind]})`;
    if(old.exists!==next.exists){
      const story=next.exists?next:old;
      const text=story.textTruncated?'':` · ${textExcerpt(story.text,'(빈 문구)')}`;
      return [`${label} ${next.exists?'추가':'삭제'}${text}`];
    }
    if(!old.exists||old.textTruncated||next.textTruncated||old.text===next.text)return [];
    const [from,to]=changedTextExcerpts(old.text.replace(/\r?\n/gu,'↵'),next.text.replace(/\r?\n/gu,'↵'),48);
    return [`${label} · 문구 ${from?'“'+from+'”':'(빈 문구)'} → ${to?'“'+to+'”':'(빈 문구)'}`];
  });
}

function describeBorderInclusionChanges(before:Section,after:Section){
  const previous=before.pageBorderInclusion?.entries,next=after.pageBorderInclusion?.entries;
  if(!previous||!next)return [];
  const changes=next.flatMap(entry=>{
    const old=previous.find(value=>value.kind===entry.kind);
    if(!old)return [];
    const details=([['headerInside','머리말'],['footerInside','꼬리말']] as const).flatMap(([flag,label])=>
      old[flag]===entry[flag]?[]:[`${label} ${old[flag]?'포함':'제외'} → ${entry[flag]?'포함':'제외'}`]);
    return details.length?[{kind:entry.kind,text:details.join(', ')}]:[];
  });
  const label='쪽 테두리 머리말·꼬리말 포함';
  if(changes.length===3&&changes.every(change=>change.text===changes[0].text))return [`${label} (양쪽) · ${changes[0].text}`];
  return changes.map(change=>`${label} (${pageKinds[change.kind]}) · ${change.text}`);
}

function describeStoredMasterChanges(before:Section,after:Section){
  if(!before.masterPages||!after.masterPages)return [];
  const previous=before.masterPages.pages,next=after.masterPages.pages;
  const changes:string[]=[];
  const excerpt=(text:string)=>textExcerpt(text,'(빈 문구)');
  for(const kind of ['both','odd','even'] as const){
    const old=previous.find(page=>page.kind===kind),page=next.find(page=>page.kind===kind);
    const label=`저장된 바탕쪽 (${pageKinds[kind]})`;
    if(!old||!page){
      const changed=page??old;
      if(changed)changes.push(`${label} ${page?'추가':'삭제'} · ${excerpt(changed.text)}`);
      continue;
    }
    const fields=[['xMm','가로 위치','mm'],['yMm','세로 위치','mm'],['fontSizePt','글자 크기','pt']] as const;
    const details=fields.flatMap(([key,name,unit])=>old[key]===page[key]?[]:[`${name} ${mm.format(old[key])} → ${mm.format(page[key])} ${unit}`]);
    if(old.text!==page.text){
      const [from,to]=changedTextExcerpts(old.text.replace(/\r?\n/gu,'↵'),page.text.replace(/\r?\n/gu,'↵'),48);
      details.unshift(`문구 ${from?'“'+from+'”':'(빈 문구)'} → ${to?'“'+to+'”':'(빈 문구)'}`);
    }
    if(old.color!==page.color)details.push(`글자색 ${old.color} → ${page.color}`);
    if(old.bold!==page.bold)details.push(`진하게 ${old.bold?'켜짐':'꺼짐'} → ${page.bold?'켜짐':'꺼짐'}`);
    if(details.length)changes.push(`${label} · ${details.join(', ')}`);
  }
  const wasHidden=before.masterPages.hiddenOnFirstPage,isHidden=after.masterPages.hiddenOnFirstPage;
  if(typeof wasHidden==='boolean'&&typeof isHidden==='boolean'&&wasHidden!==isHidden){
    changes.push(`첫 쪽 바탕쪽 ${wasHidden?'숨김':'표시'} → ${isHidden?'숨김':'표시'}`);
  }
  return changes;
}

export function describeStructureChanges(receipt:StructureChangeInput):string[] {
  const {beforeStructure:before,afterStructure:after}=receipt;
  const changes:string[]=[];
  if(receipt.shapeFill){
    const {before,after}=receipt.shapeFill;
    changes.push(`${describeShapeFillLocation(receipt.shapeFill)} ${before} → ${after}`);
  }
  if(receipt.nestedCaption){
    const {target,paragraph,before:original,after:replacement}=receipt.nestedCaption;
    const table=before?.nestedTables?.find(item=>item.id===target);
    if(table){
      const [from,to]=changedTextExcerpts(original,replacement,90);
      changes.push(`${describeTableLocation(table)} · 캡션 ${paragraph+1}번째 문단 · ${from||'(빈 문단)'} → ${to}`);
    }
  }
  if(receipt.nestedCaptionAttachmentPreview){
    const preview=receipt.nestedCaptionAttachmentPreview;
    const table=after?.nestedTables?.find(item=>item.id===preview.target);
    if(table)changes.push(`${describeTableLocation(table)} · ${preview.page+1}쪽 표 ${preview.direction==='Top'?'위':'아래'} ${preview.lineCount}줄 · 캡션 없음 → “${preview.text}”`);
  }
  if(receipt.nestedCaptionRemovalPreview){
    const preview=receipt.nestedCaptionRemovalPreview;
    const table=after?.nestedTables?.find(item=>item.id===preview.target);
    if(table)changes.push(`${describeTableLocation(table)} · ${preview.page+1}쪽 위쪽 캡션 “${preview.text}” 삭제 · 표가 ${Math.abs(preview.shiftPx).toFixed(1)}px 위로 이동`);
  }
  if(receipt.nestedCaptionPreview){
    const {before:original,after:replacement}=receipt.nestedCaptionPreview;
    const table=after?.nestedTables?.find(item=>item.id===replacement.target);
    if(table&&original.target===replacement.target&&original.paragraph===replacement.paragraph){
      const directions={Top:'표 위',Bottom:'표 아래',Left:'표 왼쪽',Right:'표 오른쪽'} as const;
      const location=(value:typeof original)=>`${value.page+1}쪽 ${directions[value.direction]}`;
      const fromLocation=location(original),toLocation=location(replacement);
      const details:string[]=[];
      if(original.text!==replacement.text){
        const [from,to]=changedTextExcerpts(original.text,replacement.text,90);
        details.push(`문구 ${from?'“'+from+'”':'(빈 문단)'} → ${to?'“'+to+'”':'(빈 문단)'}`);
      }
      if(original.lineCount!==replacement.lineCount)details.push(`글줄 수 ${original.lineCount}줄 → ${replacement.lineCount}줄`);
      if(details.length||fromLocation!==toLocation){
        const position=fromLocation===toLocation?toLocation:`${fromLocation} → ${toLocation}`;
        changes.push(`${describeTableLocation(table)} · ${position} 캡션 ${replacement.paragraph+1}번째 문단${details.length?' · '+details.join(', '):''}`);
      }
    }
  }
  if(receipt.storedCharacterStyle){
    const {section,paragraph,start,count,name}=receipt.storedCharacterStyle;
    changes.push(`${section+1}구역 ${paragraph+1}문단 · ${start+1}번째부터 ${count}자 · 글자 스타일 ${name}`);
  }
  if(receipt.metadata){
    const {before:previous,after:next}=receipt.metadata;
    const count=Object.keys(previous).filter(key=>previous[key as keyof typeof previous]!==next[key as keyof typeof next]).length;
    if(count)changes.push(`문서 요약 속성 ${count}개 변경`);
  }
  if(!before||!after)return changes;
  if(before.sections.length!==after.sections.length)changes.push(`구역 수 ${before.sections.length}개 → ${after.sections.length}개`);
  const split=receipt.sectionSplit?.sourceSection;
  const created=split!==undefined&&after.sections.length===before.sections.length+1&&before.sections[split]?split+1:undefined;
  if(created!==undefined){
    const fields=changedSectionSettings(before.sections[created-1],after.sections[created]);
    changes.push(`새 구역 ${created+1} 추가${fields.length?` · ${fields.join(', ')} 변경`:''}`);
    const page=describePageChanges(before.sections[created-1].page,after.sections[created].page);
    if(page.length)changes.push(`${created+1}구역 · ${page.join(', ')}`);
  }
  const removal=receipt.sectionRemoval;
  const removed=removal&&before.sections.length===after.sections.length+1&&before.sections[removal.removedSection]?removal.removedSection:undefined;
  if(removed!==undefined)changes.push(removal?.reason==='merge'?`${removed+1}구역을 ${removed}구역에 합침`:`빈 ${removed+1}구역 삭제`);
  for(const [index,old] of before.sections.entries()){
    if(index===removed)continue;
    const replacement=after.sections[index+(created!==undefined&&index>=created?1:0)-(removed!==undefined&&index>removed?1:0)];
    if(!replacement)continue;
    const page=describePageChanges(old.page,replacement.page);
    const columns=describeColumnChanges(old,replacement);
    const tabs=describeSectionTabChanges(old,replacement),numbering=describeLineNumberChanges(old,replacement);
    const background=describeBackgroundChanges(old,replacement);
    const border=describeBorderInclusionChanges(old,replacement),master=describeStoredMasterChanges(old,replacement);
    const headers=describeHeaderFooterChanges(old,replacement);
    const detailBySetting={'용지·여백':page,'다단':columns,'기본 탭':tabs,'줄 번호':numbering,'쪽 배경':background,'쪽 테두리 머리말·꼬리말 포함':border,'저장된 바탕쪽':master,'머리말·꼬리말':headers};
    const changed=changedSectionSettings(old,replacement).filter(label=>!detailBySetting[label as keyof typeof detailBySetting]?.length);
    if(changed.length)changes.push(`${replacement.index+1}구역 · ${changed.join(', ')} 변경`);
    if(page.length)changes.push(`${replacement.index+1}구역 · ${page.join(', ')}`);
    if(background.length)changes.push(`${replacement.index+1}구역 · ${background.join(', ')}`);
    for(const item of [...columns,...tabs,...numbering,...border,...master,...headers])changes.push(`${replacement.index+1}구역 · ${item}`);
  }
  const originals=tables(before);
  const remaining=new Map(tables(after).map(table=>[table.id,table]));
  let movedWithSection: DisplayTable | undefined;
  if (removed !== undefined && removed > 0 && removal?.reason === 'merge') {
    const fromRemovedSection = originals.filter(table => table.section === removed);
    const [original] = fromRemovedSection;
    if (fromRemovedSection.length === 1 && !('ancestors' in original)) {
      const leftParagraphs = before.paragraphs.filter(paragraph => paragraph.id.startsWith(`s${removed - 1}p`)).length;
      const target = remaining.get(`s${removed - 1}p${original.paragraph + leftParagraphs - 1}t${original.control}`);
      if (leftParagraphs > 0 && target && dimension(target) === dimension(original)
        && equal(original.cells.map(cell => cell.text), target.cells.map(cell => cell.text))) {
        movedWithSection = original;
        remaining.delete(target.id);
        changes.push(`${original.label} → ${target.label} 이동 (${dimension(target)})`);
        const previousTab = before.sections[removed].defaultTabSpacingPt;
        const inheritedTab = after.sections[removed - 1].defaultTabSpacingPt;
        if (previousTab !== undefined && inheritedTab !== undefined && previousTab !== inheritedTab) {
          changes.push(`${target.label} · 기본 탭 ${previousTab} → ${inheritedTab}pt`);
        }
      }
    }
  }
  const equalContent=new Map<string,Set<string>>();
  for(const table of remaining.values()){
    const ids=equalContent.get(table.datum)??new Set<string>();
    ids.add(table.id);equalContent.set(table.datum,ids);
  }
  // Preserve identical tables at the same address before matching moved content.
  const movedOrChanged=originals.filter(old=>{
    if (old === movedWithSection) return false;
    if(remaining.get(old.id)?.datum!==old.datum)return true;
    remaining.delete(old.id);
    equalContent.get(old.datum)?.delete(old.id);
    return false;
  });
  // An inserted body paragraph can move otherwise identical tables to new native IDs.
  const changed:DisplayTable[]=[];
  for(const old of movedOrChanged){
    const matches=equalContent.get(old.datum);
    const identical=matches?.values().next().value;
    if(identical){remaining.delete(identical);matches?.delete(identical);}
    else changed.push(old);
  }
  for(const old of changed){
    const replacement=remaining.get(old.id);
    if(!replacement){changes.push(`${old.label} 삭제 (${dimension(old)})`);continue;}
    remaining.delete(old.id);
    if(old.rows!==replacement.rows||old.columns!==replacement.columns){changes.push(`${old.label} 크기 ${dimension(old)} → ${dimension(replacement)}`);continue;}
    const byAddress=new Map(replacement.cells.map(cell=>[`${cell.row}/${cell.column}`,cell]));
    const texts=old.cells.flatMap(cell=>{
      const next=byAddress.get(`${cell.row}/${cell.column}`);
      return next&&cell.text!==next.text?[{before:cell,after:next}]:[];
    });
    const positions=texts.slice(0,4).map(({before})=>cellAddress(before));
    const details=texts.length?[`내용 ${texts.length}셀 · ${positions.join(', ')}`]:[];
    const objects=old.cells.flatMap(cell=>{
      const next=byAddress.get(`${cell.row}/${cell.column}`);
      return next?changedCellObjects(cell,next).map(change=>`${replacement.label} · ${cellAddress(next)} ${change}`):[];
    });
    if(objects.length)details.push(`계산식·그림 ${objects.length}건`);
    const geometry:string[]=[];
    for(const [axis,label] of [['width','저장 너비'],['height','저장 높이']] as const){
      let count=0;
      for(const cell of old.cells){
        const next=byAddress.get(`${cell.row}/${cell.column}`);
        if(!next||!('properties' in cell)||!('properties' in next))continue;
        const from=cell.properties[axis],to=next.properties[axis];
        if(typeof from!=='number'||typeof to!=='number'||from===to)continue;
        if(count<4)geometry.push(`${replacement.label} · ${cellAddress(next)} ${label} ${mm.format(from*25.4/7200)} → ${mm.format(to*25.4/7200)} mm`);
        count++;
      }
      if(count)details.push(`${label} ${count}셀`);
    }
    details.push(...describeTablePolicyChanges(old,replacement));
    const spans=old.cells.filter(cell=>{
      const next=byAddress.get(`${cell.row}/${cell.column}`);
      return !next||next.rowSpan!==cell.rowSpan||next.columnSpan!==cell.columnSpan;
    }).length;
    if(spans)details.push(`셀 합치기·나누기 ${spans}셀`);
    changes.push(`${replacement.label} (${dimension(replacement)}) · ${details.join(', ')||'셀 서식'} 변경`);
    const unreviewedTexts=texts.filter(({after})=>!receipt.reviewedCellTexts?.some(cell=>
      cell.target===replacement.id&&cell.row===after.row&&cell.column===after.column));
    for(const {before,after} of unreviewedTexts.slice(0,4)){
      const [from,to]=changedTextExcerpts(before.text.replace(/\r?\n/gu,'↵'),after.text.replace(/\r?\n/gu,'↵'),48);
      changes.push(`${replacement.label} · ${cellAddress(after)} ${from?'“'+from+'”':'(빈 셀)'} → ${to?'“'+to+'”':'(빈 셀)'}`);
    }
    changes.push(...objects,...geometry);
  }
  for(const table of remaining.values())changes.push(`${table.label} 추가 (${dimension(table)})`);
  if(!equal(before.unsupportedControls,after.unsupportedControls))changes.push('문서에서 읽을 수 있는 개체 종류 목록 변경');
  if(receipt.before!==undefined&&receipt.before===receipt.after&&created===undefined&&removed===undefined){
    const old=new Map(before.paragraphs.map(item=>[item.id,item]));
    if(before.sections.length===after.sections.length&&before.paragraphs.length===after.paragraphs.length&&
       before.paragraphs.every((paragraph,index)=>paragraph.id===after.paragraphs[index].id)){
      for(const paragraph of after.paragraphs){
        const detail=describePageHideChange(old.get(paragraph.id),paragraph);
        if(detail)for(const change of detail.changes)changes.push(`${detail.page}쪽 · ${change}`);
      }
    }
    const formats=after.paragraphs.filter(item=>{
      const previous=old.get(item.id);
      return previous&&(!equal(previous.characters,item.characters)||!equal(previous.paragraph,item.paragraph)||!equal(previous.style,item.style));
    }).length;
    if(formats)changes.push(`본문 문단 ${formats}개의 글자·문단 모양 변경`);
  }
  return changes.length>16?[...changes.slice(0,16),`다른 구조 변경 ${changes.length-16}건`]:changes;
}

/** Excerpts use the engine receipt, never the model's proposed changes. */
export function showBodyChangeExcerpt(element: HTMLElement, receipt: Receipt): void {
  element.replaceChildren();
  if (receipt.before === receipt.after) { element.hidden=true; return; }
  const before=receipt.before.split('\n'), after=receipt.after.split('\n');
  let start=0, oldEnd=before.length, newEnd=after.length;
  while(start<oldEnd && start<newEnd && before[start]===after[start]) start++;
  while(oldEnd>start && newEnd>start && before[oldEnd-1]===after[newEnd-1]) {oldEnd--;newEnd--;}
  const [left,right]=changedTextExcerpts(before.slice(start,Math.min(start+6,oldEnd)).join('\n'),
    after.slice(start,Math.min(start+6,newEnd)).join('\n'),700);
  const create=(kind:'del'|'ins',text:string,end:number)=>{
    if(end===start)return;
    const value=document.createElement(kind);
    value.style.cssText='display:block;white-space:pre-wrap;overflow-wrap:anywhere';
    value.textContent=text+(end-start>6?'\n…':'');
    element.append(value);
  };
  const summary=document.createElement('p');summary.textContent=`본문 ${start+1}행부터 바뀐 부분`;
  element.append(summary);create('del',left,oldEnd);create('ins',right,newEnd);element.hidden=false;
}
