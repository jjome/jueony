# 2026-12-20 구현 회차의 위험 목록과 시험 결과

## 시험 결과

- 기능별 문서 157가지를 HWP와 HWPX로 저장해 한글 2024에서 열고 되돌려 비교했다. 아래 "추정으로 저장" 항목 가운데 줄 번호, 바탕쪽, 메모와 메모 모양, 세로쓰기, 글맵시, 양식 목록, 그림자, 그림 효과는 이 비교로 실제 저장 자리를 확인해 고쳤다.
- 한글 97과 HWPML로 저장한 문서를 한글 2024에서 열어 글, 표, 그림, 각주를 확인했다. DOCX, RTF, ODT, HTML은 주어니로 다시 열어 확인했고, Word나 LibreOffice로는 열어 보지 않았다.
- 저장소의 문서 520개에서 글자 하나를 치고 지웠을 때 482개는 화면이 그대로였다. 38개는 줄이나 표의 자리가 움직인다.
- 시험하지 않은 것: 암호와 배포용 문서를 한글에서 여는 것, 종이 인쇄, 메일·번역처럼 바깥으로 보내는 것, 화면 찍기, PDF/A 검증, 점자 규정 대조.

## 시험 전에 적은 위험

구현한 작업들이 남긴 위험과 추정 목록이다. 작업 이름은 통합 커밋의 이름과 같다. 시험 전에 적은 그대로 둔다.

Data safety (stored by inference, not measured in Hangul):
- SECTION: HWP line numbers in last 9 bytes of the section record; own stream /JueonyLineNumbers. Section/page edits no longer require the raw HWP stream to re-serialize byte for byte.
- MASTER: HWP 임의 쪽/맨 위로/겹치게 in spare bits 0x04/0x08/0x10 and bytes 20-21 of the list header.
- MEMO: HWP memo shape storage; Jueony-only record for list items of 목록 상자.
- OBJDRAW: HWP text art record layout and shape codes from memory; only WAVE2 fitted.
- CELLPROP: 자동으로 나뉜 경계선 in the diagonal slot.
- VERTICAL: 머리말 세로쓰기 HWPX only.
- TABLEOPS: 200 -> 4000 cell limit in witnessed_tracks.rs may change layout of big merged tables.
Behaviour: unedited files save to the same bytes; horizontal layout unchanged; connectors follow when moved by property dialog (follow_connectors).
Guessed values: margin presets, label sizes, 단 이동 keys, shade step, object step 0.1 mm, 원고지.
Partly done: tables do not split in vertical sections; numbering dialog 7 levels; note boxes stay modal; text box memos only on the word; insert table in merged/nested cells refused; 빠른 내어쓰기 refused in cells; fan diagonals; 여러 문서 끼워 넣기.
- SHAPEPROP: changed the order of HWP picture brightness/contrast fields (affects existing files); HWPX pictures now write stored lineShape; HWP text box link numbers, picture effect units, skew direction unmeasured. Shift+PageUp/Down/Home/End on objects changed meaning.
- SECURITY: write password and HWP distribution password encoding unconfirmed in Hangul; drafts of protected documents now encrypted. PICTURE's linked pictures must call security_allows; FORMATS/PRINT/PICTURE copies should use encode_companion; new clipboard writers should call clipboard::check_copy_allowed.
- PRINT: custom properties in a private HWP stream; PDF/A not validated.
- REVIEW: tracked-change, protection-hash and history storage never compared with a Hangul file; HWPX oldshapeID is our own attribute. Typing speed while tracking. Saving while a hidden view is on.
- FORMATS: exports must respect document password/distribution limits (check at merge); conversions run on the window thread; real Hangul may not open the .hwp 3.0 output.
- PICTURE: video storage (hp:video, $vid) from memory; empty never-saved slots for linked pictures. Linked pictures on local drives are read when a document opens (not governed by the security level).
- XMLBRAILLE: braille tables not checked against the printed rules; XMLTemplate streams never opened in Hangul.
- VIEW: 화면 잠금 meaning assumed; 세벌식 tables from memory; IME in panes 2-4; old floating palettes removed.
- FIND: TOC field command from memory; bibliography field command is ours; HWP custom properties (PRINT's private stream) not read by 문서 속성 삽입.
- CHARTART: charts are folded to OLE storage on open and written as hp:chart on HWPX save: unedited chart files must keep their bytes/meaning; HWP chart without legacy Contents in Hangul; legacy Contents keeps old data after an edit.
- RIBBON: Alt tab letters from memory; repaint speed (tabs and pressed states worked out on every repaint); groups fold at narrow widths.
- GAPMISC (first): background save correctness and bytes; PDF/preview now from a copied document; tracked table/object changes recorded whole; 현재 설정 값을 새 문서에 적용 rewrites the 바탕 문서 file; HTML 종류 and 조건식 syntax are our own.
- GAPNOTE: text typed on an open note/header/master screen is not in recovery copies until the screen closes; undo through closed screens (12 kept); notes split over two pages; memos over several paragraphs.
- GAPVERT: text boxes open as an editing screen (grow with text); tables divided by rows in vertical sections (unmeasured); header/master screens in vertical sections; 글맵시 envelopes by name only.
- GAPCELL: objects in cells are addressed by a run-time number in BodyObjectAddress.control (must never reach a stored file, macro or agent record); captions now allowed on files whose section re-serializes differently.
