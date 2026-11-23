// Canonical provider-neutral wire shape; semantic validation remains in this module's domain.
export const controlKinds = ['list_document_tabs','new_document_tab','save_active_document','activate_document_tab','close_document_tab','set_document_metadata','set_shape_fill','apply_body_footnote_character_style','apply_cell_endnote_character_style','apply_textbox_character_style','attach_nested_table_caption','remove_nested_table_top_caption','replace_nested_caption','insert_table_formula_field','update_table_formula_field','replace_cell_paragraph','split_table_cell_into','split_table','attach_table','split_table_cell','merge_table_cells','set_table_header','set_table_pagination','set_next_paragraph_style','rename_paragraph_style','create_paragraph_style','set_paragraph_outline','set_basic_numbering','clone_paragraph_numbering','set_basic_bullet','set_paragraph_list','format_paragraph_decoration','set_paragraph_tabs','add_bookmark','rename_bookmark','delete_bookmark','create_header_footer','delete_header_footer','format_header_footer_paragraph','format_header_footer','set_header_footer_text','merge_sections','remove_empty_section','split_section','format_characters', 'format_paragraph', 'fill_table_series', 'create_table', 'set_table_cell', 'format_table_cells', 'set_page_setup','set_page_border_inclusion','insert_table_row','insert_table_column','delete_table_row','delete_table_column','apply_paragraph_style','set_columns','set_page_hide','set_section_tabs','set_line_numbers','set_page_background','set_master_page_text','delete_master_page'];
const text = { type: 'string' }, number = { type: 'number' }, bool = { type: 'boolean' }, integer = { type: 'integer', minimum: 0 };
const object = properties => ({ type: 'object', properties, required: Object.keys(properties) });
const properties = values => ({ type: 'object', properties: values });
const characters = {bold:bool,italic:bool,underline:bool,strikethrough:bool,fontSizePt:number,color:text,fontFamily:text,ratioPercent:integer,spacingPercent:{type:'integer'},superscript:bool,subscript:bool};
const storedStyle = object({styleId:{type:'integer',minimum:0,maximum:255},start:integer,count:{type:'integer',minimum:1,maximum:4000},originalText:text});
const pageDimensions = {widthMm:number,heightMm:number,landscape:bool,marginLeftMm:number,marginRightMm:number,marginTopMm:number,marginBottomMm:number,marginHeaderMm:number,marginFooterMm:number};
const pageBorderFlags = {headerInside:bool,footerInside:bool};
const formulaFormat = {type:'string',enum:['%g','%g,','%.0f','%.0f,','%.1f','%.1f,','%.2f','%.2f,']};
const operation = (kind, fields) => object({ kind: { type: 'string', enum: [kind] }, ...fields });
export function controlSchemas() {
 return [
  ...['list_document_tabs','new_document_tab','save_active_document'].map(kind=>operation(kind,{contextStamp:{type:'string',pattern:'^[a-f0-9]{64}$'}})),
  ...['activate_document_tab','close_document_tab'].map(kind=>operation(kind,{contextStamp:{type:'string',pattern:'^[a-f0-9]{64}$'},tabId:text})),
  operation('set_document_metadata',{originalFingerprint:{type:'string',pattern:'^[a-f0-9]{64}$'},values:object(Object.fromEntries(['title','subject','author','keywords','description'].map(k=>[k,{type:'string',maxLength:4096}])))}),
  operation('set_shape_fill',{target:{type:'string',pattern:'^s[0-9]+p[0-9]+o[0-9]+$'},originalFingerprint:{type:'string',pattern:'^[a-f0-9]{64}$'},color:{type:'string',pattern:'^#[0-9A-Fa-f]{6}$'}}),
  {...operation('apply_body_footnote_character_style',{page:integer,footnoteIndex:integer,originalText:{type:'string',maxLength:8000},originalFingerprint:{type:'string',pattern:'^[a-f0-9]{64}$'},storedStyle,paragraph:{type:'integer',enum:[0,1]}}),
    required:['kind','page','footnoteIndex','originalText','originalFingerprint','storedStyle']},
  operation('apply_cell_endnote_character_style',{target:{type:'string',pattern:'^s[0-9]+p[0-9]+t[0-9]+$'},page:integer,row:integer,column:integer,noteIndex:{type:'integer',enum:[0]},paragraph:{type:'integer',enum:[0]},originalText:{type:'string',maxLength:256},originalFingerprint:{type:'string',pattern:'^[a-f0-9]{64}$'},storedStyle}),
  operation('apply_textbox_character_style',{target:{type:'string',pattern:'^s[0-9]+p[0-9]+o[0-9]+$'},originalFingerprint:{type:'string',pattern:'^[a-f0-9]{64}$'},storedStyle}),
  {...operation('attach_nested_table_caption',{target:{type:'string',pattern:'^s[0-9]+p[0-9]+t[0-9]+c[0-9]+p[0-9]+t[0-9]+$'},text:{type:'string',minLength:1,maxLength:320},direction:{type:'string',enum:['Top']}}),
    required:['kind','target','text']},
  operation('remove_nested_table_top_caption',{target:{type:'string',pattern:'^s[0-9]+p[0-9]+t[0-9]+c[0-9]+p[0-9]+t[0-9]+$'},originalText:{type:'string',minLength:1,maxLength:320}}),
  operation('replace_nested_caption',{target:text,paragraph:{type:'integer',minimum:0,maximum:31},originalText:{type:'string',maxLength:4000},text:{type:'string',minLength:1,maxLength:4000}}),
  operation('update_table_formula_field',{target:text,row:integer,column:integer,fieldId:integer,originalCommand:text,formula:text,resultFormat:formulaFormat}),
  operation('insert_table_formula_field',{target:text,row:integer,column:integer,originalText:text,formula:text,resultFormat:formulaFormat}),
  {...operation('replace_cell_paragraph',{target:text,row:integer,column:integer,paragraph:integer,originalText:text,text,spanTexts:{type:'array',minItems:2,maxItems:128,items:text},
    spanFormats:{type:'array',minItems:1,maxItems:32,items:{type:'object',properties:{start:integer,end:integer,bold:bool,italic:bool,color:text,fontSizePt:number,storedStyleId:integer},required:['start','end']}}}),
    required:['kind','target','row','column','paragraph','originalText','text']},
  {...operation('split_table_cell_into',{target:text,row:integer,column:integer,rows:integer,columns:integer,distributeParagraphs:bool}),
    required:['kind','target','row','column','rows','columns']},
  operation('split_table',{target:text,atRow:integer}),
  operation('attach_table',{target:text,nextTarget:text}),
  operation('split_table_cell',{target:text,row:integer,column:integer}),
  operation('merge_table_cells',{target:text,startRow:integer,startColumn:integer,rowCount:integer,columnCount:integer}),
  operation('set_table_header',{target:text,headerRows:{type:'integer',minimum:0,maximum:200},repeatHeader:bool,paginationMode:{type:'string',enum:['none','cell','row']}}),
  operation('set_table_pagination',{target:text,mode:{type:'string',enum:['none','cell','row']}}),
  operation('set_next_paragraph_style',{styleId:{type:'integer',minimum:1,maximum:255},nextStyleId:{type:'integer',minimum:0,maximum:255}}),
  operation('rename_paragraph_style',{styleId:{type:'integer',minimum:1,maximum:255},name:{type:'string',minLength:1,maxLength:80}}),
  operation('create_paragraph_style',{sourceStyleId:{type:'integer',minimum:0,maximum:255},name:{type:'string',minLength:1,maxLength:80}}),
  operation('set_paragraph_outline',{target:text,enabled:bool,level:{type:'integer',minimum:0,maximum:6}}),
  operation('set_basic_numbering',{target:text,pattern:{type:'string',enum:['decimal','parenthesized','closing_parenthesis']},level:{type:'integer',minimum:0,maximum:6},startNumber:{type:'integer',minimum:1,maximum:65535}}),
  operation('clone_paragraph_numbering',{target:text,sourceDefinitionId:{type:'integer',minimum:1,maximum:200},level:{type:'integer',minimum:0,maximum:6},startNumber:{type:'integer',minimum:1,maximum:65535}}),
  operation('set_basic_bullet',{target:text,character:{type:'string',enum:['●','○','■','□','◆','◇','▶','▷']}}),
  operation('set_paragraph_list',{target:text,listKind:{type:'string',enum:['none','number','bullet']},definitionId:integer,level:{type:'integer',minimum:0,maximum:6}}),
  operation('format_paragraph_decoration',{target:text,properties:properties({borderLeft:object({style:{type:'string',enum:['none','solid']},widthMm:number,color:text}),borderRight:object({style:{type:'string',enum:['none','solid']},widthMm:number,color:text}),borderTop:object({style:{type:'string',enum:['none','solid']},widthMm:number,color:text}),borderBottom:object({style:{type:'string',enum:['none','solid']},widthMm:number,color:text}),fillType:{type:'string',enum:['none','solid']},fillColor:text,spacingLeftMm:number,spacingRightMm:number,spacingTopMm:number,spacingBottomMm:number,connect:bool,ignoreMargin:bool})}),
  operation('set_paragraph_tabs',{target:text,stops:{type:'array',maxItems:32,items:object({positionMm:number,alignment:{type:'string',enum:['left','right','center','decimal']},leader:{type:'string',enum:['none','solid','dash','dot']}})},autoLeft:bool,autoRight:bool}),
  operation('add_bookmark',{target:text,offset:integer,name:text}),
  operation('rename_bookmark',{name:text,newName:text}),
  operation('delete_bookmark',{name:text}),
  operation('create_header_footer',{section:integer,story:{type:'string',enum:['header','footer']},pageKind:{type:'string',enum:['both','odd','even']},text}),
  operation('delete_header_footer',{section:integer,story:{type:'string',enum:['header','footer']},pageKind:{type:'string',enum:['both','odd','even']},originalText:text}),
  operation('format_header_footer_paragraph',{section:integer,story:{type:'string',enum:['header','footer']},pageKind:{type:'string',enum:['both','odd','even']},originalText:text,properties:properties({alignment:{type:'string',enum:['left','right','center','justify','distribute']},lineSpacingPercent:{type:'integer',minimum:50,maximum:500}})}),
  operation('format_header_footer',{section:integer,story:{type:'string',enum:['header','footer']},pageKind:{type:'string',enum:['both','odd','even']},originalText:text,properties:properties({bold:bool,italic:bool,underline:bool,fontSizePt:number,color:text,storedStyle})}),
  operation('set_header_footer_text',{section:integer,story:{type:'string',enum:['header','footer']},pageKind:{type:'string',enum:['both','odd','even']},originalText:text,text}),
  operation('merge_sections',{rightSection:{type:'integer',minimum:1}}),
  operation('remove_empty_section',{section:integer}),
  {...operation('split_section',{target:text,offset:integer,newPageSetup:properties(pageDimensions),newPageBorder:properties(pageBorderFlags)}),required:['kind','target','offset']},
  operation('set_master_page_text',{section:integer,pageKind:{type:'string',enum:['both','even','odd']},text,xMm:number,yMm:number,fontSizePt:number,color:text,bold:bool}),
  operation('delete_master_page',{section:integer,pageKind:{type:'string',enum:['both','even','odd']}}),
  {...operation('set_page_background',{section:integer,pageKind:{type:'string',enum:['both','even','odd']},
    fillType:{type:'string',enum:['none','solid','gradient']},color:text,endColor:text,angle:{type:'integer',minimum:0,maximum:360}}),
    required:['kind','section','pageKind','fillType','color']},
  operation('set_section_tabs',{section:integer,spacingPt:{type:'number',minimum:0.1,maximum:9999}}),
  operation('set_line_numbers',{section:integer,enabled:bool,restart:{type:'string',enum:['page','section','continuous']},countBy:{type:'integer',minimum:1,maximum:65535},startNumber:{type:'integer',minimum:1,maximum:65535},distanceMm:{type:'number',minimum:0,maximum:50}}),
  operation('apply_paragraph_style',{target:text,styleId:integer}),
  operation('set_columns',{section:integer,count:{type:'integer',minimum:1,maximum:6},spacingMm:number}),
  operation('set_page_hide',{target:text,properties:properties({hideHeader:bool,hideFooter:bool,hideMasterPage:bool,hideBorder:bool,hideFill:bool,hidePageNum:bool})}),
  operation('format_characters', { target: text, properties: properties({...characters,
    storedStyle,
  }) }),
  operation('format_paragraph', { target: text, properties: properties({ alignment: text, lineSpacingPercent: number, marginLeftMm: number, marginRightMm: number, indentMm: number, beforeMm: number, afterMm: number, keepWithNext: bool, keepLines: bool, pageBreakBefore: bool }) }),
  {...operation('fill_table_series',{target:text,startRow:integer,startColumn:integer,endRow:integer,endColumn:integer,mode:{type:'string',enum:['days','months','years','formula','calculated-value']},axis:{type:'string',enum:['rows','columns']}}),
   required:['kind','target','startRow','startColumn','endRow','endColumn','mode']},
  operation('create_table', { after: text, resultId: text, rows: { type: 'array', items: { type: 'array', items: text } } }),
  {...operation('set_table_cell', {target:text,row:integer,column:integer,originalText:text,text,paragraph:integer,spanTexts:{type:'array',minItems:2,maxItems:128,items:text}}),
    required:['kind','target','row','column','originalText','text']},
  operation('format_table_cells', { target: text, startRow: integer, rowCount: integer, startColumn: integer, columnCount: integer, properties: properties({ ...characters, background: text, alignment: text, verticalAlignment: text, equalizeColumns:bool,columnWidthMm:number,equalizeRows:bool,rowHeightMm:number, paddingMode:{type:'string',enum:['custom','table']},paddingLeftMm:number,paddingRightMm:number,paddingTopMm:number,paddingBottomMm:number }) }),
  operation('set_page_setup', {section:integer,properties:properties({...pageDimensions,borderIncludesHeader:bool,borderIncludesFooter:bool})}),
  {...operation('set_page_border_inclusion',{sections:{type:'array',minItems:1,maxItems:100,items:integer},...pageBorderFlags}),required:['kind','sections']},
  operation('insert_table_row',{target:text,index:integer,values:{type:'array',items:text}}),
  operation('insert_table_column',{target:text,index:integer,values:{type:'array',items:text}}),
  operation('delete_table_row',{target:text,index:integer}),
  operation('delete_table_column',{target:text,index:integer}),
 ];
}
export function generationSchema(referenceIds=[]){
 const text={type:'string'},integer={type:'integer',minimum:0};
 const paragraphs={type:'array',minItems:1,maxItems:100,items:text};
 const object=(properties)=>({type:'object',properties,required:Object.keys(properties)});
 const kind=(value)=>({type:'string',enum:[value]});
 return object({
  message:text,sourceIds:{type:'array',maxItems:referenceIds.length,items:referenceIds.length?{type:'string',enum:[...new Set(referenceIds)]}:text},
  operations:{type:'array',maxItems:30,items:{anyOf:[
   object({kind:kind('create_document'),paragraphs}),
   object({kind:kind('insert_body_paragraphs'),after:text,paragraphs}),
   object({kind:kind('replace_body_text'),target:text,start:integer,count:integer,text}),
   object({kind:kind('delete_body_text'),target:text,start:integer,count:integer}),
   ...controlSchemas(),
  ]}},
 });
}


export const bodyKinds = ['create_document','insert_body_paragraphs','replace_body_text','delete_body_text'];
export const editKinds = [...bodyKinds, ...controlKinds];
export const tableAxisKinds = ['insert_table_row','insert_table_column','delete_table_row','delete_table_column'];
