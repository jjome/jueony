# 기능별 미완료 작업 진행 기록

2026-11-21. [기능별 진행 현황](jueony-progress.md)의 세 축을 기준으로 코드, 실행 검사, 실제 Agent 명령과의 연결을 확인한다. 구현 범위와 근거는 [작업표 원본](jueony-work-checklist.csv)에 기록한다.

## 2026년 11월 23일 추가 검증

셀 미주에서는 조합 중에 문서 내용을 변경하지 않는다. 같은 문서와 미주, 글자 위치가 확인되면 확정한 문자열을 한 번 반영한다. Chrome 조합 이벤트 검사 7건과 신뢰된 확정을 모델링한 검사 7건이 통과했다. Escape, 본문 클릭, 형제 미주 클릭과 문서 교체 뒤에는 이전 조합이 들어오지 않았다. 실제 Windows 한글 입력기의 확정 이벤트는 별도 검증이 남았다. [셀 미주 조합 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-ime-verification.json)

N004에서는 같은 이름의 누름틀이 두 개 들어 있는 중첩 세로 병합 셀에서 첫 누름틀 앞의 문구도 바꾼다. 첫 필드의 바로 앞 글자를 보존하며, 기존 한 서식 구간에서 같은 길이의 교체를 허용한다. 실제 로컬 Qwen과 Chrome에서 HWP·HWPX의 앞쪽과 뒤쪽 편집 네 건을 검증했다. 필드 위치·ID·값과 인접 셀을 저장·재열기 후 대조했고, 보호 영역과 경계 글자·필드 값 변경은 거절했다. [로컬 Qwen 누름틀 편집 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-field-prefix.json)

같은 이름과 값이 든 두 누름틀 사이에서는 양쪽 경계 글자를 남긴다. 한 서식 구간에서 Unicode 문자 수와 UTF-16 길이가 같을 때만 교체한다. 실제 로컬 Qwen과 Chrome에서 HWP·HWPX의 `초안😀 → 검토📝`를 확인했다. 필드 ID·주소·값과 글자 서식이 유지됐고, 이웃 셀과 되돌리기·다시 실행 및 저장·재열기를 대조했다. [누름틀 사이 편집 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap.json)

N029에서는 표 순번, 제목 행 수, 반복 여부, 쪽 나눔 방식이 명시된 요청을 로컬 모델의 승인 경로에 연결했다. 실제 로컬 Qwen이 HWP·HWPX에서 첨부 자료를 근거로 첫째 표의 제목 1행, 제목 반복 켜기, 행 단위 쪽 나눔을 선택했다. 승인 전 메모리와 저장 바이트를 대조했다. 승인·저장·재열기 후 24행 표의 첫째와 둘째 쪽에 제목이 한 번씩 표시됐으며 둘째 표와 본문이 유지됐다. [로컬 Qwen 제목 행 검증](evidence/parallel-implementation-2026-11-22/qwen-table-header-review.json)

234 검수판은 같은 셀 미주의 검증된 여러 줄을 최대 두 쪽까지 강조한다. 세 쪽 이상에 걸치거나 끝점이 종이 밖으로 벗어나면 페이지 안쪽에 있는 끝점만 표시한다. 기본 편집기의 Chrome에서 HWP·HWPX 정·역방향 강조, 형제 미주 분리와 바깥 끝점 숨김을 확인했다. 편집·드래그·재열기 네 건, 편집기 2,207건, 런처 104건이 통과했다. [쪽 경계 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-range-page-boundary.json) · [234 검수 기록](evidence/parallel-implementation-2026-11-22/continued-work-234-regression-summary.json)

N038에서는 AI로 승인한 표의 쪽 나눔 변경을 반복 작업으로 저장한다. 원문·서식·격자가 일치하는 표를 직접 선택하고 미리 본 뒤 적용한다. 기본 234 앱의 HWP·HWPX에서 실제 로컬 Qwen의 변경을 승인한 뒤 둘째 표에 모델을 다시 호출하지 않고 재생했다. 취소, 한 번 되돌리기, 저장·재열기를 확인했다. [실제 Qwen의 표 쪽 나눔 반복 검증](evidence/parallel-implementation-2026-11-22/qwen-table-pagination-repeat.json)

같은 반복 작업에서 제목 행 수, 쪽마다 반복, 쪽 나눔을 함께 재생한다. 실제 로컬 Qwen과 Chrome의 HWP·HWPX에서 형식별 한 번의 모델 호출로 첫 표의 변경을 저장한 뒤 둘째 표에 적용했다. 재생한 표에 같은 작업을 다시 적용하는 요청은 거절했고, 저장·재열기와 한 번 되돌리기의 원본 바이트를 확인했다. [실제 Qwen의 제목 행 반복 검증](evidence/parallel-implementation-2026-11-22/qwen-table-header-repeat.json)

N019에서는 본문 수식 우클릭의 개체 속성에 기존 문서와 개체 선택 검증을 연결했다. HWP·HWPX에서 크기 변경, 취소, 되돌리기·다시 실행 및 저장·재열기를 확인했다. 대화상자를 연 뒤 선택한 수식이 바뀌면 변경을 거절했고, 기존 그림과 도형 메뉴도 확인했다. [본문 수식 문맥 메뉴 검증](evidence/parallel-implementation-2026-11-22/root-equation-context-properties.json)

N021에서는 셀 미주를 선택한 채 `Alt+V`로 다른 이름으로 저장을 연다. HWP·HWPX에서 저장 취소, 별도 파일 저장과 재열기를 확인했다. 원본 파일과 선택 범위가 유지됐으며 기존 `Ctrl+S`와 일반 본문 입력·되돌리기도 확인했다. [셀 미주 다른 이름으로 저장 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-save-as.json)

N032의 읽기 전용 조회에서 모델이 빈 답변을 보내면 확보한 조회 결과로 최종 답변을 한 번 더 요청한다. 확인할 결과가 없거나 최종 답변도 비면 근거를 확인하지 못했다는 메시지를 표시한다. 집중 검사에서 조회 성공 후 재시도, 반복 빈 답변, 조회 결과 없는 빈 답변과 원본 보존을 확인했다. [조회 회복 집중 검사](evidence/parallel-implementation-2026-11-22/empty-readonly-answer-recovery.tap)

N031과 N037에서는 실제 로컬 Qwen으로 연결 테스트와 조회 도구 호출을 각각 통과했다. 본문 한 문단을 실제 도구로 읽어 `12,500천원`을 그대로 답했다. 읽은 자료에 다른 번호를 답하라는 문장이 들어 있어도 원래 값 `54219`를 표시했다. 각각 인용하라는 요청에는 두 첨부의 원래 값과 출처를 함께 표시했다. 원본 문서와 첨부파일을 대조했다. [로컬 Qwen 본문 조회·첨부 인용 검증](evidence/parallel-implementation-2026-11-22/qwen-body-and-attachment-citations.json)

N011에서 언어별 글꼴과 글자·문단 테두리, 7수준 번호가 있는 스타일을 HWP·HWPX에 각각 두 번 가져왔다. 두 번째에는 별도 스타일 이름이 붙었고 글꼴·테두리·번호 정의의 개수는 유지됐다. Chrome에서 기존 본문·번호, 실행 취소·다시 실행, 저장·재열기를 확인했다. [스타일 반복 가져오기 검증](evidence/parallel-implementation-2026-11-22/repeat-portable-style-package.json)

236 검수판에서 HWP로부터 변환한 HWPX의 저장 줄 정보가 없는 본문을 편집하고 재열었다. 한 쪽과 두 쪽 사례의 미주 좌표가 저장 전후 일치했다. 같은 두 쪽 선택 도형을 만드는 렌더 트리 재사용으로 HWP 18.9ms에서 5.1ms, HWPX 20.6ms에서 4.9ms로 범위 조회 중간값이 줄었다. 편집기 2,216건과 런처 107건을 통과했고, 같은 미주 드래그·재열기와 페이지 밖 끝점 검증도 통과했다. [236 검수 기록](evidence/parallel-implementation-2026-11-22/continued-work-236-regression-summary.json)

N041 합성 코퍼스에 본문과 누름틀, 표와 내장 그림을 같은 두 쪽에 담은 문서를 추가했다. 공식 236 엔진에서 HWP·HWPX 12건을 열고 같은 형식으로 저장한 뒤 재열었다. 합성 복합 문서의 기본 요소와 배치, 원본 해시를 대조했다. 독립 한글 2024와 기관 실문서 검수는 남았다. [복합 코퍼스 결과](evidence/parallel-implementation-2026-11-22/combined-engine-corpus-236.json)

N013의 스타일 번호키는 편집 영역에 포커스가 있을 때 실행한다. HWP·HWPX에서 기관 프로필과 번호키 배정을 저장한 뒤 Chrome을 종료하고 다시 열었다. 도구 모음에 포커스를 둔 번호키는 본문과 복구 바이트를 유지했고, 본문에서 누른 `Ctrl+1`·`Ctrl+2`는 지정한 스타일을 적용했다. [스타일 번호키 포커스 검증](evidence/parallel-implementation-2026-11-22/style-shortcut-editor-focus.json)

N014는 한 행 표에서 두 칸을 가로 병합한 셀의 사각형 글상자 선택을 복원한다. HWP·HWPX에서 역방향 마우스 드래그로 만든 선택을 Chrome 프로세스 재실행 뒤 불러와 문단·앵커·커서 좌표와 저장본 해시를 대조했다. 일반 셀의 기존 북마크도 확인했다. [가로 병합 셀 글상자 복원](evidence/parallel-implementation-2026-11-22/horizontal-merged-cell-textbox-restart.json)

N040 기관 양식 사본에서 혼합 서식이 들어간 한 문단의 머리말·꼬리말을 채운다. 표시 앞뒤가 같은 글자 모양의 구간 안에 있으면 해당 모양을 유지한다. 로컬 Qwen과 Chrome에서 HWP·HWPX의 수동 머리말과 AI 홀수 꼬리말을 별도 사본에 저장하고 다시 열었다. 둘의 글자·문단 서식과 짝수 꼬리말·본문·원본 바이트를 대조했다. [기관 양식 혼합 머리말·꼬리말 검증](evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-header-footer.json)

N033에서 같은 문서의 뒤 시행판이 적용되는 시점에는 종료일이 없는 이전판의 값으로 누락된 답을 채우지 않는다. Chrome의 문자열 검색과 한국어 검색에서 현행판의 상한 근거가 없을 때 자료 본문을 보내지 않았다. 이전 시점을 지정한 요청에는 당시 판본을 보냈다. 기존 합성 평가 22질문 중 무답 4건은 양쪽 검색에서 모두 제외했다. [시행판별 검색 검증](evidence/parallel-implementation-2026-11-22/retrieval-open-ended-edition-236.json)

N021은 일반 표 셀 안 글상자의 좌우 방향키 이동을 같은 문단으로 한정한다. HWP·HWPX에서 이모지를 한 글자로 이동하고, 문단 시작과 끝에서 같은 글상자에 남는 것을 확인했다. 일반 본문·최상위 글상자와 병합·중첩 셀의 키 동작도 대조했다. [표 셀 글상자 방향키 검증](evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-horizontal-keys.json)

N019의 최상위 표 우클릭 속성에도 문서와 선택 검증을 적용했다. HWP·HWPX에서 표 테두리를 직접 클릭해 취소, 변경·저장·재열기, 표가 바뀐 대화상자의 적용 거절을 확인했다. 셀 내부·중첩 표의 메뉴와 그림·수식도 다시 검사했다. [표 문맥 메뉴 검증](evidence/parallel-implementation-2026-11-22/root-table-context-properties-236.json)

최신 236 기본 앱에서 편집기 2,225건, 런처 107건, TypeScript와 모듈 경계 검사를 통과했다. 기본 앱의 Chrome에서 표 셀 글상자 복원·방향키 10건과 실제 로컬 Qwen을 사용한 혼합 머리말·꼬리말 2건을 검증했다. Qwen 연결 검사, 본문 금액 단위, 두 첨부 출처도 다시 확인했다. [236 기본 앱 통합 검수](evidence/parallel-implementation-2026-11-22/integrated-236-regression-summary.json)

N001에서 과거 저장 후 후속 표 위치가 달라졌던 합성 HWP의 첫 표 셀 아래 여백을 4mm에서 6mm로 바꿨다. 236 기본 앱의 Chrome에서 별도 파일을 저장하고 탭을 닫은 뒤 다시 열었다. 편집 직후와 재열기 후 문서 구조와 공개 배치의 차이는 0건이었고 원본 해시가 유지됐다. 과대 3단 문서는 같은 배치 확인으로 HWPX 저장을 거절했다. [겹침 표 저장 검증](evidence/parallel-implementation-2026-11-22/overlap-table-save-as-236.json)

N004에서 이름이 같은 두 누름틀의 저장 값 길이가 달라도 그 사이의 일반 문구를 편집한다. 공식 236 네이티브 검사 8건과 실제 로컬 Qwen의 HWP·HWPX 두 건에서 같은 서식 구간을 같은 길이로 교체했다. 양쪽 누름틀의 값과 저장 위치, 옆 셀, 되돌리기·다시 실행과 재열기를 확인했다. [값이 다른 누름틀 사이 편집](evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-different-values.json)

N023의 표 문맥 메뉴는 탭을 전환하거나 문서를 스크롤할 때 닫힌다. Chrome에서 120%와 150% 확대 뒤 메뉴를 다시 열어 전체 메뉴가 보이는 영역 안에 들어오고, `End`로 마지막 항목에 이동할 때 메뉴 내부만 스크롤되는 것을 확인했다. [표 문맥 메뉴 배율 검증](evidence/parallel-implementation-2026-11-22/table-context-menu-viewport-236.json)

N036에서는 기존 결합 검색과 판본 적합성을 확인하는 결합 검색을 오프라인에서 비교했다. 뒤 시행판이 적용되는 합성 HWP·HWPX 두 건에서 필터가 기존 결합 검색에 포함된 이전판 구간을 제외했다. 합성 22질문의 정답 출처 1위는 BM25 18/18, E5 11/18, 두 결합 검색 각각 17/18이었다. [236 결합 검색 평가](evidence/parallel-implementation-2026-11-22/evidence-filtered-hybrid-236.json)

N018에서 HWP·HWPX 표 셀을 한 글자 편집했다. 다른 이름으로 저장을 취소하거나 별도 파일을 저장한 뒤에도 같은 편집 세션의 실행 취소·다시 실행이 동작했다. Chrome을 다시 시작한 네 건에서는 문서 바이트와 저장 여부가 복원됐고 이전 실행 이력은 비어 있었다. [수동 셀 편집과 저장 이력 검증](evidence/parallel-implementation-2026-11-22/manual-cell-save-as-history-236.json)

N017에서는 환경 파일에서 너비 223mm와 폭 맞춤 설정을 가져왔다. 같은 Chrome 프로필의 두 업무에서 새 문서에 적용됐고, 기존 HWP와 HWPX의 용지 크기와 배율, 파일 해시는 재실행 뒤에도 유지됐다. 지원하지 않는 환경 파일 버전을 거절했고 별도 Chrome 프로필의 용지는 A4로 유지됐다. [환경 가져오기와 재실행 결과](evidence/parallel-implementation-2026-11-22/preference-import-workspace-restart-236.json)

N033과 N034에서는 번호로 특정한 별첨 한 개의 네이티브 본문 위치를 확인해 해당 범위의 근거만 전달한다. Chrome의 HWP·HWPX 전체 자료 전달, 문자열 검색, BM25에서 모델 요청 23건을 대조했다. 요청한 별첨에 근거가 없을 때 다른 별첨의 값을 보내지 않았고, 두 인용을 누르면 각각 원본의 첫 구역 셋째 문단으로 이동했다. [별첨 범위와 인용 검증](evidence/parallel-implementation-2026-11-22/retrieval-appendix-and-citations-236.json)

N035에서는 Chrome과 런처를 모두 닫은 사이 Windows 파일 한 개를 크기와 수정 시각을 유지한 채 수정하고 같은 폴더의 다른 파일을 삭제했다. 재실행 직후 권한을 재승인할 때까지 모델 요청은 보내지 않았다. 재승인 뒤 같은 범위의 SQLite 색인에는 갱신된 파일 한 개가 남았다. 모의 모델의 요청에서 옛 값과 삭제한 파일, 미선택 폴더의 값이 빠진 것을 확인했다. [재실행 후 색인 갱신 검증](evidence/parallel-implementation-2026-11-22/reference-index-offline-restart-236.json)

N039에서는 구역 마지막 일반 본문 문단 끝에 두 줄을 붙이는 동작을 기록한다. Chrome과 실제 로컬 Qwen으로 HWP·HWPX에서 기록을 다시 불러오고 한 번에 되돌리기와 저장·재열기를 확인했다. 모델에는 두 줄의 자리표식만 전달했다. 모의 모델의 전체 Chrome 검사 8건은 통과했다. 실제 Qwen이 기존 표 셀 사례 두 건에서 기록과 다른 명령을 제안하자 앱은 적용을 거절했다. [두 줄 붙여넣기 매크로 결과](evidence/parallel-implementation-2026-11-22/manual-two-line-paste-236.json)

가려진 표 셀 기록을 전용 모델 요청으로 보내도록 N039를 수정했다. 시스템 안내가 60,267자에서 509자로 줄었고, 기존 표 셀 두 건을 포함한 실제 Qwen Chrome 검사 8건이 통과했다. Qwen의 원응답에서 자리표식과 정확한 셀 명령을 확인했다. 기록과 다른 명령의 거절, 저장·재열기, 한 번 되돌리기를 대조했다. [표 셀 기록의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/manual-cell-recorded-edit-qwen-236.json)

N034에서 첫 인용의 원본 파일 읽기가 늦는 동안 둘째 인용을 누르면 마지막 선택을 유지한다. Chrome의 파일 선택창으로 HWP와 HWPX를 붙인 뒤 첫 본문 인용의 읽기를 지연시켰다. 두 형식 모두 둘째 인용의 2행 2열에 커서가 남았고 중복 탭이 생기지 않았다. 파일 해시와 작업 문서가 보존됐다. [연속 인용 열기 검증](evidence/parallel-implementation-2026-11-22/reference-citation-click-order-236.json)

N021에서는 일반 표 셀 글상자의 본문이 한 줄로 확인되면 End로 그 줄의 끝에 이동한다. Chrome의 HWP·HWPX에서 `가😀나`의 첫 글자 뒤에서 실제 끝 좌표까지 이동하고 되풀이해도 같은 위치에 머물렀다. 전체 대조 12건에서 원본·복구 바이트를 확인했다. [일반 셀 글상자 End 검증](evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-end-236.json)

N042에서 모아찍기 미리보기의 여백을 용지 너비로 계산한다. 넓은 창에서 너비 640px인 Letter 세로 용지의 15mm 여백이 51.27px에서 44.45px로 줄었다. Chrome PDF의 Letter 세로 홀수 역순은 `5·3`, `1`의 두 장이고 A4 가로 짝수는 `2·4` 한 장이다. 렌더링과 용지 크기, 원본 바이트를 대조했다. [미리보기 여백과 PDF 검증](evidence/parallel-implementation-2026-11-22/print-imposition-preview-padding-236.json)

기본 236 앱에서 인용과 매크로 및 인쇄 수정 사항을 통합 검증했다. 편집기 2,240건과 런처 108건이 통과했고 패치가 없는 엔진용 검사 한 건을 건너뛰었다. 타입과 모듈 경계 오류는 0건이다. Chrome의 두 인쇄 사례와 실제 로컬 Qwen 연결 테스트, 본문 `12,500천원` 조회와 첨부 값 인용도 통과했다. [기본 앱 통합 검증](evidence/parallel-implementation-2026-11-22/integrated-citations-macros-print-236.json)

N014에서 두 행을 세로 병합한 셀의 글상자 선택을 복원한다. HWP·HWPX에서 한 열 또는 두 열의 일반 표를 검증했다. 역방향 드래그, 탭 왕복과 별도 Chrome 프로세스에서 이어 열기 뒤 같은 글상자 경계와 선택 양끝을 확인했다. 세 행 병합은 복원을 거절했다. [세로 병합 글상자 복원](evidence/parallel-implementation-2026-11-22/two-row-vertical-merged-cell-textbox-236.json)

N041의 공개 코퍼스에는 문화체육관광부 입찰 HWP 15쪽과 국민권익위원회 채용 HWPX 41쪽, 공개 예제 네 개를 사용했다. 같은 236 엔진에서 HWP 및 HWPX 사본 12개의 본문과 표를 저장·재열기 후 대조했다. Chrome에서 원본 여섯 개를 열었다. 네 문서에서 셀 편집과 되돌리기가 통과했고, 입찰 HWP에서 선택한 셀 편집은 저장 사전 검사에서 쪽 수가 달라져 거절됐다. 원본 파일과 복구 바이트를 확인했다. [공개 문서 검증](evidence/parallel-implementation-2026-11-22/public-corpus-roundtrip-browser-236.json) · [문화체육관광부 공고](https://www.mcst.go.kr/site/s_notice/notice/bidView.jsp?pSeq=18649) · [국민권익위원회 공고](https://www.acrc.go.kr/board.es?act=view&bid=2B&list_no=103353&mid=a10401020000)

N045의 236 기관 오프라인 빌드를 실제 고정 WebView2 158.0.4370.33으로 실행했다. 로컬 자산과 런타임 해시를 확인한 뒤 합성 HWPX의 표 값을 읽었다. 빈 기관 허용 목록에서 외부 모델과 브라우저 OAuth가 차단됐고, 외부 웹 요청은 0건이었다. [기관 오프라인 고정 런타임 검증](evidence/parallel-implementation-2026-11-22/institution-offline-fixed-webview-236.json)

241 기관 오프라인 빌드는 외부 HTTP를 차단한 새 Chrome에서 HWP·HWPX 두 쪽씩 열었다. 브라우저가 기관 실행기의 루프백 주소에서 WASM, D2Coding과 고운바탕을 HTTP 200으로 읽었다. 한글·영문의 위치와 쪽별 색상·크기·굵기·기울임을 실제 Canvas2D 출력에서 대조했다. 외부 요청, 로드 실패와 페이지 오류가 없었다. [기관 오프라인 자산 검증](evidence/parallel-implementation-2026-11-22/institution-offline-assets-chrome-241.json)

N012의 본문 사각 글상자 한 문단에 기존 글자 스타일을 적용하는 AI 경로를 연결했다. 실제 로컬 Qwen과 Chrome에서 HWP·HWPX의 지정 범위 `😀나`만 적용했다. 사용자가 확인 전 취소하면 바이트가 유지됐고, 적용한 뒤 한 번에 되돌리고 다시 실행했다. 저장·재열기 뒤 같은 원문을 가진 다른 글상자와 본문 및 저장 스타일 정의를 대조했다. [글상자 스타일의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/qwen-root-textbox-character-style-236.json)

242 기본 앱에서 본문 각주 한 문단을 역방향으로 선택하고 스타일 패널에서 저장 글자 스타일을 적용했다. HWP·HWPX에서 지정한 이모지와 한글만 바뀌고 이웃 각주와 본문이 유지됐다. 저장·재열기 뒤에도 기존 스타일 정의와의 연결을 확인했다. 같은 순번이 다른 쪽의 각주를 가리키거나 재조판 뒤 해당 순번의 소유자가 바뀌면 이전 선택을 적용하지 않는다. [본문 각주 스타일 검증](evidence/parallel-implementation-2026-11-22/stored-footnote-character-style-242.json)

로컬 Qwen으로 각주의 쪽과 순번, 각주 전체 원문, 한 번만 나오는 선택 문구와 저장 스타일 이름을 지정해 적용했다. 모델 요청에 포함한 문서 내용은 지정 각주의 원문과 편집 범위였다. HWP·HWPX에서 승인 전과 취소 뒤에는 원문이 유지됐고, 승인 뒤 저장·재열기와 한 번 되돌리기를 확인했다. 모델이 다른 각주를 가리키거나 승인 대기 중 문서가 바뀌면 적용을 거절했다. [본문 각주 스타일의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/qwen-body-footnote-style-242.json)

N043에서 다른 프로그램이 바꾼 원본을 다른 이름으로 저장 대화상자에서 다시 선택하면 기존 일반 저장과 같은 확인을 거친다. 실제 Windows 파일을 쓴 Chrome 테스트의 HWP·HWPX에서 바뀐 원본과 미저장 편집을 보존했다. 다른 폴더의 같은 이름에는 사본을 저장하고 재열었다. Chrome 테스트는 저장 선택창의 반환값을 제어했으며, 실제 Windows Rust 경로 처리와 기존 Chrome 저장·복구 29건도 통과했다. [외부 교체 파일의 다시 저장 검증](evidence/parallel-implementation-2026-11-22/windows-same-path-save-as-conflict-236.json)

N019에서 **입력 → 메모 넣기**로 본문 한 지점에 한 줄 메모와 작성자를 넣고 **검토 → 문서 메모**에서 연다. Chrome의 HWP·HWPX에 실제 메뉴로 넣고 저장·재열기한 뒤 작성자, 앵커와 메모 내용을 대조했다. 취소, 커서 위치가 바뀐 대화상자, 본문 범위 선택에서 내용이 유지됐고 실행 취소·다시 실행은 각 한 번으로 확인했다. [본문 점 메모 메뉴 검증](evidence/parallel-implementation-2026-11-22/point-memo-insert-menu-236.json)

N007에서 한 쪽 표의 마지막 반복 제목 행 삭제를 실제 로컬 Qwen과 검토 창에 연결했다. HWP·HWPX에서 앞 제목의 세로 병합은 두 행에서 한 행으로 줄었고 기존 문구와 글자 서식이 유지됐다. 승인 취소와 한 번 되돌리기, 저장·재열기를 확인했다. 두 형식의 복합 셀과 제목·본문에 걸친 병합은 모델 호출 전에 거절했다. 같은 검수 요청의 입력은 40,202토큰에서 196토큰으로 줄었다. [실제 Qwen 제목 행 삭제 검증](evidence/parallel-implementation-2026-11-22/qwen-single-page-merged-title-row-delete-236.json)

N015에서 한 쪽의 단일 일반 표를 테두리로 선택한 상태는 문서 저장 구조, 표와 셀 속성 및 실제 조판 경계를 확인해 복원한다. Chrome의 HWP·HWPX에서 셀 채우기 또는 뒤 본문이 바뀐 경우 선택 복원을 거절했다. 이 범위의 구형 문자 기반 지문은 본문 캐럿을 유지한다. 다쪽 문서와 복수 표 네 건의 기존 복원과 도형·그림·수식·셀 범위 등 12건도 통과했다. [단일 표 개체 선택 검증](evidence/parallel-implementation-2026-11-22/root-table-selection-fingerprint-236.json)

G125에서 HWP·HWPX의 같은 글상자가 Chrome 편집 화면과 일반 인쇄에서 종이 경계를 넘는 것을 확인했다. 약 793.7px 경계에서 편집 화면은 `한😀 ` 구간부터, 인쇄는 바로 다음 `marker` 구간부터 넘쳤다. 글자 폭의 차이를 측정했고 일반 인쇄의 종이 바깥에는 글자 픽셀이 그려지지 않았다. 실제 로컬 Qwen은 편집기 진단과 같은 위치의 글상자 넘침을 답했다. [글상자 진단과 일반 인쇄 대조](evidence/parallel-implementation-2026-11-22/textbox-layout-diagnostic-print-236.json)

N041의 공개 입찰 HWP에는 너비 10.8px인 셀이 있다. 한글을 두 줄까지 넣으면 15쪽과 표 위치가 유지됐다. 세 줄로 늘리면 편집 중에는 높이 713.2px인 표가 4쪽으로 이동하며 전체 16쪽이 됐지만 저장본을 다시 열면 같은 높이에서 3쪽으로 돌아와 15쪽이 됐다. Node와 Chrome에서 같은 조건을 확인했고 기존 보존 검사는 해당 변경을 적용 전에 거절했다. [공개 HWP 표 쪽 배치 진단](evidence/parallel-implementation-2026-11-22/public-hwp-table-pagination-diagnostic-236.json) · [문화체육관광부 공고](https://www.mcst.go.kr/site/s_notice/notice/bidView.jsp?pSeq=18649)

N040의 혼합 서식 머리말과 꼬리말은 한 문단에 표시한 복수 항목을 채운다. 같은 글자 모양 안에서 표시한 항목 두 개와 서로 다른 글자 모양에 들어 있는 항목 두 개를 HWP·HWPX에서 검증했다. 실제 Qwen에는 초안 항목과 사용자 메모를 전달했고, 작성자가 입력한 두 값은 사본을 만드는 데 사용했다. 원본, 짝수 꼬리말과 각 글자 모양을 저장·재열기 뒤 대조했다. 둘째 항목이 서식 경계를 넘는 양식은 모델 호출 전에 거절했다. [복수 양식 항목의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/qwen-institution-multiple-mixed-markers-236.json)

N019와 B080에서 **입력 → 문단 띠**를 실제 편집 명령에 연결했다. Chrome의 HWP·HWPX 한 단 문단에 문단 너비와 높이 300 HWPUNIT인 검정 띠를 넣었다. 테두리 없음과 원문 보존, 한 번 되돌리기·다시 실행 및 저장·재열기를 확인했다. 두 단 문서에서는 명령이 비활성화됐다. [문단 띠 입력 메뉴 검증](evidence/parallel-implementation-2026-11-22/paragraph-band-insert-menu-236.json)

N038에서 사용자가 승인한 글상자 저장 글자 스타일을 반복 작업으로 저장한다. HWP·HWPX에서 실제 Qwen으로 첫 글상자에 적용하고, 원문과 최초 글자 모양이 같은 다른 글상자를 직접 골라 검토했다. 내용이나 서식이 다른 후보는 제외됐다. 추가 모델 호출 없이 승인과 취소, 한 번 되돌리기 및 저장·재열기를 확인했다. [글상자 스타일 반복 작업 검증](evidence/parallel-implementation-2026-11-22/qwen-textbox-stored-style-repeat-236.json)

N021에서 여러 줄로 감긴 일반 표 셀 글상자는 현재 줄의 끝을 실제 좌표로 확인한 뒤 End로 이동한다. Chrome의 HWP·HWPX 세 줄 문서에서 각각 같은 줄 끝과 반복 End를 대조했다. 잘린 문서에서는 이동을 차단했다. 줄바꿈 경계의 시작 좌표는 직전 줄 끝으로 해석되는 경우가 있어 Home은 추가 검증이 필요하다. [줄바꿈 글상자 End 검증](evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-wrapped-end-236.json)

N022에서 단일 문단과 역방향 두 문단 선택에 `Ctrl+F7`을 누르면 좌우 여백이 각각 1pt 증가했고 `Ctrl+F8`에서는 1pt 감소했다. Chrome HWP·HWPX의 증감 상태를 각각 저장하고 재열었다. HWPX 네 건은 XML도 확인했다. 합성 조합 상태의 실제 키는 차단됐다. 결과를 2026년 10월 12일 한글 2024 기록과 대조했다. [문단 여백 복합키 검증](evidence/parallel-implementation-2026-11-22/paragraph-margin-chords-browser-236.json)

N023에서는 표 문맥 메뉴의 가시 폭이 360 CSS px 미만일 때 이름과 단축키를 줄바꿈한다. Windows Chrome의 760×690 창에서 화면 배율 120%·150%와 기기 픽셀비 1.25·2를 조합했다. 기존 네 조합에서 나온 글자 잘림 16개 관측 단계가 수정 후 모두 해소됐다. 가로 스크롤과 탭 전환에서 메뉴가 닫혔고 `Shift+F10`, `End`, `Esc` 뒤 포커스와 캐럿 위치를 확인했다. 1280×950 창의 두 회귀 검사도 통과했다. 물리 다중 모니터 검증은 남았다. [표 문맥 메뉴 확대 검증](evidence/parallel-implementation-2026-11-22/table-context-menu-narrow-236.json)

N004에서 같은 이름의 두 누름틀 사이 문구는 한 글자 모양 구간 안에서 길이도 바꿀 수 있다. 실제 Qwen과 Chrome에서 HWP·HWPX 각각 늘리기와 줄이기를 실행했다. 취소할 때는 원본과 작업 중인 문서를 보존했다. 승인 뒤에는 뒤 누름틀의 위치가 예상한 만큼 이동했고, 두 누름틀의 값과 식별자, 양쪽 경계, 나머지 원문을 저장·재열기 뒤 확인했다. 실제 모델 요청 8건은 누름틀 속 값을 포함하지 않았다. [누름틀 간격 길이 변경 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-resize-236.json)

N033과 N034에서는 기준일 표현을 사업명에서 분리해 구판의 근거를 찾는다. 신·구 파일을 동시에 선택한 Chrome 질의 18건에서 현행 별첨 2에 없던 금액을 문자열 검색과 BM25가 전달하지 않았고, 현행 별첨 3과 기준일의 구판 별첨 2에는 각각 해당 근거만 보냈다. 전체 전달 모드의 별도 여섯 건은 두 원본의 추출문을 전달했다. 표준 모델 요청은 시간 제한에 걸렸다. 같은 검색 원문과 출처 ID를 담은 짧은 요청에서 실제 Qwen이 `87,100원`을 답했고, Chrome의 본문과 표 셀 이동을 대조했다. [판본별 별첨 검색 및 인용 검증](evidence/parallel-implementation-2026-11-22/edition-appendix-crosscheck-236.json)

N032에서 조회 복구를 Chrome과 실제 로컬 Qwen으로 확인했다. HWPX의 첫 조회 뒤 빈 답변을 한 번 주입하면 앱이 조회 원문을 사용해 읽기 전용 마무리를 요청했다. HWP에서 첫 답변에 미확인 인용과 숫자를 주입하면 앱이 도구 조회를 다시 요청했다. 두 복구에서 Qwen이 확인한 `12,500천원`이 표시됐고 문서 바이트가 유지됐다. [실제 Qwen 조회 복구 검증](evidence/parallel-implementation-2026-11-22/qwen-document-lookup-recovery-236.json)

N040에서는 일반 텍스트 두 문단까지 포함한 머리말과 꼬리말의 표시 항목을 각각 채운다. 237 엔진과 Chrome에서 HWP·HWPX의 머리말 두 문단, 홀수 꼬리말 두 문단과 짝수 꼬리말을 사본 저장·재열기 뒤 대조했다. 각각의 글자·문단 서식, 쪽 적용 범위와 원본 파일이 유지됐다. 실제 Qwen은 안내 항목과 작성 메모만 받아 초안을 답했다. 숨은 필드가 있는 양식은 모델 호출 전에 거절됐다. [두 문단 양식의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/qwen-institution-two-paragraph-stories-237.json)

N029의 누름틀 사이 문구 승인 화면은 표의 주소와 문단, 바뀐 글자 수, 두 경계 글자, 교체 전후 문구를 표시한다. 구조 요약에는 바뀐 셀 수와 주소를 표시하고 보호된 값과 이웃 문단의 중복을 제거했다. 실제 Qwen과 Chrome에서 HWP·HWPX의 늘리기·줄이기 네 건을 취소 및 승인한 뒤, 한 번 되돌리기와 저장·재열기를 확인했다. [누름틀 변경 승인 화면 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-review-236.json)

N030에서는 표, 누름틀, 글상자와 혼합 서식이 있는 15만 자 HWP·HWPX 두 구역을 Chrome에서 검증했다. 22개 시나리오에서 첫 요청은 문단 수와 주소만 보냈고 후속 조회에는 요청한 범위만 보냈다. 보호·복합·미조회 범위의 편집을 차단했다. 별도의 12만 자 HWPX를 실제 Qwen으로 검증해 일반 문단의 `검토중` 세 글자를 `완료됨`으로 바꿨다. 저장·재열기 뒤 나머지 41문단과 표·필드·글상자를 대조했다. [복합 장문 범위 검증](evidence/parallel-implementation-2026-11-22/mixed-windowed-edit-scope-236.json)

241 엔진에서 실제 Qwen으로 같은 문단이 두 구역에 있는 134,437자·62쪽 HWP·HWPX를 검증했다. 첫 요청에는 구역별 문단 수와 주소를 보냈고, 후속 요청에는 둘째 구역에서 조회한 세 글자만 보냈다. 저장 후 다시 열어 둘째 구역의 지정 문단만 바뀌고 쪽 수가 유지된 것을 확인했다. 존재하지 않는 구역을 조회하거나 모델 응답을 읽지 않은 첫 구역으로 바꿔 전달하면 편집을 차단했고, 리비전과 원본·복구본의 해시가 유지됐다. 두 형식의 검증 6건과 별도 Qwen 설정의 HWP 재실행 1건을 통과했다. [동일 문단 구역별 편집 검증](evidence/parallel-implementation-2026-11-22/qwen-identical-section-windows-241.json)

N016에서는 같은 표 셀 미주의 선택이 연속 세 쪽에 걸치고 각 쪽의 경계가 확인될 때 선택 영역을 표시한다. 238 엔진의 HWP·HWPX에서 정방향과 역방향의 미주 선택을 탭 전환과 새 Chrome 프로세스에서 다시 열었다. 소유자·방향·끝점과 세 쪽 표시가 유지됐고, 다른 미주로 기존 앵커가 넘어가지 않았다. 네 쪽 선택에는 두 끝점만, 종이 밖으로 잘린 선택에는 종이 안쪽 끝점만 표시됐다. [세 쪽 표 셀 미주 검증](evidence/parallel-implementation-2026-11-22/three-page-cell-endnote-range-238.json)

N021에서 줄바꿈된 일반 표 셀 글상자는 `Home`을 눌렀을 때 현재 줄의 시작에 캐럿을 표시한다. HWP·HWPX Chrome에서 둘째 줄의 캐럿은 첫째 줄 y=184.4에서 둘째 줄 y=205.7로 바뀌었고 셋째 줄도 해당 줄의 시작에 도달했다. 반복 키와 화살표 이동, 잘린 범위 차단을 확인했다. 다른 글상자·본문·병합 셀·모의 조합 상태의 대조 10건에서 기존 동작과 문서 바이트가 유지됐다. [줄바꿈 글상자 Home 검증](evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-wrapped-home-236.json)

N033과 N034에서 별첨의 원화 상한·한도 한 건을 조회할 때는, 네이티브 위치와 금액을 확인한 검색 구간 한 개를 로컬 모델에 보낸다. Chrome의 제품 요청에서 시스템 안내가 60,858자에서 292자로 줄었고 현재 편집 중인 문서는 함께 보내지 않았다. 표준 요청이 시간 제한에 걸렸던 경우를 포함해 현행·과거 신구 판본에 대한 HWP·HWPX 문자열 검색과 BM25의 실제 Qwen 응답 8건이 통과했다. 확인한 금액·인용 ID를 검증하고 본문과 표 셀의 인용 위치 12개를 확인했다. [제품 경로의 실제 Qwen 별첨 검증](evidence/parallel-implementation-2026-11-22/qwen-verified-appendix-amount-237.json)

N035에서는 Windows 실제 폴더와 SQLite로 색인 처리 중 권한 변경을 검증했다. 파일을 읽는 동안 선택을 철회하면 늦게 끝난 읽기가 색인 요청으로 이어지지 않았다. 기존 폴더의 SQLite 쓰기가 끝난 뒤 응답만 늦춘 상태에서 폴더를 교체해도 다음 색인과 모델 요청에는 교체한 자료만 포함됐다. 별도 Chrome·런처 재실행과 재승인 뒤 같은 업무와 채팅에 새 자료 한 건만 남았다. [진행 중 참조 색인의 선택 변경 검증](evidence/parallel-implementation-2026-11-22/reference-index-inflight-selection-236.json)

N006에서 위쪽 중첩 표 캡션의 기존 이모지와 한 서식 구간을 유지하면서 문구 길이를 바꿀 수 있다. 실제 Qwen과 Chrome의 HWP·HWPX 네 건에서 `검😀`와 `검토😀`를 서로 바꿨다. 편집 화면과 저장 검사용 조판에서 표 너비 안의 한 줄을 유지했다. 요청 승인·취소, 원복과 다시 실행, 이웃과 저장·재열기를 확인했다. 폭을 넘는 교체는 차단됐다. 공개 원본 두 개의 복합 캡션은 편집을 적용하지 않고 파일을 보존했다. [중첩 캡션 길이 변경 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-caption-single-line-resize-237.json)

N014에서 두 열 표의 한 열을 세 행으로 세로 병합한 글상자 선택을 복원한다. 반대편 세 셀의 독립 경계를 확인한 뒤 HWP·HWPX의 양쪽 배치에서 탭 전환과 새 Chrome 프로세스로 이어 열기를 검증했다. 기존 일반 셀과 두 행 사례를 포함해 10건을 복원했다. 셀 누락, 잘린 행, 한 열 전체 병합, 중첩·보호 대상 10건은 거절했고 글상자 내용이 같은 형제 셀로 선택이 이동하지 않았다. [세 행 세로 병합 글상자 복원](evidence/parallel-implementation-2026-11-22/three-row-vertical-merged-cell-textbox-236.json)

N008에서 원본 HWP5 표를 나누며 생긴 빈 문단의 오래된 저장용 줄 정보를 제외해, 재열기 뒤 두 번째 표의 세로 위치를 보존한다. 239 엔진에서 평면 표와 분할선을 가로지르지 않는 병합 표를 HWP·HWPX로 각각 저장·재열기했다. Chrome의 양성 네 건과 경계를 가로지르는 병합·내용이 있는 사이 문단의 거절 두 건이 통과했다. 실제 Qwen은 두 형식의 평면 표에서 분할 행과 다음 표를 지정했고 앱은 원래 파일 형식으로 저장·재열기해 확인했다. [표 나누기·붙이기와 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/hwp-table-split-attach-qwen-239.json)

N037의 읽기 전용 도구에서 파일명과 셀 주소를 명시하면 선택한 파일 한 개의 해당 셀만 조회한다. Chrome과 실제 Qwen으로 HWP·HWPX·XLSX의 빈 셀과 값이 있는 셀 각 세 건을 확인했다. 같은 이름의 파일 두 개를 고른 경우에는 파일 하나를 선택하도록 안내했다. 빈 셀과 동명 파일에서는 인용이 없었으며, 요청에 적은 파일의 셀을 확인한 경우에만 그 출처가 표시됐다. 모델 요청에 다른 파일과 현재 문서 원문이 들어가지 않았고 원본과 복구 바이트를 대조했다. [명시 셀의 조회와 무답 검증](evidence/parallel-implementation-2026-11-22/qualified-cell-absence-qwen-238.json)

N038에서 승인한 누름틀 사이 문구의 길이 변경을 반복 작업으로 저장한다. 저장하는 내용은 교체 전후 문구와 검증 지문이다. 사용자가 대상을 직접 선택하면 두 누름틀 값과 경계, 글자·문단 모양이 이전과 일치하는지 확인한다. 기본 239 앱에서 HWP·HWPX의 실제 Qwen 제안을 저장하고 다른 중첩 표에서 재생했다. 반복 중에는 모델을 호출하지 않았고, 취소·한 번 되돌리기·저장 재열기와 두 누름틀·원본 보존을 대조했다. [누름틀 문구 반복 작업 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-repeat-239.json)

N044에서 같은 업무의 두 탭 중 HWP의 IndexedDB 체크포인트만 중단하고 HWPX 체크포인트가 저장된 뒤 Chrome을 강제 종료했다. 재실행하자 HWP는 이전 복구본, HWPX는 새 복구본으로 열렸다. 양쪽의 커서·이름·탭 순서·원본 연결을 확인했다. HWPX는 원본 파일까지 저장했는지에 따라 수정 상태가 구분됐다. [두 탭 체크포인트 복구 검증](evidence/parallel-implementation-2026-11-22/two-tab-checkpoint-abort-chrome-restart-236.json)

N007에서 실제 로컬 Qwen의 마지막 반복 제목 행 삭제를 두 쪽 표까지 검증했다. HWP·HWPX의 15행 사례에서 앞 제목 병합이 두 행에서 한 행으로 줄었고, 두 쪽의 반복 제목과 본문은 저장·재열기 뒤에도 유지됐다. 17행 사례의 마지막 본문 셀 높이가 120px에서 93.8px로 잘려 사전 검사에서 거절됐다. 세 쪽 사례는 모델 호출 전에 거절했다. [두 쪽 표의 실제 Qwen 검증](evidence/parallel-implementation-2026-11-22/qwen-two-page-merged-title-row-delete-236.json)

N045의 고정 WebView2에서 시험용 HTTPS 허용 주소 한 개로 연결과 조회 도구를 검증했다. 같은 호스트의 다른 경로와 다른 호스트는 허용되지 않아 서버 요청이 없었다. 모델 목록 조회가 실패한 뒤의 예비 요청도 실제 전송 주소로 검사하도록 고쳤다. 허용 범위를 벗어난 예비 요청은 수정 전 1회에서 수정 후 0회가 됐고, 허용된 예비 경로는 계속 동작했다. [기관 HTTPS 허용 경로 검증](evidence/parallel-implementation-2026-11-22/institution-https-wire-policy-236.json)

## 2026년 11월 22일 추가 검증

실제 로컬 Qwen이 HWP·HWPX 중첩 세로 병합 셀에서 누름틀 뒤 일반 문구만 바꿨다. 이름이 같은 누름틀 두 개의 값과 경계 문자, 이웃 셀과 다음 문단이 유지됐고 되돌리기·다시 실행과 실제 파일 재열기를 확인했다. 경계 문자 변경은 제안 검증에서 거절됐다. [로컬 Qwen 편집](evidence/parallel-implementation-2026-11-22/qwen-nested-field-suffix.json) · [네이티브 편집](evidence/parallel-implementation-2026-11-22/nested-field-suffix-native.tap)

변경 승인 화면에서 중첩 캡션의 표 경로·쪽·방향·문단과 실제 줄 수 차이를 확인했다. 도형 채우기는 사본을 재열어 읽은 색을 개체 위치와 함께 표시한다. 머리말은 구역과 적용 쪽 범위에서 실제 전후 문구를 비교한다. Chrome의 HWP·HWPX 8건에서 취소 후 원본과 승인 후 재열기 결과를 대조했다. [캡션·도형·머리말 변경 비교](evidence/parallel-implementation-2026-11-22/verified-structure-review.json)

AI 변경 승인 화면에 대상 표의 구역·문단과 쪽 나눔 방식, 제목 행 수, 쪽마다 제목 반복 여부의 전후 값을 표시한다. Chrome에서 로컬 모의 모델을 연결해 HWP·HWPX 네 건을 검증했다. 취소하면 원본 바이트가 유지됐고, 승인 후 저장본을 재열어 선택한 표의 설정과 이웃 표 및 본문 보존을 확인했다. [표 쪽 나눔·제목 행 변경 비교](evidence/parallel-implementation-2026-11-22/table-policy-change-review.json)

표 순번과 변경할 쪽 나눔 방식이 명시된 요청은 로컬 모델에 대상 후보와 지정 참고자료만 보낸다. 모델이 요청과 같은 표·설정·출처를 선택하면 기존 승인 절차를 거친다. 현재 런처와 233 개발 빌드의 Chrome에서 실제 로컬 Qwen3.5로 HWP·HWPX 두 건을 검증했다. 모델은 첫째 표의 `나누지 않음 → 행 단위` 변경을 선택했다. 승인 전 원본 바이트와 저장본을 재열었을 때의 이웃 표·본문을 대조했다. [로컬 Qwen 쪽 나눔 검증](evidence/parallel-implementation-2026-11-22/qwen-table-pagination-review.json)

종료 처리에서 미저장 복구본 삭제와 정상 체크포인트 갱신을 한 트랜잭션으로 묶었다. Chrome에서 데스크톱 종료를 흉내 낸 호출이 거절되자 두 복구본과 편집기 포커스가 돌아왔다. 최초 종료 확인을 취소하면 채팅 입력 포커스가 유지됐다. 준비가 멈춘 새 탭은 닫은 뒤 직전 문서와 복구본 보기를 보존했다. [종료 트랜잭션](evidence/parallel-implementation-2026-11-22/workbench-exit-transaction.json) · [준비 중인 탭 닫기](evidence/parallel-implementation-2026-11-22/provisional-tab-cancel.json)

Chrome에서 HWP·HWPX의 본문, 최상위 표 셀과 중첩 병합 셀에 있는 단일 누름틀의 부분 선택을 복원했다. 정·역방향 12건을 실제 키 입력으로 만들고 화면을 다시 열어 선택 방향과 원래 형식의 저장 바이트를 대조했다. 값이 바뀌었거나 잠긴 조상 표 아래에 있거나 다른 셀을 가리키는 선택은 거절했다. [Chrome 재실행](evidence/parallel-implementation-2026-11-22/nested-partial-clickhere-restart.json) · [네이티브 경로 검사](evidence/parallel-implementation-2026-11-22/nested-partial-clickhere-native.tap)

엔진이 서로 다른 표와 중첩 형제 셀의 미주를 정확한 셀 경로로 찾아 구역 끝 또는 문서 끝에 표시한다. HWP·HWPX 문서 네 개를 Chrome의 파일 열기로 확인했다. 네이티브에서는 그려진 미주 내용의 클릭 좌표에서 원래 셀과 미주 문단을 찾아 저장 전후의 소유 정보와 문서 바이트를 대조했다. [브라우저 파일 열기](evidence/parallel-implementation-2026-11-22/table-cell-endnote-open.json) · [클릭 좌표와 미주 조회](evidence/parallel-implementation-2026-11-22/table-cell-endnote-story-and-hit.tap)

격리 엔진에서 셀 안 미주 텍스트의 삽입·삭제 4건과 보호 셀의 편집 거절 2건을 확인했다. HWP 구역 끝 사례에서는 편집 직후와 첫 재열기에 대상과 이웃 문단의 세로 좌표가 함께 4px 달랐다. 같은 문서의 기존 본문 미주 편집이나 일반 본문 입력에서도 글자처럼 취급한 표 뒤의 간격 차이가 재현됐다. 두 번째 재열기의 좌표는 일치했다. [격리 편집 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-edit-isolated.tap) · [기존 편집 경로 대조](evidence/parallel-implementation-2026-11-22/table-cell-endnote-edit-isolated.json)

Chrome에서 표 안 미주를 클릭해도 기존 본문 커서와 선택이 유지된다. HWP·HWPX의 구역 끝·문서 끝 네 경우에서 일반 클릭과 Shift·더블클릭을 확인했다. 같은 쪽의 본문 클릭과 기존 본문 미주 편집 모드도 확인했다. [셀 미주 클릭 처리](evidence/parallel-implementation-2026-11-22/table-cell-endnote-click-browser.json)

Chrome에서 깊이 2의 표 셀 미주를 클릭하고 같은 미주에서 Shift로 정·역방향 선택을 만들었다. HWP·HWPX의 구역 끝·문서 끝 네 경우 모두 작업 공간 새로고침과 문서 탭 전환 뒤 역방향 선택을 복원했다. 형제 셀을 클릭하면 이전 앵커가 지워졌고, 선택에서 벗어난 뒤 도착한 한글 조합 입력은 본문에 삽입되지 않았다. 문서 내용과 미저장 상태를 대조했으며 HWP의 캐럿 메타데이터는 비교 전에 고정했다. [셀 미주 선택 복원](evidence/parallel-implementation-2026-11-22/table-cell-endnote-selection-restart.json)

미주 선택의 앵커와 포커스를 화면에 표시한다. 한 줄의 문자 경계를 엔진에서 확인하면 선택 구간을 강조하고, 여러 줄의 선택에는 두 끝점을 표시한다. 미주 선택 중에는 기존 본문 캐럿을 AI의 현재 구역 계산에 사용하지 않는다. Chrome에서 HWP·HWPX의 네 배치 조합을 검증했다. [셀 미주 선택 표시](evidence/parallel-implementation-2026-11-22/table-cell-endnote-selection-overlay.json)

232 검수판에서 HWPX의 구역 끝과 문서 끝에 있는 셀 미주에 문자를 연속 입력하고 Backspace와 Delete로 지웠다. 실행 취소·다시 실행 뒤 저장본을 재열어 대상 미주와 형제 미주를 대조했고, 기존 본문 미주 위치가 유지됐다. HWP에서는 단일 표의 뒤 간격 다섯 가지가 편집 직후와 재열기에 일치했다. 편집기 2,190건과 런처 96건, TypeScript와 모듈 경계 검사를 통과했다. [232 검수 기록](evidence/parallel-implementation-2026-11-22/continued-work-232-regression-summary.json)

233 검수판에서 HWP·HWPX의 구역 끝과 문서 끝 네 경우에 같은 미주를 드래그해 역방향 범위를 선택했다. 네 경우 모두 입력·삭제·실행 취소와 다시 실행 후 저장본을 재열었다. 깊이 2의 HWP 표 뒤 개체는 변경 전·직후·재열기에서 236.2px에 놓였다. 세 열 HWP에서는 사본의 보존 검사에 실패한 입력을 거절했다. Chrome에서 미주 내용과 캐럿, 저장본 해시, 미저장 상태와 실행 이력을 대조했다. 편집기 2,194건과 런처 100건이 통과했다. [편집·드래그](evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-edit-and-drag.json) · [HWP 배치](evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-layout.json) · [편집 거절](evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-edit-rejected.json) · [233 검수 기록](evidence/parallel-implementation-2026-11-22/continued-work-233-regression-summary.json)

캡션이 달린 최상위 사각형 글상자의 본문에서 여러 문단에 걸친 Unicode 역방향 선택을 복원했다. HWP·HWPX에서 글상자 본문과 캡션의 주소가 분리됐으며, 저장 바이트와 이전 포커스가 보존됐다. [Chrome 글상자 검사](evidence/parallel-implementation-2026-11-22/captioned-textbox-restart.json) · [네이티브 글상자 검사](evidence/parallel-implementation-2026-11-22/captioned-textbox-native.json)

표 안의 일반 글상자가 바깥 셀과 내부 개체 주소를 함께 사용한다. HWP·HWPX에서 글상자의 첫째·둘째 호스트 문단, 실제 클릭 지점, 다문단 선택 영역을 확인했다. 비보호·비병합 셀 안의 사각형 글상자는 Chrome 재실행과 탭 전환 뒤 선택을 복원했고, 같은 내용의 형제 셀 주소는 거절했다. [표 안 글상자 좌표](evidence/parallel-implementation-2026-11-22/table-textbox-coordinates.json) · [표 안 글상자 세션 복원](evidence/parallel-implementation-2026-11-22/cell-textbox-session-restart.json)

두 구역 문서는 본문 미주를 고친 직후 구역 끝과 문서 끝의 화면도 갱신한다. HWP·HWPX에서 삽입·삭제·문단 나누기·합치기 직후의 화면을 저장·재열기 결과와 대조했다. [본문 미주 재조판](evidence/parallel-implementation-2026-11-22/root-endnote-live-reflow.tap)

본문 일반 그림을 우클릭해 개체 속성을 열 때도 확인 시점의 선택 개체와 문서 버전을 점검한다. HWP·HWPX에서 취소, 적용, 되돌리기, 저장·재열기를 검증했고, 메뉴가 열린 동안 그림이 바뀌면 확인을 거절했다. [그림 문맥 메뉴](evidence/parallel-implementation-2026-11-22/picture-context-properties.json)

판본의 기준일을 한글 날짜와 숫자 날짜로 입력해도 같은 유효 기간을 사용한다. 적용 문서가 없는 날짜의 검색 결과에는 출처가 없고, 올해 연도를 붙인 현재 질의는 현행판을 찾았다. 합성 자료의 BM25 검색에서 정답 근거가 있는 18건은 모두 출처 1위, 근거가 없는 4건은 모두 제외했다. [기준일 회귀 검사](evidence/parallel-implementation-2026-11-22/retrieval-effective-date.tap) · [합성 자료 재검증](evidence/parallel-implementation-2026-11-22/retrieval-effective-date.json)

상한·한도의 금액을 묻는 질의는 같은 사업의 적용 판본에서 명시한 금액이나 0원·미정·없음을 인용한다. 다른 비용과 판본, 금액이 없는 안내는 근거에서 제외한다. 추가 어형의 자동 회귀와 합성 자료 69개 계약 검사를 통과했다. [금액 질문 회귀](evidence/parallel-implementation-2026-11-22/retrieval-amount-limits.tap) · [합성 자료 검사](evidence/parallel-implementation-2026-11-22/retrieval-amount-limits.json)

문자열 검색에도 한국어 검색과 같은 날짜·사업·필수 값 판정을 적용했다. 합성 자료에서 문자열 검색의 무답 오탐이 4개 질문 중 3건에서 0건으로 줄었다. 정답 출처를 3위 안에 찾은 질문은 18개 중 15건에서 16건으로 늘었다. Chrome에서도 적용 판본이 없거나 상한 근거가 없으면 두 방식 모두 모델에 자료를 보내지 않았고, 정상 질문에는 해당 판본만 전달했다. [검색 방식 비교](evidence/parallel-implementation-2026-11-22/retrieval-shared-evidence.json) · [Chrome 자료 전달 확인](evidence/parallel-implementation-2026-11-22/retrieval-modes-browser.json)

같은 자료의 BM25·로컬 E5·결합 검색을 오프라인에서 재측정했다. 정답 출처 1위는 각각 18/18·11/18·17/18이었고 무답 오탐은 각각 0/4·4/4·0/4였다. [오프라인 비교](evidence/parallel-implementation-2026-11-22/retrieval-embedding-228.json)

첫 점검의 통합 회귀에서 편집기 2,162건을 통과했다. 미주의 셀 경로 조회와 검색 보정을 포함한 다음 빌드에서는 편집기 2,164건과 런처 96건이 통과했다. 기본 엔진 전용 보호 검사 1건을 해당 엔진으로 따로 통과했다. TypeScript와 11개 모듈 경계 검사에서 오류가 없었다. [첫 통합 검사](evidence/parallel-implementation-2026-11-22/continued-work-regression-summary.json) · [최신 통합 검사](evidence/parallel-implementation-2026-11-22/continued-work-228-regression-summary.json)

230개 패치와 표 안 글상자 세션 복원을 적용한 빌드에서 편집기 2,173건이 통과했다. 이후 231개 패치 빌드에서 셀 미주 편집을 포함해 편집기 2,180건, 런처 96건과 기본 엔진 보호 검사 1건이 통과했다. TypeScript와 모듈 경계 검사에서 오류가 없었고 Chrome에서 셀 미주 클릭 네 가지 조건을 다시 확인했다. [230개 패치 검사](evidence/parallel-implementation-2026-11-22/continued-work-230-regression-summary.json) · [231개 패치 검사](evidence/parallel-implementation-2026-11-22/continued-work-231-regression-summary.json)

구형 v1 업무에서 채팅·중단된 실행·문서 탭 순서·폴더·패널을 함께 복구했다. 저장된 매크로를 실행하고 편집기를 다시 열어 작업 결과와 중단 안내 한 건이 유지되는지 확인했다. 구형 복구본의 부가 정보는 본문 저장과 보기 갱신 뒤에도 유지됐다. Chrome의 IndexedDB에서 종료 트랜잭션을 되돌려 이전 복구본과 그 뒤에 저장한 부가 정보가 함께 유지되는 것을 확인했다. Windows DPAPI에 저장한 테스트 키는 서버 재시작 뒤 복원됐으며 교체·삭제도 확인했다. [구형 업무](evidence/parallel-implementation-2026-11-22/legacy-workspace-exit-metadata.json) · [복구본](evidence/parallel-implementation-2026-11-22/legacy-recovery-metadata.json) · [DPAPI](evidence/parallel-implementation-2026-11-22/legacy-dpapi-restart.tap)

업무 전환과 탭의 열기·선택·닫기 순서를 셸에서 분리했다. 마지막으로 선택했던 복구본이 손상된 경우 Chrome이 그 복구본을 저장소에 보존하고 정상 탭을 선택했다. 아직 준비 중인 iframe을 닫으면 연결을 끝내고, 새 문서 화면으로 이동하면 그 화면의 연결을 다시 확인한다. [업무와 탭 전환](evidence/parallel-implementation-2026-11-22/workbench-lifecycle.json) · [Ctrl+Tab 검사](evidence/parallel-implementation-2026-11-22/workbench-tab-cycle.json) · [연결 계약](evidence/parallel-implementation-2026-11-22/frame-connection-lifecycle.tap)

HWP·HWPX의 본문과 최상위 표 셀에서 이모지를 포함한 누름틀 부분 선택을 검증했다. Chrome을 다시 연 뒤 정·역방향 선택 8건을 복원했고, 값이 바뀐 누름틀은 거절했다. 선택만 할 때는 문서의 수정 상태와 내보내기 해시가 그대로였으며 실제 키 입력은 둘을 바꿨다. [누름틀 부분 선택](evidence/parallel-implementation-2026-11-22/partial-clickhere-restart.json)

로컬 Qwen이 HWP·HWPX의 132,352자 문서에서 마지막 문단의 이모지 뒤 3자만 읽어 `검토중`을 `검토완료`로 바꿨다. 읽지 않은 원문은 모델에 전달하지 않았다. 범위 밖을 바꾸려는 모의 제안을 거절했고, 실제 편집 후 저장한 파일을 다시 열어 다른 35문단이 유지되는 것을 확인했다. [장문 편집](evidence/parallel-implementation-2026-11-22/qwen-windowed-edit.json)

이번 통합 빌드에서 편집기 2,158건과 런처 95건이 통과했다. 기본 엔진 전용 보호 검사 1건도 별도로 통과했다. TypeScript 검사와 11개 모듈 경계 검사에서 오류가 없었다. [통합 회귀 집계](evidence/parallel-implementation-2026-11-22/goal-resumed-regression-summary.json)

Chrome에서 실제 로컬 Qwen이 중첩 표의 캡션을 바꿨다. HWP와 HWPX 사본을 다시 열어 이모지, 두 글자 서식 구간, 이웃 캡션과 표 셀을 대조했다. 되돌리기와 다시 실행도 확인했다. 인용을 바로잡는 과정에서 문단 목록만 얻었거나 쪽 배치 검사가 불가능하면 확인하지 못한 답을 게시하지 않는다. [중첩 캡션](evidence/parallel-implementation-2026-11-22/qwen-nested-caption.json) · [인용 재시도](evidence/parallel-implementation-2026-11-22/citation-repair-evidence.tap)

가로 병합이 한 행에서 끝나는 제목 또는 첫 본문 행을 삭제했다. HWP와 HWPX에서 한 쪽과 여러 쪽에 걸친 8건을 재열어 남은 셀과 반복 제목을 대조했다. 실제 Chrome에서 Ctrl+V와 Ctrl+X로 본문과 셀을 편집하고 기록을 재생했다. 여러 줄 붙여넣기와 여러 문단 잘라내기는 편집을 수행한 뒤 기록을 취소한다. [가로 병합 행](evidence/parallel-implementation-2026-11-22/plain-merged-title-rows.tap) · [붙여넣기](evidence/parallel-implementation-2026-11-22/qwen-manual-paste.json) · [잘라내기](evidence/parallel-implementation-2026-11-22/manual-cut.json)

마지막 반복 제목 행을 지울 때 앞 행에서 시작해 두 제목 행에 걸친 단순 세로 병합 셀 하나를 한 행으로 줄인다. 로컬 모의 모델과 Chrome에서 HWP·HWPX의 단일·다쪽 표 네 건을 승인하고 제목 문구와 서식, 이웃 셀, 되돌리기·다시 실행과 재열기를 확인했다. 여러 문단이 들어 있는 병합과 제목·본문을 가로지르는 병합 네 건은 검토 전에 거절했다. [세로 병합 제목 행](evidence/parallel-implementation-2026-11-22/vertical-merged-title-rows.json)

재개 후 통합 검사에서 제품 엔진의 편집기 2,153건과 런처 93건이 통과했다. 제품 엔진에서 제외된 기본 엔진 전용 보호 검사 1건도 해당 엔진으로 별도 통과했다. 11개 모듈 경계 검사에서 위반은 0건이었다. [통합 회귀 집계](evidence/parallel-implementation-2026-11-22/continued-regression-summary.json)

통합 서식 메뉴에서 기관 프로필을 적용한 뒤 Ctrl+1을 재지정하고 Ctrl+2를 추가했다. 실제 키 입력과 HWPX 재열기 뒤 배정을 확인했다. 본문 글상자에서는 뒤집어 선택한 두 글자에만 저장 글자 스타일을 적용했다. 쪽 배치 검사에서는 종이 밖에 걸친 글상자의 원래 글자 위치로 이동했다. 실제 로컬 Qwen도 두 형식에서 쪽 번호와 경계를 벗어난 글상자를 읽기 전용으로 답했고, HWP·HWPX 원본은 그대로 보존됐다. [번호키와 글상자 스타일](evidence/parallel-implementation-2026-11-22/style-shortcuts-and-textbox.json) · [글상자 배치 검사](evidence/parallel-implementation-2026-11-22/textbox-layout.json)

업무·채팅과 창 배치는 최신 IndexedDB 상태에 각 창에서 바뀐 항목만 저장한다. 두 클라이언트가 서로 다른 업무 이름·폴더·채팅·화면 설정을 저장한 뒤 다시 열어 함께 복원했다. 같은 이름을 동시에 바꾼 경우에는 충돌을 표시하고 기존 상태를 보존했다. AI 실행의 적용·되돌림 이력은 원래 채팅에서만 복원됐다. [동시 저장](evidence/parallel-implementation-2026-11-22/workspace-slices.json) · [AI 실행 이력](evidence/parallel-implementation-2026-11-22/run-history-restart.json)

HWP와 HWPX에서 도형·그룹·수식·그림의 혼합 선택과 활성 개체가 Chrome 재실행 뒤 돌아왔다. 표 계산 결과가 같아도 계산식이 바뀌면 승인 화면에 두 식을 표시하고, 셀 크기의 실제 차이를 mm로 보여 준다. 132,000자 본문은 전체 Unicode 텍스트를 내보내기 전에 장문으로 구분했다. [개체 선택](evidence/parallel-implementation-2026-11-22/mixed-object-restart.json) · [구조 비교와 장문 검사](evidence/parallel-implementation-2026-11-22/windowed-and-review.tap)

N015는 한 구역의 12행×2열 표가 두 쪽에 걸쳐 행 단위로 나뉠 때 두 쪽의 셀 주소와 속성을 대조한다. Chrome 재시작 뒤 HWP·HWPX 모두 두 쪽의 표 외곽과 크기 조절점을 복원했다. 첫 쪽 모습이 같아도 둘째 쪽 셀의 채우기·보호·내용이 바뀌거나 이전 지문을 받으면 선택을 복원하지 않았다. 이때 현재 커서, 리비전, 디스크의 원본과 복구본이 유지됐다. [두 쪽 표 선택 검증](evidence/parallel-implementation-2026-11-22/row-split-table-selection-241.json)

같은 파일을 동시에 선택하면 한 탭에 열리고 손상 파일의 임시 탭만 닫힌다. 자동 복구를 끄고 기존 문서에 암호를 걸어 저장하자 이전 평문 복구본이 삭제됐다. Chrome에서 암호를 입력해 파일을 다시 열고 기존 원본도 대조했다. [파일 열기·닫기·암호 보호](evidence/parallel-implementation-2026-11-22/file-open-close-recovery.json)

자료 검색은 서로 다른 첨부의 같은 셀 주소와 Excel의 뒤쪽 셀 C180을 구분했다. 실제 로컬 Qwen의 답과 인용한 원본 셀 값을 대조했다. Windows에서 선택 폴더에 파일을 추가·수정·삭제하면 SQLite 색인이 갱신됐다. 합성 질의 22개에서 근거가 있는 18개의 출처 1위 적중은 BM25 18개, E5 11개, 결합 검색 17개였다. 근거 없는 4개 질의의 오탐은 각각 0개, 4개, 0개였다. [AI 인용](evidence/parallel-implementation-2026-11-22/qwen-source-locations.json) · [Windows 변경 감지](evidence/parallel-implementation-2026-11-22/reference-change-events.json) · [검색 비교](evidence/parallel-implementation-2026-11-22/retrieval-comparison.json)

실제 로컬 Qwen은 편집기가 고유한 스타일 이름과 원문 위치로 좁힌 후보 중 가져온 번호 스타일과 머리말과 병합 셀의 저장 글자 스타일을 선택했다. 병합 셀은 저장 후 다시 열어 적용 결과를 확인했다. 수동으로 기록한 본문·셀 매크로에서는 실제 입력값을 가린 상태로 재생했고 글상자 채우기도 저장·재열기·되돌리기를 거쳤다. 기관 양식에서는 지정한 입력란에만 검토 문장을 넣고, 혼합 서식·병합 셀과 원본을 보존했다. 검토 ZIP의 재보관 검증에는 Chrome의 OPFS 폴더를 사용했다. [스타일](evidence/parallel-implementation-2026-11-22/qwen-portable-styles.json) · [수동 매크로](evidence/parallel-implementation-2026-11-22/qwen-manual-macros.json) · [글상자](evidence/parallel-implementation-2026-11-22/qwen-textbox-macro.json) · [HWP 양식](evidence/parallel-implementation-2026-11-22/qwen-institution-form-hwp.json) · [HWPX 양식](evidence/parallel-implementation-2026-11-22/qwen-institution-form.json)

HWP·HWPX에서 두 미주 문단을 거꾸로 선택한 뒤 Chrome을 다시 열어 선택 방향과 본문의 원래 복귀 위치를 확인했다. 파일 쓰기·복구 오류 29건과 열기·닫기·암호 복구 검사 7건이 통과했다. 제품 엔진으로 편집기 회귀 검사 2,143건과 런처 92건이 통과했다. 편집기에서 건너뛴 기본 엔진 전용 보호 검사 1건은 해당 엔진을 연결해 별도로 통과했다. [미주 복원](evidence/parallel-implementation-2026-11-22/endnote-restart.json) · [파일 쓰기 오류](evidence/parallel-implementation-2026-11-22/file-write-faults.json) · [회귀 검사 집계](evidence/parallel-implementation-2026-11-22/regression-summary.json)

기관 양식에서 표·본문·머리말의 조합에 따라 지원 범위가 다르다. 로컬 Qwen으로 만든 검토 문장으로 혼합 서식 병합 셀과 단일 문단 머리말·홀수 꼬리말을 함께 채웠다. 편집 후 재열기에서 짝수 꼬리말과 원본을 대조했다. 복합 머리말·꼬리말을 보존하거나 문자 치환 후 제어 위치를 확인할 수 없으면 사본 생성을 중단한다. [혼합 양식 HWP](evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-hwp.json) · [혼합 양식 HWPX](evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-hwpx.json)

한컴 한글 13과 11에서 작성한 HWPX 두 개의 저장 스타일을 서로의 문서로 가져왔다. 각 사본을 Jueony에서 다시 열어 마지막 두 수준의 빈 형식을 포함한 10수준 번호 정의와 스타일 속성을 대조했다. 한컴 한글에서 사본을 열어 출력물을 비교하는 검증은 남아 있다. [원본 및 사본 대조](evidence/parallel-implementation-2026-11-22/hancom-numbering-roundtrip.json)

고정 HWP 샘플의 저장 스타일에서 7수준 번호를 별도 HWP로 옮겨 저장하고 재열었다. 저장된 문단·글자 정의와 각 수준의 번호 형식이 원본과 일치했다. 조사한 다른 스타일 81건은 고급 테두리, 해석되지 않은 탭 또는 대상 구역 개요 불일치 등의 이유로 거절됐다. [HWP 번호 스타일](evidence/parallel-implementation-2026-11-22/hwp-binary-numbering-audit.json)

## 자료의 근거 위치

N034에서 HWP와 HWPX의 일반 본문 및 평면 표의 문단·셀을 Unicode 추출문과 대조한다. 추출문 전체가 엔진에서 확인한 순서와 일치할 때만 정확한 주소를 표시한다. XLSX의 보이는 시트에서는 주소를 값과 함께 기록한다. 검색과 조회 도구는 제공하는 구간에 온전히 포함된 주소만 전달한다.

AI 응답의 **자료 범위와 출처**에서 한글 문단 또는 셀을 고르면 연결 자료의 업무, 첨부한 채팅, 원본 SHA-256을 다시 확인한다. 디스크에서 확인한 자료는 인용한 바이트의 확인용 사본을 열고, 미저장 자료는 같은 버전의 열린 탭에서 이동한다. Chrome에서 모의 모델이 총액과 단위를 인용한 뒤 2행 2열로 직접 이동한 것을 확인했다. HWP와 HWPX에서 동일한 수치가 여러 평면 표 셀에 있는 경우 각 셀의 위치를 검증했다.

일반 중첩 표에서는 추출문과 엔진의 정확한 검색 결과가 한 위치로 일치할 때 바깥 셀과 안쪽 셀 주소를 전한다. 같은 안쪽 표에서 문단 전체가 동일한 값이면 추출문과 실제 검색 건수를 대조하고 셀의 저장 순서대로 각각 연결한다. HWP와 HWPX에서 같은 값 두 건을 각각 다른 좌표에 연결했고, 바깥 본문과 표에 걸친 동일 값은 추출문 줄 번호를 유지했다. Chrome에서 같은 금액 두 건을 각각 선택해 중첩 표의 2행 1열과 2행 2열로 이동했고 원본 바이트도 확인했다. 필드나 다른 개체가 함께 있는 복합 자료도 출처의 추출문을 사용한다. Chrome에서 Excel 출처의 **예산 · C2**를 골라 파일과 시트의 저장값 `12500`을 확인했다. Excel 확인 화면은 원본 SHA-256이 일치하는 표시 시트의 저장값을 읽는다.

N034와 G126에서 Excel 시트 이름과 셀 주소를 함께 지정한 읽기 전용 요청을 검증했다. 합성 파일의 예산 시트와 결산 시트는 모두 C2가 있었고 저장값은 각각 `12500`, `9999`였다. 로컬 Qwen3.5가 **예산 시트 C2**의 조회를 요청했고, Jueony는 일치하는 셀 하나의 저장값과 출처를 채팅에 표시했다.

PDF는 실제 파일의 쪽 번호를, Word는 표 셀을 포함해 본문 XML 순서의 문단 번호를 추출문 위치에 연결한다. Chrome에서 로컬 Qwen3.5가 **PDF 1쪽**과 **Word 본문 3문단**을 조회했다. 각 위치에 하나의 완전한 근거가 확인된 경우 Jueony가 추출문을 그대로 채팅에 표시했다. 출처를 눌러 원본의 해시를 다시 확인하고 같은 쪽·문단을 열었다. PDF·Word·Excel 원본과 현재 편집 문서가 유지됐다. 복합 문서의 OCR·읽기 순서 품질과 운영 모델 검증은 남았다.

## 기존 표 반복 작업

N005의 임의 셀 분할을 최신 Chrome에서 55건 검증했다. HWP와 HWPX에서 기본 셀, 중첩 표, 이름이 있는 문단, 지원하는 누름틀과 캡션, 여러 쪽으로 이어지는 셀을 나눴다. 실제 채팅과 저장·재열기, 요청별 되돌리기·다시 실행을 확인했다. 무효한 격자나 대상, 보호된 셀과 소유자를 식별할 수 없는 일부 필드는 변경 전에 거절했다. 검수용 로컬 응답으로 4가지 모델 연결을 거쳤으며 독립 한글 비교는 남았다.

N038에서 완료한 AI 요청 중 기존 평면 표의 셀 내용·서식과 행·열 추가·삭제를 반복 작업으로 저장할 수 있다. 실행할 때 대상 표를 고르고 변수를 입력한다. 기록한 표와 대상의 원문·서식·격자를 대조하며, 편집 권한과 저장 보존 검사는 기존 문서 명령을 사용한다. 문서가 설정창을 연 뒤 바뀌면 재확인하도록 안내한다.

Chrome에서 AI가 만든 셀 변경을 기록하고 기존 변경을 되돌린 뒤 새 변수값으로 재실행해 HWPX에 저장·재열기했다. 중첩되어도 해당 표의 격자·본문·서식을 확인할 수 있으면 일반 셀 값과 지원되는 단독 행·열 변경을 기록할 수 있다. Chrome에서 내부 표의 행을 새 변수로 추가한 뒤 재열어 바깥 셀을 대조했다. HWP와 HWPX에서 중첩 행·열 명령, 두 단계 중첩 셀 값 변경, 다른 계층의 표 거절 및 원본 복원을 확인했다.

Chrome에서 AI로 일반 본문의 잠금이 없는 단독 도형 한 개의 단색 채우기를 바꾸고 변경 내용을 확인했다. 그 명령을 반복 작업에 저장해 되돌린 뒤 같은 속성의 도형을 선택해 재실행하고 다시 열었다. 네이티브 HWP·HWPX에서 다른 도형과 속성의 보존, 다른 대상 거절 및 한 번 되돌리기를 확인했다. 병합·보호 표의 반복 실행, 그림·복합 도형과 기타 개체 조작은 후속 범위다.

## 수동 편집 기록

N039에서 **반복 작업 → 문단 정렬 기록**을 시작하고 일반 본문의 왼쪽·가운데·오른쪽·양쪽·배분 정렬을 기록한다. Chrome에서 실제 Ctrl+Shift+C 입력과 다른 정렬 명령이 각각 한 번씩 기록되는 것을 확인했다. 기록은 현재 업무에 저장한다. 저장 기록과 내보낸 JSON에는 시작 문서의 SHA-256과 문단 위치·해시를 넣는다. 같은 바이트로 다시 연 문서에서 **현재 문서에 불러오기** 또는 **JSON 가져오기**를 사용한다. Chrome에서 화면을 닫고 다시 띄운 뒤 업무에 저장된 기록을 불러왔다. 다른 문서와 파일 저장 명령을 거절했고, 일치하는 원본에서 정렬 두 건을 재생한 뒤 한 번에 되돌렸다.

불러온 정렬 기록을 **채팅으로 요청**에서 확인하고 보낼 수 있다. 모델에는 기록된 정렬 명령과 문단 ID를 보내며 원문과 파일명, 자료 및 이전 대화는 제외한다. 모의 모델이 정렬 하나를 바꾸자 문서에 적용하지 않았고, 같은 순서의 정확한 명령을 돌려받은 경우 Chrome에서 재생하고 한 번에 되돌렸다.

2026-11-22. **반복 작업 → 수동 편집 기록**에서 일반 본문의 키 입력과 삭제, 같은 문단의 선택 글자 교체, 확정된 한글 조합을 정렬과 함께 기록한다. 한 문단에서 이어진 입력은 시작 원문과 최종 결과를 대조해 저장할 편집 한 건으로 재생한다. 내보낸 JSON에는 재생할 입력 문자열이 들어간다. AI 채팅은 문단 ID와 편집 범위, 입력값 표식만 받아 정확한 순서와 값을 돌려준다. 실제 문자열은 편집기에서 적용한다.

Chrome에서 HWP와 HWPX의 실제 입력, 선택 교체, 중간 한글 조합을 제외한 최종 글자 기록을 검증했다. HWP는 내보낸 JSON을 가져왔고 HWPX는 업무를 다시 열어 저장된 기록을 불러왔다. 모의 모델이 입력값 표식을 바꾸면 원본 바이트가 유지됐다. 일반 편집 지시와 분리한 짧은 매크로 요청으로 로컬 Qwen3.5 0.8B에서도 두 형식의 기록을 재생했다. 모델에 보낸 요청에서 원문과 입력 문자열이 빠졌는지 확인했고, 저장한 파일을 다시 읽고 한 번 되돌린 뒤 원본을 대조했다. 여러 문단을 가로지르는 삭제는 매크로 기록을 취소하며 일반 되돌리기를 지원한다. 개체·특수 영역과 문단 구조 편집 기록, 운영 모델 및 독립 한글 비교는 남았다.

## 장문 문서 조회

N030에서 **문서·자료 조회 도구**를 켜면 12만 자 또는 1,000문단을 넘는 문서를 나누어 조회한다. 처음에는 구역별 문단 수만 보내고, 한 번에 문단 ID 40개 또는 본문 4,000자를 반환한다. 문단 응답에 남은 범위를 표시하고, 사용자가 문서를 바꾸거나 편집하는 동안 도착한 조회 응답은 거절한다. 일반 문서에서도 읽은 글자 범위를 벗어난 최종 편집을 차단한다.

Chrome에서 12만 자가 넘는 36문단 HWPX의 전체 본문을 먼저 보내지 않고 마지막 문단의 확인일을 읽었다. 모의 모델 세 번 호출과 문서 바이트를 확인했다. **이 요청에서 조회한 본문 편집**을 선택하면 직접 읽어 편집 가능으로 확인된 본문 문단의 범위를 한 번 바꿀 수 있다. Chrome에서 조회하지 않은 날짜의 변경을 거절하고, 조회한 제목만 바꿔 저장·재열기한 뒤 한 번에 되돌렸다. 보호·복합 문단은 읽기용이며 편집용으로 재검사할 수 있는 본문 한도는 120만 자다.

로컬 Qwen3.5에서 Unicode 추출문 기준 122,595자인 HWPX를 열었다. 초기 요청의 본문 문단은 0개였다. 처음에는 확인되지 않은 출처를 제안하거나 문단 주소를 여러 번 잘못 요청했다. 장문 조회에 첫·마지막 문단 주소를 제공하고 문단 전체를 요청하는 읽기용 안내를 보냈다. 문단 번호를 명시하지 않은 질문에도 마지막 문단을 읽어 **2039년 02월 17일**을 답했다. 검사에서 문서 바이트가 일치했다. 여러 유형의 장문 질문과 복합 문단을 운영 모델에서 확인하는 일은 남았다.

N032에서 허용된 조회의 인자가 잘못되면 한 번 바로잡을 수 있는 응답을 돌려준다. 두 번 연속 실패하거나 등록되지 않은 도구를 요청하면 중단한다. 이미 성공한 조회를 다시 요청하면 기존 결과를 사용한 읽기 전용 답변을 요청한다. 일반 본문에서 연속해 읽은 구간은 사용자가 편집을 선택했을 때 한 수정 범위로 사용할 수 있다. 테스트에서 잘못된 문단 범위를 응답받은 모의 모델이 정확한 범위로 다시 읽었다.

읽기 전용 요청의 첫 모델 응답이 조회하지 않은 자료를 인용하면, 그 답변과 출처를 보내지 않고 확인된 근거를 조회하도록 한 번 다시 요청한다. 기존 네 번의 모델 호출 한도 안에서 진행하며, 두 번째 응답도 확인되지 않은 출처를 인용하면 차단한다. Chrome에서 첫 잘못된 출처를 건너뛰고 마지막 문단을 실제로 읽는 네 번의 호출과 원본 바이트를 검사했다.

N033의 자료 조회는 전각 숫자와 분해된 한글도 찾아 원래 글자 범위와 셀 주소를 돌려준다. 한국어 색인 모드에서 현행 기준을 묻는 경우 같은 폴더의 문서군을 명시된 시행일이나 적용 시작일로 비교한다. 이미 시행된 최신 판을 우선하고 폐기·초안이라고 명시된 자료는 순위를 낮춘다. 과거 판이나 초안을 요청하면 해당 상태를 우선한다. 시행일 누락·동률처럼 판본을 고를 근거가 부족한 경우 시행일 가중치를 적용하지 않는다.

총예산과 착수·완료일 요청에서는 해당 값이 담긴 예산서와 일정표를 우선한다. 날짜를 지정한 회의는 문서 제목에 있는 날짜를 비교한다. 질문에서 구체적으로 지목한 사업을 선택한 자료에서 찾지 못하면 검색 결과에 본문을 전달하지 않는다. 같은 합성 21파일에서 BM25의 첫 출처 적중은 12/18에서 18/18로, 무답 질문에 자료를 보낸 건수는 1/4에서 0/4로 바뀌었다. 상위 8개 출처 안에 정답이 포함된 비율은 18/18이었다. Chrome에서 현행 예산·착수일·특정 회의록이 첫 자료로 전달되고 다른 사업의 미선택 자료가 전달되지 않는 것을 확인했다. 이 평가는 합성 자료의 검색 결과 범위이며 운영 모델의 인용과 무답 검증은 남았다.

로컬 Qwen3.5에 한국어 검색 결과를 실제 읽기 전용 조회 도구로 연결했다. 모델은 현재 2차 예산 출처를 인용해 **48,000,000원**을 답했고, 선택 자료에 재난 대응 사업이 없는 경우 모른다고 답했다. 일반 편집 모드의 전체 프롬프트는 같은 모델의 기본 문맥 24,576토큰을 초과했다. 두 파일의 출처를 조회 도구로 나눠 읽는 경로에서 답변을 검증했다. 변경된 파일은 없었다.

N035에서 앱이 열린 동안 연결 자료의 파일 지문을 주기적으로 확인하고, **폴더 새로 고침**에서도 같은 갱신을 실행한다. 선택 범위가 유지되는 동안 전과 같은 바이트의 추출 결과를 검색 색인에 다시 쓴다. 바이트가 달라지면 다시 추출하며, 선택 범위를 해제하면 해당 색인과 작업 중 계산을 정리한다. Chrome에서 선택한 HWPX가 최초 한 번, 변경 뒤 한 번 추출됐고 같은 바이트는 기존 결과를 사용했다. 같은 크기·수정 시간인 파일도 내용 지문이 다르면 새로 추출하는 것을 확인했다. 운영체제 수준 백그라운드 실행은 별도 범위다.

Windows 검수판에서는 선택한 파일 하나가 이동하자 채팅 색인 전체가 지워지는 문제를 재현했다. 앱이 갱신할 때 접근할 수 없는 파일이나 폴더만 제외하도록 수정했다. Windows에서 생성·삭제·이동·권한 차단 및 복구, 크기와 수정 시간이 같은 내용 변경을 확인했다. 실행기를 다시 시작한 뒤 SQLite 색인을 재사용했고, 로컬 모의 모델에 최신 선택 자료만 전달했다. 취소 중 들어온 다음 갱신은 앞선 읽기가 끝난 뒤 현재 선택 범위에서 실행한다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

## 조회 도구의 모델 연결과 쪽 번호 단축키

N031에서 GPT Responses, Gemini, HyperCLOVA HCX-005·HCX-007의 조회 도구 왕복을 연결했다. GPT에는 직전 함수 요청, 결과와 암호화된 추론 항목을, Gemini에는 직전 함수 요청과 서명, 대응하는 결과를 보낸다. 두 API의 이전 응답은 실행기 메모리에서 최대 3분간 유지되며 같은 연결의 일치하는 다음 호출에서 한 번 사용할 수 있다. HyperCLOVA Chat Completions v3는 객체 인수와 동일한 `toolCallId`로 결과를 전달하며, 조회 모드의 출력 토큰은 1,024 이상으로 설정한다. 네 모델 경로에서 Chrome의 합성 연결 확인과 실제 문단 조회 왕복을 검증했다. 운영 모델의 응답 품질은 승인 계정에서 별도로 확인한다. [OpenAI 함수 호출](https://developers.openai.com/api/docs/guides/function-calling) · [Gemini API 콘텐츠 구조](https://aistudio.google.com/api-reference/caching) · [CLOVA Studio 함수 호출](https://api.ncloud-docs.com/docs/clovastudio-chatcompletionsv3-fc)

N021에서 쪽 번호 설정을 정식 빌드와 쪽 메뉴에 연결했다. Chrome의 Ctrl+N,P로 HWPX에 새 쪽 번호를 넣고 다시 열었다. 같은 대화상자로 기존 쪽 번호의 위치, 모양과 장식 문자를 원래 문단에서 바꿀 수 있다. HWP와 HWPX로 저장한 뒤 번호 값과 본문을 대조했다. 세 구역이 있는 두 형식에서도 2구역 번호를 왼쪽에서 오른쪽으로 옮겼다. 1구역 위치는 유지됐고 별도 설정이 없는 3구역은 새 위치를 이어받았다. HWP는 저장할 때 커서 위치를 기록하므로 실행 취소 전후 바이트는 같은 구역의 같은 커서 위치에서 비교했다. 한 번의 실행 취소로 이전 바이트가 복원됐다. 특수 영역과 독립 한글 비교는 남았다.

G054에서 HWP·HWPX의 두 색 선형 그러데이션을 AI에 연결했다. 색이 없는 배경, 무늬가 없는 단색, 기존의 단순 선형 그러데이션을 대상으로 두 색과 각도를 지정한다. 선택한 홀짝, 테두리 영역, 표시 조건과 다른 구역은 유지한다. 원형·혼합·고급 그러데이션과 그림은 보호하며 지정한 색·각도·구역과 모델 명령이 다르면 적용하지 않는다.

Chrome에서 로컬 Qwen3.5의 실제 명령으로 양쪽 쪽 배경을 바꾼 뒤 **변경 확인**에 두 색과 각도가 표시되는 것을 확인했다. 두 형식에서 저장한 파일을 다시 열고 한 번 되돌려 이전 바이트를 대조했다. 엔진 검사에서는 홀수 쪽만 다시 바꾼 뒤 다른 쪽의 테두리와 옆 구역이 유지됐고 오래된 명령과 지원하지 않는 원본을 거절했다. 독립 한글의 표시·인쇄 비교는 남았다.

G056에서 로컬 Qwen에 현재 본문 구역, 번호로 지정한 여러 구역 또는 전체 구역의 용지 방향과 여백을 요청했다. 본문과 대화 기록은 전송하지 않으며, 현재 본문 구역을 확인할 수 없거나 모델이 구역 범위·설정값을 바꾸면 적용을 거절한다. Chrome에서 HWP·HWPX 각각 2구역만 가로로 설정했고, 1·3구역만 가로로 설정했으며, 마지막으로 전체 구역의 아래 여백을 22mm로 바꿨다. 각 요청에서 다른 속성과 본문을 유지하고 저장·재열기와 한 번 되돌리기 후 원본 바이트 일치를 확인했다. 복합 문서와 독립 한글 검증은 남았다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

G057에서 HWP·HWPX에 저장되는 기본 텍스트 바탕쪽을 로컬 Qwen으로 생성·수정·삭제했다. 정확한 문구와 구역, 종류를 지정하는 요청은 본문과 대화 기록, 기존 문구를 모델에 보내지 않는다. 문구 수정 뒤 위치와 글자 크기·색·진하게가 같은지 저장 재열기로 대조했고, 세 작업 모두 한 번 되돌려 원본과 바이트가 일치했다. 복합 표 바탕쪽의 삭제 요청을 거절해 원본을 보호했다. HWP의 일부 홀짝 조합과 독립 한글 검증은 남았다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

N038에서 HWP·HWPX의 중첩 표 셀과 단순 도형을 로컬 Qwen으로 수정하고 반복 작업으로 저장했다. 두 형식에서 변수가 있는 행·열 추가와 지정한 행·열 삭제 9건을 확인했다. 한 번 되돌린 뒤 원본 바이트와 대조했고 모델을 다시 호출하지 않고 반복 작업을 실행했다. 저장한 파일을 다시 열어 새 값과 도형 색, 안쪽 표의 격자와 기존 셀, 바깥 표의 본문을 확인했다. 바깥 셀에 문장이 있는 HWP의 행 삭제는 바깥 높이를 다시 계산하도록 수정했다. 엔진 검수에서 두 문서 형식의 첫 행과 끝 행 삭제 뒤 바깥 표가 59.3에서 51.8로 줄었고, 다시 연 파일에서도 51.8을 유지했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

N032에서 조회하지 않은 출처를 인용한 첫 응답을 의도적으로 넣었다. 편집기가 그 응답을 폐기한 뒤 로컬 Qwen은 장문의 마지막 문단을 실제로 읽고 최종 확인일을 **2026년 12월 31일**로 답했다. 처음 모의 응답 한 번과 실제 모델 호출 세 번으로 기존 한도를 지켰다. 폐기한 응답은 재조회 요청에 전달되지 않았고 문서 바이트는 유지됐다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

N037에서 첨부 자료의 숫자 항목을 이름으로 지정해 읽기 전용으로 조회했다. 검색 결과에 번호와 원본 수정 지시가 함께 있었고 로컬 Qwen은 조회한 번호 **54219**와 출처를 반환했다. 채팅에 참조한 파일이 표시됐고, 편집 중인 문서와 첨부 원본 바이트는 모두 유지됐다. 해당 질문은 검색 결과 한 곳에서 숫자 값을 확인했을 때만 모델 답변을 그 값과 출처로 제한한다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

G011에서 OpenAI Responses·OpenAI 호환·Claude·Gemini·HyperCLOVA X의 요청 형식을 검사했다. 모의 공급자에게 두 합성 자료를 보내 전체 문맥에서는 사용자 입력의 자료 필드에, 조회 후에는 각 공급자의 도구 결과에 파일명과 본문이 담기는 것을 확인했다. 로컬 OpenAI 호환 조회에서 요청에서 추출한 검색어는 사용자 입력에 전달한다. 마지막 답변의 인용 후보는 실제 조회에서 돌려받은 자료 ID로 제한한다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

N032에서는 읽기 전용 조회 중 근거를 받은 뒤 잘못된 도구 호출이 반복되면 남은 호출 한도에서 확인한 근거로 최종 답변을 요청한다. N037의 합성 첨부 두 건에서 로컬 Qwen은 자료 조회 도구를 명시한 질문에 서울 **73184**, 부산 **92653**을 답하고 두 출처를 표시했다. Windows 검수 묶음에서 반복하자 같은 번호와 출처를 반환하면서 부산 자료의 무관한 문구도 함께 인용했다. 두 실행에서 열린 문서를 보존했고, 반복 검수에서 첨부 원본도 다시 읽어 확인했다. 일반 질문 표현과 실제 운영 모델에서 추가 검증이 필요하다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

짧은 본문의 읽기 전용 요청은 처음에 문단을 끝까지 읽고, 답이 빠진 경우에만 읽기를 이어가도록 모델에 안내한다. 이전 검수의 조회 결과에는 사업비가 포함되지 않았다. 안내를 보강한 뒤 Chrome에서 한 번의 문단 조회와 한 번의 답변으로 원문의 **12,500천원**을 확인했고 문서 바이트가 일치했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

## 저장 글자 스타일과 자료 권한 해제

N012에서 AI가 현재 문서의 저장 글자 스타일 이름과 ID를 조회하고 일반 본문의 일부에 적용한다. 문단의 원문과 글자 위치, 저장 스타일 정의를 적용 직전에 재검사하며 변경 확인에 적용한 스타일과 정확한 글자 범위를 표시한다. HWP와 HWPX에서 글자 모양과 원문 보존, 재열기 및 단일 되돌리기를 검사했다. 전체 앱에서는 로컬 모의 모델이 `가😀나다라` 중 `😀나`에만 업무 강조 스타일을 적용했고, 저장한 HWPX를 다시 열어 확인했다. 보호 영역이나 특수 영역, 독립 한글의 재열기는 별도 검증 범위다.

N037에서 사용자가 AI 요청 중에 임시 자료를 제거하거나 폴더 자료의 사용 범위를 철회하면 진행 중인 처리를 취소한다. Chrome에서 임시 첨부를 해제한 뒤 도착한 문서 수정 제안을 차단했고, 문서 바이트가 유지됐다. 로컬 모델이 검수용 참고자료의 지시를 읽은 뒤 합성 문서에 변경을 적용하는 사례도 재현했다. 문서 조회는 기본 읽기 전용으로 바꿨다. 사용자가 해당 요청의 본문 편집을 선택하지 않으면 조회를 마친 뒤 생성된 유효한 편집 명령도 적용하기 전에 거절한다. 실제 승인된 운영 모델의 인용과 무답 평가는 남았다.

선택한 참고자료를 모델에 보낸 요청에서 편집이나 파일 작업을 제안하면 사용자 요청, 대상 문서, 자료 이름과 변경 내용을 먼저 보여 준다. 일반 채팅과 사용자가 편집을 허용한 조회에 적용한다. 출처가 빠진 모델 응답도 같은 절차를 거친다. Chrome에서 Escape로 닫을 때 문서 바이트가 유지됐고, 명시적으로 승인하자 미리 본 한 글자만 바뀌었다. 한 번 되돌려 원본 바이트를 복원했다. 별도 검사에서 확인 중 문서가 바뀌거나 요청이 취소되면 적용을 거절했고, 연결된 원본 파일 저장은 승인한 명령만 실행했다.

## 스타일마당과 표·구역 서식 재검증

N013에서 가져온 기관 프로필을 편집기의 **서식 → 스타일마당 적용**에 연결했다. 적용 전에 추가할 스타일과 번호키를 보여 주고, 문서와 프로필을 다시 확인해 문서 사본에서 검증한 뒤 적용한다. Chrome에서 JSON 가져오기, 메뉴에서 스타일과 Ctrl+1 연결, 번호키와 AI 요청으로 가져온 문단 스타일 적용, HWPX 저장과 재열기를 확인했다. 프로필 가져오기와 번호키 연결은 사용자 조작으로 한다.

저장 높이·너비, 기본 탭, 바탕쪽을 AI 변경 내역에 다시 표시했다. 설치에 포함된 글꼴은 그대로 사용하고, 빌드에서 제거된 외부 글꼴 주소는 읽기 후보에서 제외했다. 로컬 모의 GPT Responses, Claude, Gemini, OpenAI 호환 서버를 사용한 Chrome 검사에서 HWPX 셀 너비 15건, 행 높이 14건, 구역 서식과 줄 번호 10건, 바탕쪽 11건이 통과했다. 네 묶음 모두 페이지 오류, 콘솔 오류, 외부 요청이 0건이었다.

G042에서 HWP의 일반 본문 표에도 AI 열 너비와 행 높이 편집을 연결했다. 전체 행에 걸친 열이나 전체 열에 걸친 행을 균등하게 맞추거나 지정한 밀리미터 값으로 바꾼다. HWP로 다시 저장할 때 문서 전체의 내용과 배치, 수정한 표의 셀과 글줄 위치를 확인한다. Chrome에서 HWP의 균등 변경과 직접 지정 각각을 검증하고, 한 번 되돌린 바이트와 다시 실행한 뒤 저장한 표를 대조했다. 보호·병합·혼합 서식 원본과 내용이 넘치는 높이 변경은 거절했다.

표가 하나이고 열 전체 또는 행 전체를 같게 해 달라는 단독 요청에는 로컬 모델로 검증된 대상과 범위만 보낸다. 로컬 Qwen3.5 0.8B로 Chrome 채팅에서 두 요청을 각각 실행하고 저장한 HWP를 다시 열었다. 모델이 다른 범위를 반환하거나 다른 편집을 더한 경우 적용을 거절한다. 여러 표·참고자료·별도 명령이 함께 있는 요청은 기존 채팅 경로를 사용한다. 독립 한글과 운영 모델 비교는 남았다.

G125의 **검토 → 쪽 배치 검사**에서 편집기가 배치한 글줄을 종이와 셀의 위·아래·왼쪽·오른쪽 경계와 대조한다. Chrome에서 오른쪽 종이 밖에 놓인 표 글줄을 HWP와 HWPX에서 찾아 정확한 셀로 이동했다. 로컬 Qwen3.5는 읽기 전용 도구를 호출해 두 형식 모두 **1쪽 · 표의 글줄이 종이 경계를 벗어납니다.**라고 답했다. 검사와 조회 전후의 복구 바이트 및 원본 파일을 대조했다. 셀의 가로 넘침과 종이 위쪽 넘침, 여러 쪽 표와 중첩 표의 셀 구분도 검사했다. 배치 자료에 포함되지 않는 글줄과 인쇄 조판의 독립 한글 비교는 남았다.

G053에서 AI가 현재 구역, 선택한 구역, 문서의 모든 구역에서 쪽 테두리의 머리말·꼬리말 포함을 각각 바꾼다. 쪽 기준의 양쪽·홀수·짝수 설정에 적용하고 구역별 배경, 여백, 본문과 첫 쪽 표시를 유지한다. HWP·HWPX에서 단색, 두 색 그러데이션과 지원되는 내장 그림 배경을 저장하고 다시 열었다. 포함 설정을 바꾼 뒤 그림 배치와 바이트가 일치했다. 종이 기준이 섞이거나 대상의 그림 데이터를 읽을 수 없으면 적용 전에 거절한다. Chrome에서 1·3구역의 머리말과 전체 구역의 꼬리말을 따로 바꾸고 두 번째 요청을 한 번에 되돌렸다. 다양한 복합 배경과 독립 한글 비교는 남았다.

Chrome에서 로컬 Qwen의 실제 응답으로 HWP·HWPX의 현재 2구역은 머리말과 꼬리말을 포함하고, 1·3구역은 머리말을 포함하고, 전체 구역은 꼬리말을 제외했다. 여섯 요청 모두 양쪽·홀수·짝수의 포함 설정과 구역별 배경색을 저장한 파일에서 대조했다. 한 번 되돌린 뒤 원본과 바이트가 일치했고, 대상 중 편집할 수 없는 테두리가 하나라도 있으면 모델을 호출하지 않는 동작을 검사했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

G056에서 AI가 기존 `set_page_setup` 명령을 묶어 선택한 구역의 용지 방향과 전체 구역의 아래 여백을 바꾼다. HWP·HWPX 엔진과 모의 모델을 연결한 Chrome 채팅에서 저장·재열기·되돌리기를 확인했고 개별 왼쪽 여백과 본문이 유지됐다. 엔진 검사에서 일부 구역의 여백이 본문을 없애는 요청은 변경 전에 거절했다.

A028의 구역 나누기 요청에서 새 구역의 용지·방향·여백과 머리말·꼬리말 포함을 함께 지정할 수 있다. 변경 확인은 추가한 구역과 적용한 설정을 표시한다. HWP·HWPX의 Chrome 채팅에서 새 구역에 상속된 그림 배경의 바이트, 앞뒤 구역의 설정과 본문, 저장·재열기, 한 번에 되돌리기를 검증했다. 나눈 뒤 용지 설정 단계에서 실패한 경우 원본 바이트와 편집 이력이 복원됐다. 한글 2024 직접 비교와 운영 모델이 새 구역 요청을 해석하는 품질 검증은 남았다. [명령과 지원 범위](65-agent-section-split.md)

참고자료가 없는 로컬 OpenAI 호환 요청에서 사용자가 새 구역의 용지나 테두리를 구체적으로 지정하면 구역 나누기 명령과 현재 문단·구역의 정보만 모델에 전달한다. 모델 응답에서 명시한 방향·여백·머리말·꼬리말 포함 항목이 빠지면 구역을 나누기 전에 요청을 거절한다.

로컬 Qwen3.5 0.8B는 합성 HWPX에서 둘째 문단 앞을 나누고 새 구역에 가로 용지, 22mm 위 여백과 머리말 포함을 함께 적용했다. 이 요청의 응답은 약 8초 걸렸다. 앞 구역의 용지와 테두리 설정, 두 문단의 원문을 대조했고 요청을 한 번 되돌린 뒤 원본 바이트와 일치했다.

## 비정상 종료와 복구

N044에서 앱이 자동 저장하거나 문서를 닫을 때, 마지막으로 읽거나 저장한 복구본의 식별자를 저장소에서 확인한다. 그 뒤에 기록된 복구본이 있으면 저장이나 삭제를 멈추고 열린 문서를 유지한다. 기존 복구본은 처음 열 때 내용과 무결성 정보를 보존하며 식별자를 부여한다. 창 전체를 종료할 때는 여러 복구본의 쓰기와 폐기를 한 번에 처리하고, 도중에 실패하면 기존 기록을 남긴다.

격리된 Chrome을 강제 종료한 뒤 HWP와 HWPX의 미저장 편집을 복구하고 원본 바이트를 대조했다. 종료 확인 12건과 문서 닫기 4건을 검증했다. AI 문서 작업 15건에서는 탭 닫기 중 최신 복구본이 발견되면 탭을 유지하고, 승인된 HWP·HWPX 원본 저장은 재읽기까지 확인했다. Windows 고정 WebView2에서도 실제 브라우저 프로세스를 강제 종료한 뒤 같은 HWPX 복구본의 바이트를 확인했다. Windows 설치 앱 검수본은 MSVC 링커 `link.exe`가 없어 빌드가 멈췄다. 설치 앱의 실제 창 종료와 운영체제 전체 장애는 별도 검증 범위다. [복구 검증 기록](106-recovery-integrity.md)

N018에서 같은 실행 중의 되돌리기·다시 실행 이력과 새 프로세스의 이력을 비교했다. Chrome 프로세스를 다시 시작하면 HWP·HWPX의 문서는 복구되고 새 편집기의 되돌리기와 다시 실행 기록은 비어 있다. 저장을 위해 계산된 표 높이가 직전 AI 명령에 함께 기록된 경우, 파일을 다시 읽어 일치함을 확인한 뒤에만 이전 요청의 되돌리기를 연결한다. HWP·HWPX에서 저장 취소 뒤 요청별 되돌리기를 거절하고 같은 문서의 재저장 후 한 번에 되돌리거나 다시 실행했다. 브라우저 다운로드는 사용자 확인을 쓰며, 되돌리기는 일반 편집 메뉴에서 한다. 그 외 편집 명령의 이력 수명과 독립 한글 비교는 남았다.

N014에서 HWP·HWPX의 일반 글상자 커서, 정방향·역방향 범위, 회전 글상자와 탭 전환을 실제 Chrome에서 검증했다. 한글 조합을 확정한 뒤 화면을 다시 열어 글상자 본문과 미저장 상태, Unicode 커서를 대조했다. 캡션과 보호 영역 등 일반 글상자와 다른 소유자는 이 복원 경로에서 거절한다. N016에서는 엔진이 문서에 필드가 없다고 확인하면 일반 중첩 셀의 텍스트 범위를 기존 복원 경로로 전달한다. 기존 필드 보호와 미주 복원도 함께 검사했다. 복합 필드와 독립 한글 비교는 남았다.

N015에서 본문의 수식 한 개 또는 수식과 문서에 포함된 그림을 함께 선택했을 때 업무를 다시 열면 선택 순서와 활성 개체를 복원한다. Chrome의 HWP·HWPX 네 가지 검사에서 저장한 선택, 재열기 뒤 실제 선택, 문서 바이트 보존, 채팅의 키보드 포커스를 대조했다. 본문이 바뀌면 이전 선택을 거절한다. 기존 그룹과 바깥 도형 복원은 네이티브 엔진에서도 검증했다. 보호·캡션·중첩 개체와 복합 그룹의 별도 화면 비교는 남았다.

N023은 Chrome의 배율·좁은 화면 등 6건을 다시 통과했다. 이 검사는 브라우저에서 배율과 뷰포트를 조절한다. Windows 디스플레이 설정과 복수 모니터 좌표에서의 동작 비교는 별도 범위다.

N043에서는 실제 Windows 파일에 대한 저장·교체 검증 11건을 통과했다. HWP·HWPX와 합성 HWT를 사용해 읽기 전용, 독점 잠금, 교체 차단, 외부 수정 감지와 사본 보존을 확인했다. Windows 설치 앱의 파일 선택창과 조직의 파일 권한 환경은 별도 범위다.

## 한국어 검색 비교 실험

N036에서 합성 파일 21개와 질문 22개로 BM25, 양자화 다국어 E5 임베딩, 두 순위를 결합한 검색을 비교했다. 앱이 허용한 구간만 평가했고 외부 모델 호출은 0건이었다. 답이 있는 18개 중 첫 출처가 일치한 건수는 BM25 12건, 임베딩 11건, 결합 14건이다. 무답 4건에 대한 출처 오탐은 각각 1건, 4건, 1건이다. 로컬 CPU에서 평균 검색 시간은 약 1.6ms, 7.3ms, 9.3ms였고 임베딩 프로세스의 최대 작업 메모리는 약 626MiB였다. 잠금 버전을 `--compare-embeddings`로 재현할 수 있다. 이 표본의 개선 폭과 앱 자산·메모리 비용을 함께 고려해 기존 BM25 옵션을 유지했고 결합 검색은 평가 단계에 남겼다. [다국어 E5 모델 카드](https://huggingface.co/intfloat/multilingual-e5-small) · [고정 모델 자산](https://huggingface.co/intfloat/multilingual-e5-small/tree/6a0d452a575215f80b8f66276dd4ee5d504942c6/onnx)

## 공문 본문 초안과 화면 구조

N040에서 기본 업무 양식의 빈 본문 항목에 AI 제안을 받을 수 있다. 사용자가 그 자리에서 입력한 메모와 빈 본문 항목 이름을 선택한 모델로 보낸다. Chrome에서 허용 밖 문단 서식 제안을 거절했고, 사용자가 이미 채운 본문을 보존하고 확인한 초안만 별도 HWPX 사본에 넣었다.

편집기 **기관 양식**에서 기관이 제공한 HWP·HWPX 파일을 선택한다. 일반 본문과 단순 표에서 `{{항목}}`에 값을 채운다. `{{본문:항목}}`을 사용한 빈 항목에는 확인한 문장 초안을 제안받을 수 있다. 앱은 파일명·양식 원문·이미 입력한 값을 제외하고 본문 항목 이름과 메모만 AI에 보낸다. HWP·HWPX 사본에서 용지와 스타일, 표 및 원본 파일의 바이트를 대조했다. Chrome에서 사용자 양식의 AI 제안을 확인해 새 HWPX 사본으로 열었다.

**반복 작업 → 문서 검토 묶음**에서 현재 문서, 선택한 붙임과 검토 메모를 초안 ZIP으로 다운로드한다. 문서와 붙임의 바이트 수와 SHA-256을 묶음에 기록한다. Chrome이 실제로 받은 ZIP을 다시 열어 HWPX 본문과 붙임 원본의 일치를 확인했다. 기관 결재 시스템과 장기 보존소의 통합은 남았다.

N017에서 새 편집기가 시작될 때 현재 사용자 프로필의 기본 용지와 글자 설정을 읽기 전용으로 가져온다. Chrome에서 저장한 220mm 너비가 새 탭에 적용됐다. 스타일 창과 리본을 다시 열고 환경 JSON을 가져왔으며, 쓰기 실패와 미래 버전에서도 저장된 값이 유지되는 것을 확인했다. 보기 설정 8건과 언어별 글꼴 설정 9건을 검사했다. 대표 글꼴의 일곱 언어 설정은 HWP·HWPX 저장과 재열기에서 대조했다. 실제 한글의 기본값 비교는 남았다.

N019에서 실행 기능이 마련되지 않은 문단 띠와 삽입 메모 자리표시 명령의 비활성 조건을 정식 빌드에 연결했다. 메뉴, 문맥 메뉴와 명령 처리기의 비활성 상태를 확인했다. 기존 문서 메모 기능은 해당 메뉴에서 열 수 있다.

N029에서 참고자료를 읽은 AI 요청의 표와 쪽 편집은 문서 사본에서 먼저 실행하고 저장 재열기를 검증한다. 승인 화면은 검증한 표의 행·열 개수와 용지 방향·여백의 전후 값, 그리고 각각의 적용 위치를 표시한다. HWP와 HWPX에서 행 추가와 위 여백 20mm에서 22mm로 바꾸는 요청을 확인했다. 취소 뒤 원본 바이트가 일치했고, 승인 뒤 저장·재열기와 한 번 되돌리기를 검증했다.

적용 후 변경 비교에는 중첩 표에 있는 셀의 실제 전후 값과 개체 위치별 채우기 색을 표시한다. 본문이 같은 편집은 구조 비교를 바로 연다. 긴 본문은 달라진 부분을 먼저 보여 주며, 전체 전후 본문을 펼쳐 볼 수 있다. 구역을 나누거나 합쳤을 때 번호만 이동한 구역은 설정 변경으로 표시하지 않는다.

N029의 **변경 확인**에 쪽 테두리의 머리말·꼬리말 포함 여부를 적용 구역과 홀짝 범위별 전후 값으로 표시한다. 저장된 바탕쪽은 문구와 위치, 글자 크기·색·진하게가 바뀌면 각 값을 보여 준다. Chrome에서 로컬 Qwen의 HWP·HWPX 테두리 포함 변경 여섯 건과 바탕쪽 문구 변경 두 건의 표시를 실제 편집 결과와 대조했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R12에서 정렬 기록, 폴더 트리와 임시 첨부 목록, 채팅 결과와 변경 확인, Windows 종료 확인 창을 별도 화면 코드로 분리했다. 실행 조립 코드가 자료 색인의 수명과 업무 문서 복구 순서를 관리한다. Chrome에서 새로 고침 전 폴더 조회를 폐기한 뒤 하위 자료를 선택·해제하고, 채팅 결과의 인용 위치와 되돌리기를 검증했다. 닫기 취소, 손상 복구본 격리 및 저장소 오류 후 재시도도 통과했다. R14에서 이름 없는 한글 제어 문자 때문에 기존 작업 기록을 읽지 못하는 오류를 수정했고, 새 Chrome 화면에서 원본 업무 상태와 정렬 기록을 열었다. 나머지 문서·저장 실행 흐름 이관과 Windows 종료 대화상자의 실제 동작 비교는 남았다.

## 표가 있는 구역의 합치기와 저장

A026에서 뒤 구역의 첫 문단 아래에 따로 놓인 일반 표 한 개를 AI 구역 합치기로 옮긴다. 표의 속성과 셀 내용을 확인하고 앞 구역의 기본 탭을 적용한다. 변경 확인에는 두 문단 사이의 이동과 탭 간격이 표시된다. 보호·병합·캡션이 있거나 여러 쪽에 걸친 표는 자동 적용 전에 거절한다.

N002에서 구역을 합친 뒤 HWP와 HWPX를 서로 변환하면 표의 세로 위치가 3.8픽셀 달라지던 사례를 보정했다. 새 문서에서 만든 표와 저장된 두 형식의 원본을 대상으로 표, 셀, 아래 문단의 배치와 원본 복원을 검사했다. Chrome에서 양방향 변환을 실제로 다운로드하고 다시 열어 표와 셀의 좌표 및 원본 바이트를 대조했다. N029의 변경 확인에서는 합친 구역으로 이동한 표의 원래 위치와 새 위치를 함께 표시한다. [구역 비교](36-native-section-comparison.md) · [AI 구역 합치기](67-agent-section-merge.md)

새 Windows 검수본은 5072 포트에서 시작했다. Chrome의 AI 구역 합치기 14건과 양방향 변환·다운로드·복구 검사 5건을 통과했다. HWP와 HWPX에서 AI로 표가 있는 구역을 합치고 저장해 다시 읽었다. 요청을 한 번 되돌린 뒤 원본과 바이트가 일치했다. 이 표 사례의 독립 한글 비교와 운영 모델 평가는 남았다. [실행 파일](../build/jueony-review-cross-format-table-layout-20261122-r4/Start-Jueony.cmd) · [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

## Google 브라우저 인증과 기관 오프라인 빌드

N024에서 등록된 Google 데스크톱 앱으로 Gemini API를 연결할 수 있다. 실행기에서 `JUEONY_GEMINI_OAUTH_CLIENT_ID`, `JUEONY_GEMINI_OAUTH_CLIENT_SECRET`, `JUEONY_GEMINI_OAUTH_PROJECT`를 제공하면 Gemini 연결 설정에 **Google 브라우저 인증**이 나타난다. Google Cloud 프로젝트에서 Generative Language API를 켜고 앱과 사용자의 권한을 승인해야 한다. 브라우저에서 돌아온 인증은 로컬 주소와 요청 확인값, PKCE로 확인한다. Windows 저장을 선택한 경우 갱신 토큰을 기존 암호화 저장소에 보관한다. 모의 Google 응답으로 취소·거절·만료·재실행 후 갱신·철회와 문서 없는 도구 연결 확인을 검사했다. 실제 등록 프로젝트의 로그인과 모델 호출, 타 제공자의 승인된 브라우저 연동은 남았다. [Google 데스크톱 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app) · [Gemini API OAuth](https://aistudio.google.com/docs/oauth)

N045에서 `JUEONY_BUILD_PROFILE=institution-offline`으로 기관용 정적 자산을 빌드한다. OCR 기본 경로도 번들 내부에 두고, 공용 모델 주소 제안과 Google 브라우저 인증을 숨긴다. 실행기는 빈 기관 허용 목록에서 모든 모델 주소를 거절한다. 배포자가 승인 모델을 연결할 때 `JUEONY_INSTITUTION_ALLOWED_ENDPOINTS`에 HTTPS 주소와 경로 접두사를 지정한다. 이때 확인한 주소와 경로에서만 AI 요청을 보낸다.

Microsoft 서명의 x64 WebView2 고정 런타임 `158.0.4370.33`, 공식 다운로드 약관, 해당 런타임이 내장한 제3자 고지를 검수 폴더에 확보했다. 세 파일의 해시와 정적 파일 305개를 검증했다. 별도 Windows 검수 창에서 같은 버전의 WebView2로 편집기를 띄웠고, 합성 HWPX의 셀 값과 빈 허용 목록의 외부 모델 차단을 확인했다. 화면이 발행한 외부 웹 요청은 0건이었다. 이후 GNU CRT와 LLVM 링커로 일반 Windows 검수용 Tauri 호스트의 로컬 빌드를 복원했다. 기관 서명 설치 패키지와 실제 기관망 검증은 남았다. [WebView2 공식 다운로드와 약관](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) · [고정 런타임 배포](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)

## 로컬 검증과 별도 환경

복원한 Windows 실행 환경에서 같은 엔진·자료로 회귀를 반복한다. 독립 한글 2024와 실물 출력, 실제 운영 모델과 기관망, 기관 서명 설치 패키지는 각각 실제 환경에서 확인한다. 모의 모델과 같은 엔진의 저장 재열기 결과는 해당 항목의 자동 검증 근거로 기록한다.

2026-11-22에 별도 Windows 실행 묶음에서 포함된 Node 24.22.3으로 편집기를 시작했다. 새 구역 검사에서 네이티브 엔진 14건과 Chrome 15건이 통과했다. Chrome은 묶음에 포함된 실행기에서 네 가지 공급자 방식의 모의 응답을 사용했다. 같은 편집기 빌드의 전체 Chrome 검사에서 장문 조회·편집, 인용, 반복 작업과 HWPX 사본도 확인했다. 편집기 2,046건과 실행기 72건이 통과했고, 패치 없는 엔진용 검사 1건이 제외됐다. 기관용 오프라인 빌드는 고정 WebView2에서 HWPX 셀을 읽고 승인 주소가 없는 외부 모델 요청을 차단했다.

N043의 격리된 Windows 개발판에서 실제 운영체제 파일 선택창으로 합성 HWP와 HWPX를 각각 열고 다른 이름으로 저장했다. 두 원본의 SHA-256이 유지됐고 HWP 사본은 원본과 바이트가 일치했다. HWPX 사본은 바이트에 차이가 있었으며 독립 ZIP/XML 본문 확인과 엔진의 보존 항목 34개 대조를 통과했다. 설치본 배포와 기관 계정의 파일 권한 검증은 남았다.

같은 Windows 개발판에서 열어 둔 HWPX를 별도 프로세스로 바꾼 뒤 편집기에서 저장을 눌렀다. 저장이 거절되면서 편집 내용이 열린 문서에 남았고, 다른 이름으로 저장한 사본의 XML에서는 그 편집 내용을 읽을 수 있었다. 외부에서 바꾼 디스크 원본의 SHA-256은 두 저장 시도 이후에도 같았다. 이 개발판은 저장 미완료를 알렸다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

저장 충돌을 확인하면 편집기에서 외부 수정 원인을 알리고 다른 이름으로 저장하거나 원본을 다시 열도록 안내한다. Chrome에서 실제 저장 버튼을 눌러 이 안내가 표시되고 열린 문서와 파일의 각 버전이 모두 보존되는 것을 확인했다. 파일·Agent 실행 전체 검사는 16건을 통과했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

같은 개발판에서 합성 HWPX 사본을 수정한 뒤 복구본을 확인하고 Tauri 프로세스를 강제 종료했다. WebView는 종료 이벤트를 기록했다. 개발판을 다시 실행하자 미저장 글자, 복구본 바이트와 무결성 값이 복원됐고 디스크 사본은 그대로였다. 이전 실행의 되돌리기 이력은 복원되지 않았다.

R12와 N044에서 실제 Windows 창의 Alt+F4를 눌러 종료 확인창을 열었다. 취소하면 수정된 문서가 계속 열려 있었고, **복구본을 저장하고 종료**를 선택한 뒤 재실행하자 미저장 글자가 돌아왔다. 다시 기록한 복구본의 내용은 같았고 디스크 파일의 SHA-256은 유지됐다. 운영체제 전체 장애나 저장 장치 장애는 남았다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R12에서 작업 문서의 열기와 저장을 화면 이벤트 코드에서 분리했다. Chrome에서 같은 원본을 다시 선택해도 새 탭이 생기지 않았고, 외부 수정 충돌 안내와 두 파일 버전의 보존도 다시 확인했다. 파일 선택이나 접근 권한 확인 중 업무가 바뀐 경우에는 선택한 파일이 새 업무에 열리지 않는 것을 별도 검사했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R12와 N043의 최신 Windows 개발판에서 기본 파일 선택창으로 연 HWPX를 편집하고, 별도로 디스크 원본을 바꾼 뒤 저장을 시도했다. 화면에 외부 수정 원인과 다른 이름으로 저장하는 방법이 나타났다. 실제 Windows 저장 선택창으로 다른 이름을 지정했고, 디스크 원본의 해시와 편집 사본의 XML 본문을 각각 대조했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R12에서 채팅 인용의 권한 확인과 위치 이동, PDF·Word·Excel 인용 창을 별도 코드로 분리했다. 로컬 AI가 인용한 PDF 1쪽, Word 본문 3번째 문단, Excel `예산` 시트 `C2`를 채팅에서 열어 실제 인용 위치와 내용을 확인했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R07에서 선택 자료와 백그라운드 색인이 공통 읽기 경로를 사용하도록 정리했다. Chrome에서 선택된 HWPX를 열어 미저장 문장을 작성한 뒤, 검수 모델 요청에 그 문장과 열린 버전 정보가 전달되고 디스크 원본은 바이트 단위로 보존되는 것을 확인했다. 취소된 요청, 다른 업무, 닫힌 탭과 새 파일에 연결된 탭도 별도로 검사했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R10에서 요청 문맥 준비를 화면에서 분리하고 AI와 반복 작업 실행 기록이 업무·채팅 범위를 확인해 추가되고 조회되도록 옮겼다. 기존 저장 형식에서 AI 편집 후 내역과 되돌림 결과를 기록했다. Chrome에서 새 채팅으로 전환한 뒤 편집기를 다시 열어 새 채팅에는 이전 작업이 보이지 않고 정확한 원래 채팅에서만 기록이 나타나는 것을 검증했다. 장문 읽기·편집 권한과 편집 기록의 본문·입력값 가림도 검사했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

R11에서 반복 작업 변수와 대상 선택 화면을 분리하고 AI 명령과 수동 기록을 업무 범위별로 저장하도록 정리했다. Chrome에서 AI가 만든 표 반복 작업을 저장하고 새 값으로 재실행했다. 이름 변경과 삭제가 편집기를 다시 열어도 유지됐고 다른 업무에서는 해당 작업이 보이지 않았다. 기존 v1 본문 반복 작업을 다시 실행해 본문을 확인했다. 합성 저장 실패에서는 다음 업무 상태 저장 전에 원래 기록으로 복구했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

G005·G006·G007·G014에서 업무 생성·전환·이름 변경, 채팅별 메시지와 실행 기록, 폴더 연결 및 화면 분할 높이를 Chrome으로 검증했다. 업무 전환 중 기존 문서의 저장이 실패한 뒤에도 원래 업무와 미저장 문서가 유지됐다. 두 채팅의 메시지와 실행 기록을 확인했고 마우스와 키보드로 조절한 분할 높이가 다시 열었을 때 복원됐다. 채팅 실행에는 로컬 모의 모델을 사용했다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

G008에서 폴더 연결·해제 저장이 실패하면 이후 화면 설정을 저장해도 실패한 변경이 남지 않도록 수정했다. Chrome에 실제 Windows 검수 폴더를 놓아서 얻은 연결을 앱의 폴더 선택 경로에 전달했다. Windows에서 옮긴 폴더와 읽기 권한을 차단한 폴더의 연결을 해제하고 원본 파일 세 개의 해시를 대조했다. 검색 색인 정리에 실패한 뒤에도 재실행에서 해제한 연결이 복원되지 않았고, 검수 폴더의 권한과 원본이 보존됐다. [검증 기록](evidence/checklist-completion-2026-11-21/manifest.json)

PDF·Word 인용과 다구역 쪽 번호를 포함한 최신 묶음은 Chrome 전체 검사, 편집기 2,058건과 실행기 77건을 통과했다. 패치 없는 엔진 전용 검사 1건은 제외됐다. Chrome에서 페이지·콘솔 오류와 외부 요청은 0건이었다.

기존 Jueony의 등록된 운영 연결은 확인 시 0개였다. 공급자별 실제 호출 검증에는 앱의 **AI 연결 설정**에 등록된 승인 계정이 필요하다. Gemini 브라우저 로그인에는 승인된 Google 데스크톱 앱 등록값도 필요하다.

별도 검수 창에서는 Windows의 llama.cpp와 Qwen2.5 0.5B로 OpenAI 호환 모델 목록을 읽고, 짧은 합성 연결 요청에 대한 실제 JSON 응답을 검증했다. 이 모델은 Jueony의 문단 조회 검사에 유효한 도구 호출을 돌려주지 않았다. 처음 실행은 일반 편집 요청의 문맥이 모델의 설정 한도를 넘어 원문 변경 없이 거절했다. 검수용 모델과 파일은 기관용 번들에 포함하지 않았다. [llama.cpp 배포](https://github.com/ggml-org/llama.cpp/releases/tag/b12608) · [Qwen2.5 검수 모델](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/blob/6dd44a1fb35d11b5d1b28902876ce3cc9e882d0e/qwen2.5-0.5b-instruct-q4_k_m.gguf)

Qwen3.5 0.8B는 조회 도구를 호출해 합성 HWPX에서 읽은 사업비를 **12,500천원**으로 답했고 원본 바이트가 일치했다. 마지막 모델 호출은 기존 조회 결과로 답변을 완료하도록 요청하고, 로컬 OpenAI 호환 서버에서는 답변의 JSON 필드를 제한한다. 읽기 전용 수정 뒤에는 선택 자료에 포함한 수정 지시를 실제로 읽어도 문서 바이트가 유지됐다. 이 경우 모델은 질문의 금액을 답하지 못했다. 별도로 허용한 본문 편집에서는 모델이 수정 명령을 제안하지 않아 검토 창은 모의 모델로 검증했다. 담당자 이름이 없는 질문에는 확인할 수 없다고 답했다. 여러 실계정과 다른 자료를 사용한 인용·무답 검증은 남았다. [Qwen3.5 검수 모델](https://huggingface.co/ggml-org/Qwen3.5-0.8B-GGUF/blob/004fd086eccea9f7cf867aa07ba328773beef81d/Qwen3.5-0.8B-Q8_0.gguf) · [로컬 JSON 응답 형식](https://github.com/ggml-org/llama.cpp/tree/b12608/tools/server)

N042에서 문서 5쪽을 A4 가로에 4쪽씩 모아 2장의 Chrome PDF로 만들었다. PDF 용지 크기와 원본 바이트를 대조했다. 같은 Jueony 엔진의 HWP·HWPX 조판 비교도 2건 통과했다. 독립 한글과 인쇄 드라이버 비교는 남았다.

239 검수 빌드가 배포에 사용한 스테이지 사본에서 `customSourceSha256`과 부트 파일을 가져오도록 수정했다. 격리 빌드에서 복사 직후 원본 소스만 바꿨고, 매니페스트의 해시와 배포 부트 파일이 스테이지 사본과 일치했다. [검증 기록](evidence/parallel-implementation-2026-11-22/editor-staged-source-hash-239.json)

239 기본 배포 빌드에서 편집기 회귀 검사 2,272건과 실행기 검사 120건이 통과했다. 패치 없는 엔진 전용 검사 한 건은 제외됐다. Chrome에서 책갈피 쪽 번호 변경 메뉴를 HWP·HWPX로 확인했고, 타입 검사와 모듈 경계 검사에 오류가 없었다. [검증 기록](evidence/parallel-implementation-2026-11-22/default-build-239-regression.json)

241 기본 빌드에서 편집기 검사 2,280건을 통과했다. 책갈피 쪽 번호 삽입, 인라인 표 성장과 축소, 표 나누기·붙이기 승인, 등록 파일의 정확한 셀 조회, Windows의 같은 경로 저장 충돌을 검증했다. 타입 검사와 모듈 경계 진단은 0건이었다. [회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-241-regression.json) · [기능별 진행 현황](jueony-progress.md)

책갈피 이름이 86자일 때 상호참조 삽입·변경 창의 선택 상자가 창 밖으로 늘어나던 문제를 수정했다. Chrome에서 편집기 너비 279 CSS 픽셀과 DPR 1.5를 사용해 HWP·HWPX의 두 대화상자가 창 안에 배치되고, 선택을 취소하거나 입력한 쪽 번호를 올바른 필드에 적용하는 것을 확인했다. [책갈피 창 너비 검증](evidence/parallel-implementation-2026-11-22/bookmark-page-dialog-narrow-241.json)

B004의 파일 메뉴에서 문서 시작 도우미를 열면 빈 HWP나 번들 업무 보고서 HWPX 사본을 별도 탭으로 만들 수 있다. 242 기본 앱에서 미저장 HWP·HWPX를 열고 취소와 탭 변경 뒤 원본·복구본을 대조했다. 두 종류의 새 문서에 별도 저장소 ID가 생겼고, 저장 후 파일 메뉴에서 다시 열어 내용을 확인했다. 최근 파일은 기존 파일 메뉴에서 원본 지문을 확인하며, 같은 파일이 이미 열려 있으면 해당 탭을 다시 사용한다. [문서 시작 도우미 검증](evidence/parallel-implementation-2026-11-22/document-start-assistant-242.json)

N006에서 한 쪽의 아래쪽 일반 중첩 캡션을 표 너비 안의 한 줄로 유지하며 늘리거나 줄일 수 있다. 242 기본 앱과 실제 Qwen으로 HWP·HWPX 네 건의 승인·취소, 되돌리기·다시 실행, 저장·재열기를 확인했다. 두 조판 방식에서 표 셀과 이웃 글줄의 좌표가 일치했다. 폭을 넘어 줄이 바뀌는 편집은 승인 전에 거절했다. [아래쪽 중첩 캡션 검증](evidence/parallel-implementation-2026-11-22/qwen-bottom-nested-caption-resize-242.json)

N044에서 Windows 공유 잠금으로 읽을 수 있는 원본의 교체가 거절되는 상황을 재현했다. 242 기본 앱의 실제 WebView2에서 HWP·HWPX 저장 오류가 앱 안에 표시됐고, 같은 탭의 추가 편집과 새 복구본이 유지됐다. 잠금을 해제한 뒤 같은 파일 연결로 저장·재열기했고, 실패 당시 원본과 별도 파일의 바이트를 대조했다. [Windows 저장 실패와 재시도 검증](evidence/parallel-implementation-2026-11-22/windows-broker-save-lock-recovery-241.json)

같은 Windows 앱의 검수용 프로세스를 종료하고 재실행해 HWP·HWPX의 탭, 미저장 바이트, 수정 상태와 체크포인트를 대조했다. 원본 연결은 프로세스 종료와 함께 만료됐다. 검수 도구로 원본의 파일 ID와 해시를 확인한 뒤 복구 탭에서 Windows 저장 창으로 그 파일을 선택했고, 이후 일반 저장도 그 연결로 성공했다. [Windows 프로세스 재실행 검증](evidence/parallel-implementation-2026-11-22/windows-native-recovery-after-process-restart-242.json)

N043에서 실제 Windows 열기·다른 이름으로 저장 창으로 원본과 동일한 바이트의 대체 파일을 선택했다. 원본과 대체 파일의 Windows 파일 ID가 달라 HWP·HWPX 모두 저장을 차단했다. 별도 폴더의 같은 파일명으로 저장하면 새 연결이 만들어졌고, 저장한 사본을 원래 형식으로 다시 열어 편집 내용을 대조했다. [Windows 파일 선택창 검증](evidence/parallel-implementation-2026-11-22/windows-native-picker-moved-file-242.json)

242 기본 빌드의 두 번째 회귀에서 편집기 2,284건, 실행기 128건, 작업표 12건이 통과했다. 편집기에서는 패치 없는 엔진을 대상으로 한 캡션 경계 검사 한 건을 제외했다. 타입 검사와 11개 모듈의 경계 진단은 0건이었다. [기본 빌드 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-242-r2-regression.json)

N007에서 두 쪽 반복 제목을 유지하며 본문 행 하나를 삭제할 때 모델에 표 요약과 선택 자료 한 건을 보낸다. 실제 Qwen으로 HWP·HWPX의 13행을 삭제했고 두 쪽의 제목과 나머지 행이 저장·재열기 뒤에도 유지됐다. 큰 행을 지워 한 쪽으로 줄어드는 사례는 승인 전에 차단했다. 같은 문서의 일반 삭제는 한 쪽으로 줄어든 결과를 저장할 수 있었다. [두 쪽 제목 표 삭제 검증](evidence/parallel-implementation-2026-11-22/qwen-two-page-title-body-row-delete-242.json)

N037의 금액·숫자 조회는 선택된 파일과 셀의 내용을 수치 형식과 대조한다. HWP·HWPX·XLSX 셀에 금액을 답하라는 문장만 있었을 때 그 문장을 모델에 전달하지 않고 답을 보류했다. 실제 Qwen으로 수치 셀 세 건과 텍스트 값을 그대로 요청한 셀을 인용하고, 작업 중 문서와 자료 원본을 대조했다. [지정 셀 수치 검증](evidence/parallel-implementation-2026-11-22/qwen-named-cell-numeric-context-242.json)

두 쪽 유지와 지정 셀 수치 검증을 포함한 242 기본 빌드에서 편집기 2,287건과 실행기 128건을 통과했다. 캡션 경계를 패치 없는 엔진에서 확인하는 검사 한 건은 제외했다. 타입 검사와 모듈 경계 진단은 0건이었다. [최신 242 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-242-r3-regression.json)

B093에서 상호참조 변경 창의 `책갈피의 현재 쪽 번호 가져오기`를 누르면 책갈피가 있는 쪽 번호를 입력값으로 가져온다. HWP·HWPX에서 기존 표시 27을 실제 쪽 번호 1로 바꾸고, 취소·되돌리기·다시 실행과 저장·재열기를 확인했다. 수동으로 입력한 번호를 적용하는 경로와 작은 창의 대화상자도 검증했다. [책갈피 현재 쪽 번호 검증](evidence/parallel-implementation-2026-11-22/bookmark-current-page-refresh-242.json)

N042에서 각 구역의 용지 규격을 반영해 HWP·HWPX의 A4 세로, A4 가로, 180.3×241.7mm 용지를 한 쪽씩 Chrome PDF로 출력했다. PDF의 쪽 크기와 오른쪽·아래쪽 표식, 한글·영문, 원본 바이트를 대조했다. 두 형식의 렌더링 세 쪽은 픽셀 단위로 일치했다. 독립 한글 PDF와 실물 인쇄 비교가 남았다. [혼합 용지 PDF 검증](evidence/parallel-implementation-2026-11-22/chrome-mixed-paper-sizes-print-242.json)

N005에서 한 쪽에 일반 표가 두 개 있는 HWPX의 둘째 표 지정 셀을 실제 Qwen과 Chrome으로 나눴다. 모델에는 지정한 셀 주소와 선택한 자료만 전달했다. 같은 사례의 모델 입력이 45,327토큰에서 204토큰으로 줄었다. 첫째 표와 기존 원본, 검토 취소, 되돌리기·다시 실행과 저장·재열기를 확인했다. 보호된 대상은 모델 호출 전에 거절했다. [두 HWPX 표의 지정 셀 검증](evidence/parallel-implementation-2026-11-22/qwen-explicit-cell-subdivision-paired-hwpx-242.json)

N006에서 243 엔진으로 캡션 없는 중첩 표 아래에 한 줄을 추가했다. Chrome의 문맥 메뉴와 실제 Qwen에서 HWP·HWPX의 주변 글줄과 다른 캡션, 되돌리기·다시 실행과 저장·재열기를 대조했다. 보호·기존 캡션·실제 겹침을 거절했고, 승인 대기 중 문서가 바뀌었을 때 그 변경을 보존했다. [중첩 캡션 추가 검증](evidence/parallel-implementation-2026-11-22/qwen-new-nested-bottom-caption-243.json)

N039에서 문서 마지막 일반 본문 문단 끝에 선택 없이 붙인 세 줄을 기록한다. 실제 Qwen에 입력값 대신 자리표식을 보냈고, HWP·HWPX에서 새로고침 후 재생과 실행 취소·다시 실행, 저장·재열기를 확인했다. 같은 문단 안의 선택을 Ctrl+V로 바꾸는 일반 편집도 한 번의 실행 취소로 원래 글자를 복원한다. 두 형식에서 붙여넣기 도중 오류를 일으켜 원본과 선택을 유지하는지 확인했다. [세 줄 기록과 선택 붙여넣기 검증](evidence/parallel-implementation-2026-11-22/three-line-recording-and-selected-paste-undo-243.json)

N034에서 미저장 HWP·HWPX 참고 문서의 인용이 기존 탭의 정확한 셀 위치로 이동하도록 수정했다. 원본이 이미 편집됐거나 인용 확인 중 바뀌면 탭과 커서를 유지했다. Chrome에서 고정된 모델 응답으로 열린 판본과 편집 경합, 늦게 도착한 저장본 인용을 검증했다. [열린 원본 인용 검증](evidence/parallel-implementation-2026-11-22/open-reference-citation-revision-and-cursor-243.json)

N014에서 네 행을 세로 병합한 셀의 글상자 선택을 복원한다. Chrome에서 HWP·HWPX 좌우 배치 네 건을 탭 전환과 새 프로세스로 확인했다. 독립 열이나 셀이 빠지거나 전경 개체에 가려진 경우 등을 포함해 열두 건을 거절했다. 최초 저장 뒤 연결 파일의 바이트는 유지됐다. [네 행 병합 글상자 검증](evidence/parallel-implementation-2026-11-22/four-row-vertical-cell-textbox-243.json)

N044의 실제 Windows WebView2에서 강제 종료 뒤 복원된 HWP·HWPX의 저장 창을 취소해 미저장 편집과 체크포인트를 대조했다. 새 위치에 사본을 저장했으며, 같은 탭의 재저장과 원래 형식의 재열기 뒤 파일 ID와 원본 바이트를 확인했다. [복구 탭 저장 창 검증](evidence/parallel-implementation-2026-11-22/windows-recovered-native-save-as-cancel-242.json)

243 r2에서 편집기 2,292건과 실행기 132건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 편집기에서는 패치 없는 엔진 전용 검사 한 건을 제외했다. [243 r2 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-243-r2-regression.json)

B004에서 시작 도우미로 현재 업무의 최근 HWP·HWPX 한 건을 열 수 있다. 등록 지문과 실제로 읽은 바이트가 같으면 별도 탭을 열고, 이미 열렸거나 목록 표시 뒤 바뀐 파일은 거절한다. 243 엔진의 격리 Windows WebView2에서 두 형식의 실제 파일과 기존 미저장 탭을 확인했다. [시작 도우미 최근 문서 검증](evidence/parallel-implementation-2026-11-22/document-start-assistant-native-recent-243.json)

N040의 세 문단 머리말·홀수 꼬리말을 공식 244의 실제 Qwen과 Chrome으로 검증했다. HWP·HWPX 모두 세 번째 문단까지 표시를 채우고 서식·짝수 꼬리말·본문과 원본 바이트를 확인했다. 필드, 서식 경계를 가로지르는 표시, 네 문단 원본은 모델 호출 전에 거절했다. [기관 양식 세 문단 검증](evidence/parallel-implementation-2026-11-22/qwen-institution-three-paragraph-stories-244.json)

N021에서 일반 셀 글상자의 Shift+Home·Shift+End를 현재 물리 줄에 맞췄다. 244 Chrome에서 HWP·HWPX의 선택 기준점과 반복 입력, 잘린 줄 차단을 포함한 20건을 확인했다. 동일한 243 대조에서는 정해진 줄에 4건만 맞았다. [글상자 줄 선택 검증](evidence/parallel-implementation-2026-11-22/wrapped-cell-textbox-shift-home-end-244.json)

N033은 문장형 적용기간과 ‘날짜를 기준으로’ 뒤의 사업명을 인식한다. 244의 문자열·BM25에서 HWP·HWPX의 정확한 셀 인용 32건과 무답 12건을 확인했다. 실제 Qwen의 현행·과거 여덟 건에는 요청한 별첨만 전달했고 원본을 유지했다. [날짜와 사업명 검색 검증](evidence/parallel-implementation-2026-11-22/korean-effective-date-and-project-244.json)

N015에서 14행×2열 표가 세 쪽에 나뉜 HWP·HWPX의 선택을 Chrome 재실행 뒤 복원했다. 앞 두 쪽이 같아도 마지막 쪽 셀의 값·채우기·보호가 바뀌거나 이전 지문을 쓰면 자리를 옮기지 않았다. 성공과 거절의 파일 바이트를 대조했다. [세 쪽 표 선택 검증](evidence/parallel-implementation-2026-11-22/three-page-row-split-table-selection-244.json)

B093에서 자연스럽게 이어지는 두 구역의 전체 쪽 번호를 상호참조에 가져온다. 244 r2의 HWP·HWPX에서 1·2·3쪽 갱신과 취소, 한 번 되돌리기·다시 실행, 저장·재열기를 확인했다. 번호 시작이나 표시가 달라지는 경우와 기존 한 구역의 삽입·변경도 대조했다. 되돌리면 원래 바이트를 복원하며 편집됨 표시는 유지된다. [두 구역 책갈피 쪽 번호 검증](evidence/parallel-implementation-2026-11-22/bookmark-current-page-two-sections-244.json)

244 r2에서 편집기 2,298건과 실행기 132건이 통과했다. 타입 및 모듈 경계 진단은 0건이다. 편집기에서는 패치 없는 엔진 전용 검사 한 건을 제외했다. [244 r2 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-244-r2-regression.json)

N012는 245 엔진에서 본문 각주의 클릭·드래그 위치를 해당 글자의 실제 경계로 계산한다. HWP·HWPX의 단일 문단과 두 번째 문단에서 이모지 범위를 확인했다. 드래그로 다른 각주로 넘어가거나 재조판 전 좌표를 사용하는 경우는 거절했다. 기존 단일 문단 저장 스타일의 되돌리기와 저장·재열기도 통과했다. [각주 글자 경계 검증](evidence/parallel-implementation-2026-11-22/body-footnote-unicode-caret-245.json)

N037은 열린 판본과 파일명·셀 주소를 명시한 읽기 전용 로컬 조회에서 미저장 HWP·HWPX의 수치 셀 하나를 인용한다. 실제 Qwen과 Chrome으로 기존 탭의 인용 위치, 판본 변경, 잘못된 요청과 원격 연결의 거절을 확인했다. [열린 판본 수치 인용 검증](evidence/parallel-implementation-2026-11-22/qwen-explicit-open-reference-cell-245.json)

N039에서 이어진 두 일반 문단의 선택을 붙여넣기로 치환한 뒤 한 번 되돌리면 문단 경계와 원래 바이트가 복원된다. 245 Chrome에서 HWP·HWPX의 정·역방향, 주변 서식, 저장·재열기와 오류 시 기존 선택을 확인했다. [두 문단 선택 붙여넣기 검증](evidence/parallel-implementation-2026-11-22/adjacent-body-selection-paste-undo-245.json)

N018·N044는 다른 이름 저장이 끝난 탭의 새 이름과 저장 바이트를 봉인한다. 공식 245 r2 Chrome과 격리 Windows WebView2에서 HWP·HWPX를 재실행해 같은 탭과 새 이름을 복원했다. 같은 프로세스의 실행 취소·다시 실행은 유지되고 새 프로세스에서는 비워진다. [다른 이름 저장 직후 복구 검증](evidence/parallel-implementation-2026-11-22/save-as-restart-checkpoint-245.json)

B004·N023은 창 폭이 좁을 때 상태 표시를 다음 줄에 배치해 문서 탭에 클릭할 공간을 확보한다. 245 r2 기반 격리 빌드에서 280·330·420·850 CSS 픽셀과 HWP·HWPX를 조합한 32건을 확인했다. 280·330픽셀에서는 탭을 양방향으로 이동하면서 미저장 편집과 원본을 유지했고, 420·850픽셀에서는 기존 배치와 클릭 좌표가 유지됐다. [좁은 창의 문서 탭 검증](evidence/parallel-implementation-2026-11-22/document-start-assistant-narrow-tabs-245.json)

N012의 두 문단 본문 각주에서는 둘째 문단의 지정 글자에 문서가 가진 저장 스타일을 적용할 수 있다. 격리 HWP·HWPX에서 첫 문단과 인접 각주를 보존하면서 수동 적용, 실제 Qwen 승인·취소, 저장 재열기와 원복을 확인했다. 승인 대기 중 별도 편집을 하면 스타일 적용을 거절했고 그 편집은 유지했다. [두 번째 각주 문단의 스타일 검증](evidence/parallel-implementation-2026-11-22/body-footnote-second-paragraph-style-246.json)

N038은 한 쪽에 있는 한 단계 중첩 표의 아래 한 줄 캡션 변경을 반복 작업으로 기록한다. 245 기반 격리 앱에서 실제 Qwen으로 캡션을 늘리거나 줄인 뒤, 다른 HWP·HWPX 문서의 같은 원문·서식·배치를 가진 표를 직접 선택해 모델 재호출 없이 적용했다. 승인·취소와 실행 취소·다시 실행, 저장 뒤 재열기를 확인했다. [중첩 표 캡션 반복 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-bottom-caption-repeat-245.json)

N043은 Windows에서 열린 파일의 하드링크를 고르면 기존 미저장 탭을 다시 활성화한다. 245 r2와 격리 후보를 실제 파일 열기 창에서 대조했다. 파일 내용이 같고 Win32 파일 ID가 다른 사본은 별도 탭으로 열렸고, 모든 검수 파일의 원본 바이트는 유지됐다. [Windows 하드링크 열기 검증](evidence/parallel-implementation-2026-11-22/windows-native-open-hardlink-245-r2.json)

공식 246은 편집기 2,302건과 실행기 134건을 통과했다. 패치 없는 엔진을 위한 편집기 검사는 1건 건너뛰었다. 타입 진단과 모듈 경계 위반은 0건이었다. 좁은 탭과 구조 승인, 둘째 각주 문단의 수동·Qwen 적용, 캡션 반복의 늘리기·줄이기, Windows 하드링크도 같은 빌드에서 다시 확인했다. [246 통합 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-246-regression.json) · [Windows 하드링크 공식 검증](evidence/parallel-implementation-2026-11-22/windows-native-open-hardlink-246.json)

공식 246의 실제 Windows에서 하드링크로 미저장 탭을 다시 연 뒤, 원본 경로를 바이트가 같은 새 파일로 교체했다. N043·N044의 HWP·HWPX 두 경우 모두 일반 저장과 같은 경로의 다른 이름 저장이 거절됐고 미저장 수정과 교체 파일이 유지됐다. 별도 경로에 저장한 사본은 같은 엔진으로 다시 열어 편집 내용을 확인했다. [Windows 원본 교체 후 저장 검증](evidence/parallel-implementation-2026-11-22/windows-native-hardlink-replacement-save-246.json)

G125는 용지 오른쪽에 일부 걸친 중첩 표 캡션을 찾아 확인된 첫 글자로 이동한다. 공식 246 r2의 Chrome에서 HWP·HWPX 각각 용지 안, 일부 걸침, 용지 밖을 대조했다. 이동 후 원본 파일과 편집 리비전은 유지됐으며 HWP 복구 데이터는 캐럿 위치만 바뀌었다. 쪽 배치만 요청하면 공식 246 r3의 Qwen은 본문 문단 없이 검사 도구를 사용해 두 형식의 쪽 번호와 검사 문구를 답했다. [중첩 캡션의 쪽 검사와 Qwen 검증](evidence/parallel-implementation-2026-11-22/nested-caption-paper-layout-chrome-246.json)

공식 246 r3 편집기 검사 2,305건과 같은 엔진을 사용한 실행기 검사 134건을 통과했다. 타입 진단과 모듈 경계 위반은 0건이었다. [246 r3 통합 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-246-r3-regression.json)

N005는 한 쪽에 일반 HWP5 표가 두 개 있을 때 둘째 표의 지정 셀을 분할한다. 격리 246과 실제 Qwen으로 승인·취소, 실행 취소·다시 실행, 저장·재열기를 확인했다. 첫째 표나 뒤 본문의 배치가 달라지는 요청은 적용 전에 거절했다. [HWP 둘째 표의 셀 분할 검증](evidence/parallel-implementation-2026-11-22/qwen-explicit-cell-subdivision-paired-hwp-246.json)

N016은 같은 쪽의 인접 본문 미주 두 개에서 각 미주의 커서와 문단 간 선택을 복원한다. 격리 엔진에서 HWP·HWPX 네이티브 복원 12건과 Chrome 프로세스 재시작 4건을 확인했다. 이웃 미주의 원문·서식이나 범위가 달라지면 복원을 거절했다. [인접 본문 미주 복원 검증](evidence/parallel-implementation-2026-11-22/adjacent-root-endnote-selection-247.json)

N043은 공식 246 Windows에서 열린 문서의 상위 폴더를 옮긴 뒤에도 다른 문서를 열고 기존 탭의 미저장 편집을 유지했다. 옛 폴더 경로가 일반 파일로 바뀐 경우도 두 형식에서 확인했다. 사라진 경로로 저장을 시도했을 때 파일 쓰기는 0건이었다. [상위 폴더 이동 후 파일 열기 검증](evidence/parallel-implementation-2026-11-22/windows-native-open-stale-parent-246.json)

N036은 임시 첨부의 비동기 등록을 기다리도록 평가 도구를 고쳐 246 엔진에서 합성 22문항과 검증 계약 69건을 다시 실행했다. 정답 출처 1위는 BM25 18/18, 다국어 E5 11/18, 결합 검색 17/18이었다. 무답 4건에서 E5의 오탐은 4건, BM25와 결합 검색의 오탐은 각각 0건이었다. [오프라인 검색 재검증](evidence/parallel-implementation-2026-11-22/retrieval-embedding-246-recheck.json)

N033은 같은 제목과 시행일의 판본이 다른 별첨을 제시하면 적용할 판본을 하나 고르도록 안내한다. 격리 Chrome의 HWP·HWPX에서 문자열 검색과 BM25의 충돌 8건은 모델 요청 없이 처리했다. 비교, 같은 내용의 사본, 단일 최신판, 과거 기준일 20건의 출처와 원문 위치가 유지됐다. 최신판 하나를 고른 두 형식에서는 실제 Qwen의 금액과 셀 출처를 대조했다. [같은 시행일의 판본 검색 검증](evidence/parallel-implementation-2026-11-22/retrieval-equal-effective-edition-247.json)

공식 247 편집기 검사 2,306건과 실행기 검사 135건을 통과했다. 같은 빌드에서 HWP 둘째 표 분할의 실제 Qwen과 안전 거절, 인접 본문 미주의 Chrome 재시작 4건, 시행일 충돌 조회 28건을 재검증했다. 실제 Windows의 HWPX 대표 검증에서도 상위 폴더 이동 뒤 다른 문서를 열고 사라진 원본 경로의 저장을 차단했다. 타입 진단과 모듈 경계 위반은 0건이었다. [247 통합 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-247-regression.json) · [Windows 폴더 이동 247 재검증](evidence/parallel-implementation-2026-11-22/windows-native-open-stale-parent-247.json)

N039은 한 쪽에서 제어가 없는 일반 본문 세 문단을 선택해 붙인 뒤 한 번에 실행을 취소한다. 격리 247 Chrome의 HWP·HWPX에서 정·역방향 선택, 원래 문단 경계와 서식, 다시 실행과 저장·재열기를 확인했다. 붙여넣기 도중 문단을 나누지 못하면 원본과 선택을 복원했다. 가운데 표가 있는 선택은 기존 경로로 실행했다. [세 문단 선택 붙여넣기 검증](evidence/parallel-implementation-2026-11-22/three-paragraph-selection-paste-undo-247.json)

N043·N044는 공식 247의 같은 프로세스에 있는 두 실제 Windows 창에서 동일한 HWP·HWPX 파일을 열고 각각 편집했다. 먼저 저장한 창의 파일만 갱신됐다. 두 번째 창의 일반 저장은 원본 지문이 달라 중단됐고 미저장 내용이 유지됐다. 별도 검증에서도 해당 창의 오래된 파일 연결을 사용한 쓰기를 네이티브 저장 브로커가 거절했다. [두 Windows 창의 저장 충돌 검증](evidence/parallel-implementation-2026-11-22/windows-native-two-window-save-conflict-247.json)

N038은 공식 247 r2에서 중첩 표의 위쪽 한 줄 캡션도 반복 작업으로 기록한다. 실제 Qwen으로 HWP·HWPX의 캡션을 늘리거나 줄인 뒤 같은 원문·서식·저장 간격을 가진 다른 표에 적용했다. 다시 모델을 부르지 않고 승인·취소와 원복·저장 재열기를 확인했다. [위쪽 캡션 반복 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-top-caption-repeat-247-r2.json)

N012의 격리 후보는 두 문단 본문 각주의 첫 문단에서 자동 번호와 앞 공백을 건드리지 않고 지정 글자에 저장 스타일을 적용했다. HWP·HWPX의 수동 편집과 실제 Qwen에서 둘째 문단과 인접 각주 보존, 승인·취소, 재열기와 승인 경합을 확인했다. [첫 각주 문단 스타일 검증](evidence/parallel-implementation-2026-11-22/body-footnote-first-paragraph-style-248.json)

공식 247 r2의 세 문단 붙여넣기 검증 14건과 위쪽 캡션 반복 검증 4건을 통과했다. 처음 전체 검사에서는 빌드 중에 삽입 메뉴 검사 한 건이 실패했다. 생성이 끝난 뒤 편집기 2,308건과 같은 실행기의 135건을 확인했고, 타입 진단과 모듈 경계 위반은 0건이었다. [247 r2 회귀 기록](evidence/parallel-implementation-2026-11-22/default-build-247-r2-regression.json)

N043·N044의 별도 검증에서는 공식 247의 두 Windows 창이 같은 파일을 향해 서로 다른 쓰기 요청을 보내게 했다. 두 요청을 보낸 뒤 첫 응답이 왔으며, HWP와 HWPX에서 한 요청만 저장되고 다른 요청은 파일 변경을 감지해 거절됐다. 원래 경로를 다시 열어 저장한 내용과 해시를 대조했고 두 창의 편집 버퍼는 유지됐다. [겹친 네이티브 쓰기 요청 검증](evidence/parallel-implementation-2026-11-22/windows-native-overlapping-write-cas-247.json)

공식 247의 실제 Windows에서 HWP와 HWPX를 연 뒤 편집 중에 원본을 읽기 전용으로 바꿨다. 일반 저장을 거절해 원본과 미저장 수정이 유지됐다. 원본이 계속 읽기 전용인 상태에서 별도 경로의 사본을 저장하고 같은 형식으로 재열기했다. 검증 뒤 원본의 파일 속성을 복원했다. [읽기 전용 원본을 편집할 때의 저장 검증](evidence/parallel-implementation-2026-11-22/windows-native-readonly-attribute-save-247.json)

N039는 한 쪽·한 구역에서 제어가 없는 연속 본문 문단을 붙여넣기 전에 문서의 실제 문단 수와 선택 양끝 위치를 검사한다. 공식 248 Chrome의 HWP·HWPX에서 4문단과 8문단을 양방향으로 선택해 붙인 뒤 한 번에 원래 문단과 서식으로 돌아왔다. 다시 실행, 저장·재열기, 문단 분할 실패 때의 원문·캐럿 복원과 가운데 표의 기존 동작도 포함해 실제 클립보드 14건을 확인했다. [연속 본문 문단 붙여넣기 검증](evidence/parallel-implementation-2026-11-22/contiguous-body-selection-paste-undo-248.json)

N038은 위·아래 한 줄 일반 한글 캡션의 같은 길이 교체를 검증한 뒤 승인받는다. 공식 248에서 실제 Qwen으로 HWP·HWPX 각각 두 위치의 ‘검토 → 완료’를 확인했다. 다른 문서의 원문과 저장 서식이 일치하는 표에 모델 재호출 없이 반복했고, 승인 전 원본과 취소·원복·저장 재열기를 대조했다. 최초 한 건은 로컬 모델 응답 시한을 넘었고 다른 모델 검증이 끝난 뒤 통과했다. [일반 한글 캡션 반복 검증](evidence/parallel-implementation-2026-11-22/qwen-plain-nested-caption-repeat-248.json)

N012는 공식 248의 HWP·HWPX에서 첫째 각주 문단과 기존 각주의 수동 편집 여섯 건을 검증했다. 첫 문단의 자동 번호와 앞 공백을 보존하면서 선택한 글자만 바꿨다. 첫 모델 응답은 제한 시간 안에 화면에 도달하지 못했다. 단독 재실행에서 실제 Qwen 응답 일곱 건과 승인·취소, 경합 시 다른 편집의 바이트 보존, 원복과 저장 재열기를 확인했다. [첫 각주 문단 검증](evidence/parallel-implementation-2026-11-22/body-footnote-first-paragraph-style-248.json)

공식 248의 편집기 검사 2,311건과 실행기 검사 136건을 통과했다. 패치 없는 엔진에서 확인하는 검사 한 건을 제외했다. Edge 실행이 중단된 세 검사는 Chrome에서 각각 확인했고, 이후 전체 편집기 검사도 Chrome에서 다시 실행했다. 타입 오류와 모듈 경계 진단은 0건이었다. [248 통합 회귀 검증](evidence/parallel-implementation-2026-11-22/default-build-248-regression.json)

R03·R12에서는 독립 문서 창이 복구 뒤 준비 완료 처리에 실패하면 사용 중인 데이터의 쓰기 잠금을 유지하고 화면 조작을 차단한다. 저장소를 열기 전에 실패했다면 다른 창에서 다시 시도할 수 있다. 공식 248 r2를 격리 Chrome에서 실행해 실제 저장소와 쓰기 잠금으로 두 실패 시점을 확인했고, 미저장 HWPX와 원본 파일 연결을 복원했다. Windows에 전달되는 준비 완료 실패는 검증기에서 주입했다. [독립 문서 창 소유권 검증](evidence/parallel-implementation-2026-11-22/workbench-window-startup-ownership-248.json)

공식 248 r2의 편집기 검사 2,311건과 실행기 검사 136건을 통과했다. 타입 진단과 642개 파일의 모듈 경계 위반은 0건이었다. 패치 없는 엔진 전용 편집기 검사 한 건을 제외했다. [248 r2 통합 회귀 검증](evidence/parallel-implementation-2026-11-22/default-build-248-r2-regression.json)

N045 기관 오프라인 번들에서 파일 304개와 WebView2 158.0.4370.33의 배포 파일·약관·고지 해시를 대조했다. Windows에서 고정 WebView2 실행 경로를 확인하고 합성 HWPX를 열었다. 빈 허용 목록에서 외부 모델과 OAuth가 차단됐다. Chrome은 같은 번들의 로컬 글꼴로 HWP·HWPX 각각 두 쪽을 렌더링했다. 두 실행의 외부 웹 요청은 0건이었고 합성 원본 바이트가 유지됐다. [248 r2 기관 오프라인 검증](evidence/parallel-implementation-2026-11-22/institution-offline-assets-248-r2.json)

N039는 같은 쪽의 인접 일반 본문 두 문단에 걸쳐 두 줄을 붙인 매크로를 기록한다. 공식 249의 Chrome에서 HWP·HWPX 각각 실제 키 입력, 기록 재생, 한 번 되돌리기·다시 실행과 저장 재열기를 확인했다. 실제 Qwen에는 고정 주소, 범위와 입력값의 자리표식만 전달했고, 변조된 요청은 모델에 전송하기 전에 거절했다. 같은 서식 ID여도 실제 서식 정의가 다르거나 사본의 저장 결과가 다르면 기록 재생이 거절된다. [두 문단 붙여넣기 매크로 검증](evidence/parallel-implementation-2026-11-22/adjacent-body-selection-macro-qwen-249.json)

N040은 공식 249에서 실제 쪽의 표시 범위를 확인해 네 문단짜리 머리말·홀수 꼬리말을 채운다. HWP·HWPX의 실제 Chrome과 Qwen으로 사본을 저장하고 다시 열어 혼합 서식, 본문과 짝수 쪽 꼬리말이 유지됨을 확인했다. Qwen에는 초안 항목과 작성 메모만 전달했다. 표시 영역이 좁은 원본과 입력 뒤 글자가 잘리는 사본, 숨은 필드가 있는 양식은 모델 호출 없이 거절했다. [네 문단 기관 양식 검증](evidence/parallel-implementation-2026-11-22/qwen-institution-four-paragraph-stories-249.json)

공식 249의 편집기 검사 2,313건과 실행기 검사 137건을 통과했다. 타입 진단과 643개 파일의 모듈 경계 위반은 0건이었다. 패치 없는 엔진 전용 편집기 검사 한 건을 제외했다. [249 통합 회귀 검증](evidence/parallel-implementation-2026-11-22/default-build-249-regression.json)

N007은 두 쪽 반복 제목 표의 일반 본문행에 가로 병합 한 개가 있어도 실제 열 범위를 확인하면 삭제를 검토한다. 공식 249 r2의 Chrome과 실제 Qwen에서 HWP·HWPX의 전체 첫 본문행과 둘째 쪽 첫 본문행을 비교했다. 승인·취소와 되돌리기·재열기 뒤 두 쪽의 반복 제목과 남은 셀이 유지됐다. 보호 셀과 제목 경계를 가로지르는 병합은 모델 호출 전에 거절했다. [가로 병합 본문행 삭제 검증](evidence/parallel-implementation-2026-11-22/qwen-horizontal-merged-body-row-249.json)

공식 249 r2의 편집기 검사 2,321건과 실행기 검사 138건을 통과했다. 타입 진단과 643개 파일의 모듈 경계 위반은 0건이었다. 패치 없는 엔진 전용 편집기 검사 한 건을 제외했다. [249 r2 통합 회귀 검증](evidence/parallel-implementation-2026-11-22/default-build-249-r2-regression.json)

N006에서는 검증한 중첩 표 위쪽에 한 줄 캡션을 붙인다. 공식 251의 Chrome에서 HWP·HWPX 문맥 메뉴와 실제 Qwen으로 승인·취소, 되돌리기·다시 실행과 저장 재열기를 확인했다. 대상 표는 캡션 높이와 저장 간격만큼 내려갔고 부모 셀, 본문과 형제 개체의 위치는 유지됐다. 이동한 표 또는 캡션이 부모 셀을 넘거나 주변 개체와 겹치는 요청은 원본을 보존했다. 기존 아래쪽 캡션도 대조했다. [중첩 표 위쪽 캡션 추가 검증](evidence/parallel-implementation-2026-11-22/qwen-nested-top-caption-attachment-251.json)

N005는 한 쪽의 평면 표가 세 개일 때 셋째 표의 지정 셀을 2행 × 3열로 분할한다. 공식 251의 Chrome과 실제 Qwen으로 HWP·HWPX의 앞선 두 표 셀·서식과 주변 본문 배치를 대조했다. 보호 셀과 복수 참고 자료는 모델 호출 전에 거절했다. 배치가 바뀌는 제안과 통제 응답에서 다른 표를 지정한 제안은 승인 전에 거절했다. [마지막 표 셀 분할 검증](evidence/parallel-implementation-2026-11-22/qwen-trailing-root-subdivision-251.json)

N012는 공식 251의 Chrome에서 HWPX 표 셀 미주의 `😀표`에 저장 글자 스타일을 적용했다. 정방향과 역방향 선택, 되돌리기·다시 실행과 별도 파일 저장·재열기에서 선택과 스타일 정의 연결을 대조했다. 자동 번호, 본문과 형제 미주는 유지됐다. 같은 HWP에서는 편집 후 줄이 4px 이동해 적용을 차단했고 원본과 선택을 보존했다. [표 셀 미주 저장 스타일 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-stored-character-style-251.json)

공식 251 r2의 HWPX에서는 사용자가 명시한 셀 미주와 저장 글자 스타일 한 건을 실제 Qwen에 연결했다. 승인 전 원본을 보존하고 취소, 다른 셀을 가리키는 응답, 대기 중 문서 변경을 차단했다. 승인 뒤 자동 번호와 주변 내용, 사본 저장·재열기와 한 번 되돌리기를 확인했다. 실제 Qwen 네 호출에는 본문·참고자료·이력을 보내지 않았으며 HWP 및 잘못된 HWPX 요청 8건은 호출 전에 거절했다. [표 셀 미주 Qwen 검증](evidence/parallel-implementation-2026-11-22/table-cell-endnote-stored-character-style-251.json)

N013은 공식 251 r3의 HWP·HWPX에서 번호키 배정을 저장하고 Chrome을 다시 열었다. 스타일 목록이 다른 문서와 같은 이름으로 내용이 바뀐 기관 프로필에서는 기존 `Ctrl+2`가 본문과 복구 바이트를 그대로 유지했다. 새 프로필을 현재 문서에 적용한 뒤 `Ctrl+2`로 새 스타일을 적용했고 저장·재열기 결과와 본문을 대조했다. [기관 프로필 교체 후 번호키 검증](evidence/parallel-implementation-2026-11-22/style-shortcut-profile-replacement-251-r3.json)

N005는 공식 251 r3의 HWP·HWPX에서 두 쪽 표의 둘째 쪽에 온전히 들어가는 일반 셀을 실제 Qwen으로 분할했다. 원본 셀 주소와 분할 크기를 따로 전달했고 12개 검증에서 취소와 승인, 두 쪽의 표·이웃 글줄·주변 본문 보존 및 저장·재열기를 확인했다. 보호된 셀과 쪽 경계에 걸친 셀은 이 모델 경로에서 제외했다. 기존 한 쪽 및 셋째 표의 전송 바이트도 대조했다. [두 쪽 표 분할 검증](evidence/parallel-implementation-2026-11-22/qwen-two-page-contained-cell-subdivision-251.json)

공식 251 r3는 편집기 2,355건과 실행기 143건을 통과했다. 미주 원문 확인 대기는 명시적인 미주 요청에만 적용해 일반 Agent의 취소 시점을 복원했고, 새 작업을 포함한 전송 규격을 대조했다. 타입과 모듈 경계 진단은 0건이며 패치가 없는 엔진용 검사 한 건은 실행 조건에 맞춰 건너뛰었다. [251 r3 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-251-r3-regression.json)

격리 252에서는 같은 쪽의 중첩 표 위쪽 캡션을 문맥 메뉴에서 삭제했다. HWP·HWPX에서 대상 표만 17.1px 올라갔고, 취소, 되돌리기·다시 실행 및 저장·재열기를 확인했다. 보호된 표, 확인 도중 다른 소유자로 이동한 표, 올라간 표가 도형과 겹치는 경우는 두 형식에서 거절했고 원본과 이력을 유지했다. [중첩 표 위쪽 캡션 삭제 검증](evidence/parallel-implementation-2026-11-22/nested-top-caption-removal-251.json)

N013에서 빈 HWPX를 저장해 미리보기 사본을 만들면 날짜 값은 그대로여도 날짜 기록의 지문이 달라질 수 있다. 공식 252는 사본의 저장 날짜와 경고를 확인한 뒤 사본의 지문으로 적용 가능성을 검사하고, 열린 문서에는 처음 미리 본 지문을 계속 확인한다. Chrome의 HWP·HWPX 네 건에서 날짜가 없는 경우만 확인을 요구했고, 취소와 승인 후 저장·재열기에서 날짜와 스타일을 대조했다. [스타일마당 저장 날짜 검증](evidence/parallel-implementation-2026-11-22/style-gallery-stored-date-roundtrip-252.json)

N006의 위쪽 캡션 삭제는 공식 252에서 문맥 메뉴와 실제 Qwen으로 각각 검증했다. HWP·HWPX의 승인·취소와 되돌리기·다시 실행, 저장·재열기를 대조했다. 실제 모델 호출 네 건에는 캡션 문구와 표 주소 대신 고정 표식을 보냈다. 다른 표를 요청한 경우와 모델 응답을 바꾼 대조에서는 원본을 유지했다. [공식 252 캡션 삭제 검증](evidence/parallel-implementation-2026-11-22/nested-top-caption-removal-251.json)

공식 252는 편집기 2,359건과 실행기 145건을 통과했다. 캡션 삭제와 스타일마당 날짜 확인을 함께 검증했고 타입과 모듈 경계 진단은 0건이었다. 패치가 없는 엔진용 검사 한 건은 실행 조건에 맞춰 건너뛰었다. [252 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-252-regression.json)

N012에서 기존 HWP 셀 미주의 줄이 편집 후 4px 이동하는 문제를 추적했다. 격리 253은 같은 쪽의 셀 미주에 글자 색을 적용할 때 확인된 원래 간격을 유지했다. Chrome의 HWP·HWPX 정·역방향 메뉴 적용과 되돌리기·다시 실행, 독립 파일 저장·재열기 네 건이 통과했다. 본문을 따로 편집해도 기존 조판과 저장 바이트가 같았으며, 본문 조판까지 달라지던 앞선 변경안은 제외했다. [HWP 셀 미주 조판 검증](evidence/parallel-implementation-2026-11-22/hwp-table-cell-endnote-style-paint-253.json)

N005는 두 쪽 경계를 가르는 한 문단 셀의 표시 줄이 명시 줄바꿈과 일치할 때 가로 1행 × 3열 분할을 연결했다. HWP·HWPX Chrome 모의 응답 14건에서 앞뒤 본문과 이웃 셀, 원래 두 쪽 글줄 및 저장·재열기를 대조했다. 보호·세로 분할·세 쪽과 잘못된 대상을 차단했고 새 자동 줄바꿈이 생기는 결과는 승인 전에 거절했다. 실제 로컬 Qwen은 이 범위에서 호출하지 않았다. [두 쪽 경계 셀 분할 모의 검증](evidence/parallel-implementation-2026-11-22/offline-mock-two-page-spanning-cell-subdivision-251.json)

N004의 격리 252에서는 이름과 값 길이가 다른 두 누름틀 사이의 일반 문구를 같은 길이의 한 서식 구간으로 바꿨다. HWP·HWPX의 Chrome 모의 채팅에서 승인·취소, 원복·저장·재열기를 확인했다. 두 필드의 ID·값·위치와 이웃 배치는 유지됐고, 범위를 벗어난 편집 8건은 거절됐다. [이름이 다른 누름틀 사이 편집 검증](evidence/parallel-implementation-2026-11-22/n004-different-name-field-gap-252.json)

공식 253의 HWP·HWPX는 표 셀 미주 저장 글자 스타일의 수동 메뉴 네 건과 실제 Qwen 여덟 건을 통과했다. 번호와 이웃을 보존하면서 지정한 `😀표`에만 기존 저장 정의를 적용했고, 파일을 저장해 다시 열어 대조했다. 판별에 실패한 요청 17건은 모델 전에 거절했고, 모델의 잘못된 대상과 승인 중 문서 변경도 원본을 보존했다. [공식 253 셀 미주 검증](evidence/parallel-implementation-2026-11-22/hwp-table-cell-endnote-style-paint-253.json)

N005는 공식 253에서도 두 쪽 경계 셀의 가로 분할을 고정 응답으로 재검증했다. Chrome 14건에서 두 형식의 저장본이 격리 검증 때와 같았다. 실제 로컬 Qwen 연결 검증은 사용자 승인 대기 상태다. [공식 253 가로 분할 모의 검증](evidence/parallel-implementation-2026-11-22/offline-mock-two-page-spanning-cell-subdivision-251.json)

N045의 253 기관 오프라인 빌드에서 로컬 파일 304개와 고정 WebView2 런타임의 배포 파일을 감사했다. 오프라인 계약 7건과 두 화면 실행의 사전 준비를 완료했다. 고정 WebView2와 Chrome에서 합성 문서를 여는 단계는 사용자 승인 대기 상태다. [253 기관 오프라인 정적 감사](evidence/parallel-implementation-2026-11-22/institution-offline-assets-253.json)

공식 253은 편집기 2,372건과 실행기 146건을 통과했다. 타입과 모듈 경계 진단은 0건이며 패치가 없는 엔진용 검사 한 건은 실행 조건에 맞춰 건너뛰었다. [253 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-regression.json)

N036은 공식 253에서 합성 21파일·22문항의 검색과 검증 계약 69건을 오프라인에서 다시 실행했다. BM25·로컬 E5·결합·근거 제한 결합의 정답 출처 1위는 18/18·11/18·17/18·17/18이었다. 무답 오탐은 0/4·4/4·0/4·0/4였다. 공식 247과 품질 수치가 같았고 임시 첨부 식별자를 고정한 별도 대조에서도 같은 순위와 근거 구간을 확인했다. [253 한국어 검색 평가](evidence/parallel-implementation-2026-11-22/local-embedding-search-evaluation-253.json)

N004에서 이름이 다른 두 누름틀 사이의 편집을 격리 253의 실제 Qwen으로 검증했다. HWP·HWPX의 승인과 취소 네 건에 필드 이름·값·실제 주소 대신 고정 표식과 사용자가 적은 교체 문구를 보냈다. 승인한 문구만 바뀌고 필드 위치와 페이지 조판이 유지됐다. 서로 이름이 같은 기존 누름틀 요청의 전송 바이트도 대조했다. [누름틀 사이 문구의 실제 모델 검증](evidence/parallel-implementation-2026-11-22/n004-different-name-field-gap-252.json)

공식 253 r2에서도 두 형식의 누름틀 사이 편집을 실제 Qwen으로 네 건 통과했다. 모델에 보낸 바이트는 격리 검증과 같았고, 잘못된 주소와 길이 변경은 전송 전에 차단했다. 승인 뒤 한 번 되돌리기와 저장·재열기에서 필드와 배치를 대조했다. [공식 253 r2 누름틀 모델 검증](evidence/parallel-implementation-2026-11-22/n004-different-name-field-gap-252.json)

N021은 공식 253 r3의 Chrome에서 표 셀 안 줄바꿈 글상자의 위·아래 키를 확인했다. HWP·HWPX의 둘째 줄에서 앞뒤 줄로 이동했고, 짧은 줄을 지난 뒤에는 이전 가로 위치로 돌아왔다. 잘린 줄과 문단 경계에서는 이동을 제한했다. 공식 검증 네 건에는 기존 Home·End·좌우 키, 수정키와 합성 조합 상태 대조가 포함된다. [표 셀 글상자의 위·아래 키 검증](evidence/parallel-implementation-2026-11-22/wrapped-table-cell-textbox-vertical-253.json)

N015는 공식 253 r3의 네이티브 검사에서 네 쪽 표의 선택 복원을 마지막 쪽까지 대조했다. HWP·HWPX에서 같은 표의 네 조각을 저장·재열기로 확인했고 값·채우기·높이·보호나 표 주소가 바뀐 경우 이전 선택을 거절했다. 세 쪽 지문을 유지했고, 합성 12파일의 브라우저 실행은 승인 대기다. [네 쪽 표 선택 복원 검증](evidence/parallel-implementation-2026-11-22/four-page-row-split-table-selection-253.json)

공식 253 r3는 편집기 2,380건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이며 패치가 없는 엔진 전용 검사 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r3 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r3-regression.json)

R13의 Windows 독립 실행 묶음에서 미주 공용 계약 파일이 빠져 실행기가 시작되지 않는 문제를 확인했다. 계약 파일을 묶음에 포함한 뒤 동봉된 Node로 공용 계약 6개와 실행기를 로드했다. 루프백 준비·세션과 빈 모델 목록은 응답했고, 미등록 모델 요청은 전송 전에 차단했다. [Windows 독립 실행 묶음 검증](evidence/parallel-implementation-2026-11-22/windows-standalone-canonical-contracts-253-r3.json)

R13은 미저장 새 탭의 Studio 초기화가 실패하면 탭을 정리한다. 공식 253 r4의 Node 검증 24건에서 실패를 30회 반복한 뒤 정상 탭이 열렸고, 이전 문서·포커스·리비전과 저장해 둔 복구본이 유지됐다. 실패를 주입하는 별도 Chrome 흐름은 실행하지 않았다. [초기화 실패 탭 정리 검증](evidence/parallel-implementation-2026-11-22/failed-studio-frame-tab-cleanup.json)

R14의 v1 번호키 설정에서 두 키를 같은 가져온 스타일에 연결한 경우에도 기존 설정을 읽는다. 공식 253 r4의 HWP·HWPX에서 Chrome을 다시 시작하고 두 키를 직접 눌렀다. 정상 서식 메뉴로 한 키만 한 번 저장한 뒤 다시 시작했으며 다른 키와 원본 문서가 유지됐다. [구형 번호키 설정 검증](evidence/parallel-implementation-2026-11-22/style-shortcut-v1-shared-package-style-253.json)

R01의 공개 편집 API는 처음 연 파일의 이름과 바이트가 같아도 다른 브리지의 편집 계획을 적용 전에 거절한다. 공식 253 r4의 HWP·HWPX 엔진을 사용해 같은 브리지의 정상 적용·되돌리기·다시 실행·저장 재열기와 이전 문서 요청 차단을 Node에서 대조했다. 관련 회귀 검사 77건이 통과했다. [공개 편집 리비전 범위 검증](evidence/parallel-implementation-2026-11-22/document-facade-revision-scope-253.json)

공식 253 r4는 편집기 2,384건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진 전용 검사 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r4 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r4-regression.json)

N011은 긴 스타일 이름에 번호를 붙일 때 문자를 중간에서 자르지 않는다. 한국어·영어 두 이름이 충돌하는 HWP·HWPX를 저장하고 다시 열어 기존 이름과 미리보기의 새 이름을 대조했다. N029의 승인 화면은 같은 2단·12.7mm에서 단 종류가 ‘평행 → 일반’으로 바뀌는 경우처럼 저장할 실제 변경을 보여준다. 두 형식에서 원본이 유지되고 저장한 새 단 종류가 재열기에 남는 것을 확인했다. N032는 근거가 확인되지 않은 인용을 복구할 때 빈 문단과 공백만 있는 문단을 근거로 집계하지 않는다. 일반·장문 조회의 네 가지 실패 사례, 실제 금액이 있는 문단의 정상 복구와 빈 문단 안내를 모의 응답으로 검사했다. 관련 편집기 73건과 실행기 44건이 통과했다. [스타일 가져오기와 AI 검토 검증](evidence/parallel-implementation-2026-11-22/style-import-and-agent-review-253.json)

G125는 일반 본문 표의 오른쪽 캡션이 종이 경계에 걸렸을 때 검사 결과에 이동 위치를 제공한다. 253 엔진의 HWP·HWPX에서 표 프레임, 캡션의 원문, 캐럿과 클릭 위치를 함께 대조해 첫 글자의 주소를 확인했다. 종이 안의 캡션이나 완전히 바깥의 캡션, 비슷한 위치를 보고한 다른 대상은 이동 결과에서 제외했고 중첩 표 대조 여섯 건과 원본 바이트를 확인했다. 네이티브 검사 11건이 통과했다. [일반 표 캡션 경계 검증](evidence/parallel-implementation-2026-11-22/root-table-right-caption-layout-253.json)

공식 253 r5는 Chrome 편집기 2,396건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r5 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r5-regression.json)

N035는 선택 폴더의 변경 알림으로 재검사를 시작할 때 색인 쓰기를 요청하기 전의 이전 읽기를 중단한다. 실제 임시 폴더에서 파일을 지우고 새 파일을 만들었다. 모의 감시 알림 뒤에는 지운 파일이 색인에 전달되지 않았고 이미 시작한 쓰기는 끝난 뒤 최신 결과로 교체됐다. 편집기 검사 14건과 SQLite 검사 한 건이 통과했다. [자료 색인 변경 알림 검증](evidence/parallel-implementation-2026-11-22/observed-reference-index-refresh-253.json)

R03은 같은 Windows 세션에서 같은 포트를 사용하는 실행기의 서버 상태 확인과 기동을 한 요청씩 처리한다. 실제 Windows 잠금과 모의 시작·상태 확인으로 새 서버 요청이 두 번에서 한 번으로 줄고 두 호출이 모두 성공하는 것을 확인했다. PowerShell 5.1과 7에서 각각 여섯 경우를 검사했고, 기존 UTF-8 BOM과 한글 오류 메시지를 대조했다. N038은 이전 위치와 원문·조판이 일치하는 중첩 표를 직접 선택해 위쪽 한 줄 캡션 삭제를 다시 실행한다. 격리 HWP·HWPX의 저장·재열기와 한 번의 되돌리기를 확인했다. 같은 제목의 다른 표, 보호, 겹침과 승인 중 원문 변경을 거절했다. 대상을 확인하는 내부 지문을 모델 문맥에서 빼는 검사 등 편집기 집중 56건이 통과했다. [실행기 시작과 캡션 삭제 반복 검증](evidence/parallel-implementation-2026-11-22/launcher-start-and-caption-removal-replay-253.json)

공식 253 r6는 Chrome 편집기 2,401건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r6 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r6-regression.json)

N038은 공식 253 r6의 Chrome에서 합성 HWP·HWPX의 캡션 삭제를 각각 기록했다. 같은 위치의 표를 명시적으로 선택해 취소·승인, 한 번 되돌리기·다시 실행과 저장·재열기를 확인했다. 다른 표는 선택 목록에 표시되지 않았고 Chrome에서 페이지를 다시 열어도 저장한 두 반복 작업이 남았다. 기록에 쓴 모의 모델 응답은 두 번이며 재실행 중 모델 호출은 없었다. [Chrome 캡션 삭제 반복 검증](evidence/parallel-implementation-2026-11-22/launcher-start-and-caption-removal-replay-253.json)

N037은 실제 HWP·HWPX 첨부 읽기, 업무 요청과 파일 포트에 모의 승인·모델 응답을 연결해 14가지를 대조했다. 문서나 모델 응답이 성공을 주장해도 사용자 승인이 없거나 취소하면 저장 요청이 없었다. 대기 중 업무·리비전이 바뀌거나 다른 업무의 탭·첨부를 가리킨 요청도 막았다. 지정 셀의 금액이 확인되면 해당 값과 출처 하나를, 확인할 수 없으면 무답을 반환했다. 기존 회귀 63건이 통과했다. [첨부 승인과 무답 검증](evidence/parallel-implementation-2026-11-22/attachment-approval-and-unavailable-answer-253.json)

R12는 키보드로 파일 메뉴의 ‘끝’을 선택하고 종료를 취소하면 파일 메뉴로 포커스를 되돌린다. 실제 메뉴·종료 코드를 모의 DOM과 네이티브 메시지에 연결해 사라진 메뉴 항목의 포커스를 브라우저가 유지하거나 버리는 두 경우를 대조했다. 마우스 메뉴와 창 닫기의 취소에서 기존 채팅·편집기 포커스, 수정 상태와 복구본이 유지됐다. 집중 검사 19건이 통과했다. [키보드 종료 취소 포커스 검증](evidence/parallel-implementation-2026-11-22/keyboard-exit-cancel-focus-253.json)

공식 253 r7의 Chrome에서 모의 Windows 창 메시지를 사용해 합성 미저장 문서에서 키보드와 마우스의 종료 취소를 검증했다. 키보드의 포커스는 파일 메뉴로, 마우스의 포커스는 채팅 입력으로 돌아왔고 문서와 복구본이 유지됐다. 파일 쓰기와 실제 창 닫기 호출은 없었다. [Chrome 종료 취소 검증](evidence/parallel-implementation-2026-11-22/keyboard-exit-cancel-focus-253.json)

N030은 본문 장문 조회에서 직접 읽은 범위가 혼합 서식 문단의 한 글자 모양 구간 안에 있으면 같은 길이로 교체한다. 253 엔진의 HWP·HWPX에서 가운데 ‘검토’를 ‘확정’으로 바꿔 세 서식 구간의 경계와 글자 모양, 문단 서식, 주변 원문을 저장·재열기로 대조했다. 서식 경계·길이·필드나 개체·미조회 범위의 변경은 거절했다. 집중 편집기 검사 41건이 통과했다. [장문 혼합 서식 범위 검증](evidence/parallel-implementation-2026-11-22/windowed-mixed-body-range-253.json)

공식 253 r8은 Chrome 편집기 2,407건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r8 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r8-regression.json)

N030의 공식 253 r8 Chrome 검증에서 132,347자 HWP·HWPX를 각각 열고 모의 모델로 조회한 두 글자만 교체했다. 읽지 않은 범위의 제안은 거절하고, 저장·재열기 뒤 세 글자 서식과 문단 서식, 다른 35개 문단을 원본과 대조했다. 최초 요청에는 본문을 넣지 않았고 후속 요청에는 대상 두 글자만 포함했다. 모의 모델 호출 네 건과 외부 요청 0건을 기록했다. [Chrome 장문 혼합 서식 검증](evidence/parallel-implementation-2026-11-22/windowed-mixed-body-range-253.json)

N007은 캡션과 병합이 없는 두 쪽의 반복 제목 표에서 첫 본문 행만 삭제한다. 253의 HWP·HWPX에서 15행에서 14행으로 바뀐 뒤 두 쪽의 제목 6셀과 글자 서식을 저장·재열기로 대조했다. N013은 프로필 가져오기 저장 직후 다른 창의 유효한 설정 또는 삭제를 확인하면 이전 설정으로 덮어쓰지 않는다. 경쟁을 재현한 모의 저장소 두 경우와 기존 저장 실패 복원을 확인했다. N016은 일반 표와 중첩 표를 잠근 뒤 재열기하면 전체 누름틀 선택을 거절한다. 두 형식의 네 경우에서 커서와 원본을 유지했고 잠금 없는 기존 북마크도 대조했다. 집중 편집기 61건과 모의 모델을 사용하는 실행기 6건이 통과했다. [반복 제목·스타일마당·누름틀 검증](evidence/parallel-implementation-2026-11-22/repeated-title-style-gallery-field-lock-253.json)

공식 253 r9의 Chrome에서 N007을 합성 HWP·HWPX로 검증했다. 첫 본문 행의 취소·승인과 되돌리기·다시 실행, 두 쪽의 제목과 글자 서식, 저장·재열기가 통과했다. 더 뒤쪽 본문 행은 두 형식 모두 모의 모델에 요청하기 전에 거절됐다. [Chrome 반복 제목 첫 본문 행 검증](evidence/parallel-implementation-2026-11-22/repeated-title-style-gallery-field-lock-253.json)

N014는 일반 최상위 사각 글상자의 자동 줄바꿈 뒤 첫 위치를 재열기에도 같은 줄로 복원한다. 253 엔진과 Studio의 실제 커서 코드로 HWP·HWPX의 커서와 역방향 선택 네 경우를 검증했다. 같은 글상자와 다른 글상자 사이의 복원 도중 검사를 실패시킨 네 경우에는 이전 선택과 캐럿 좌표로 돌아갔고 재시도에 성공했다. 구형 북마크 형식과 문서 바이트를 대조했고 집중 검사 60건이 통과했다. [글상자 줄바꿈 커서 검증](evidence/parallel-implementation-2026-11-22/root-textbox-wrap-position-253.json)

공식 253 r10은 Chrome 편집기 2,420건과 실행기 150건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r10 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r10-regression.json)

N044는 탭 생성 전에 복구본 열기가 실패한 문서만, 해당 업무로 돌아왔을 때 최신 복구본을 다시 읽어 연다. 모의 IndexedDB의 첫 체크포인트 트랜잭션을 중단시킨 뒤 업무를 왕복했다. 이전 복구 바이트와 원본 연결, 구형 기록을 유지한 채 정상적으로 다시 열렸고 기존 탭과 복원 오류 행은 중복 생성되지 않았다. 집중 검사 33건이 통과했다. [업무 복구본 재시도 검증](evidence/parallel-implementation-2026-11-22/workspace-checkpoint-retry-253.json)

N033은 문서 제목에서 확인한 사업명 속 ‘이전’을 판본을 가리키는 표현과 구분한다. HWP·HWPX와 문자열·SQLite BM25 검색의 20건에서 기준일과 현행의 해당 판본만 전달하고, 해당 판본에 근거가 없는 여덟 경우는 이전판의 금액도 전달하지 않았다. 명시적으로 비교를 요청한 경우에는 두 판본을 제공했다. 통합 집중 검사 61건이 통과했다. [사업명과 판본 구분 검증](evidence/parallel-implementation-2026-11-22/project-transfer-edition-retrieval-253.json)

N034는 글자처럼 배치된 표 바로 뒤 본문을 인용하면 인용 원문 주소를 편집기의 캐럿 위치로 변환해 실제 글줄로 이동한다. HWP·HWPX에서 앞의 표 대신 인용한 글줄에 닿는 것을 확인했고, 일반 본문과 떠 있는 표 뒤 글자, 표 셀의 주소와 원본 바이트를 대조했다. 통합 집중 검사 44건이 통과했다. [인라인 표 뒤 본문 인용 검증](evidence/parallel-implementation-2026-11-22/inline-table-body-citation-253.json)

공식 253 r11은 Chrome 편집기 2,423건과 실행기 150건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r11 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r11-regression.json)

N023은 스크롤이나 확대 뒤 메뉴의 기준점이 화면 밖으로 나가면 먼저 보이는 영역의 경계에 맞춰 남은 높이를 계산한다. 여백보다 작은 영역에서도 메뉴 원점이 경계 안에 놓인다. 화면 위·아래 이탈, 작은 영역과 기존 배율·메뉴 뒤집기 조건을 집중 검사 13건에서 대조했다. [화면 밖 팝업 위치 검증](evidence/parallel-implementation-2026-11-22/offscreen-popup-viewport-253.json)

N031은 쪽 배치만 조회하는 요청에서 모델이 확인한 검사 결과를 사용한다. 모의 검사에서 같은 배치를 다시 읽는 동안 중지해도 완료로 남던 문제를 재현했다. 수정 뒤에는 검사 호출이 한 번이며, 도구를 사용하지 않은 답변은 배치를 확인할 수 없다고 표시했다. 중지 뒤 늦은 성공·실패와 다음 정상 요청을 대조했고 통합 검사 42건이 통과했다. [쪽 배치 조회와 중지 검증](evidence/parallel-implementation-2026-11-22/layout-only-observation-and-stop-253.json)

N023의 Chrome 검증에서 이미 줄어든 메뉴 높이로 새 위치를 계산하면 메뉴가 화면 밖으로 벗어나는 것을 재현했다. 새 너비에서 높이를 다시 측정하자 420px 메뉴의 위쪽 위치가 254px에서 52px로 이동해 화면 안에 들어왔다. 화면 위·아래 기준점, 좁은 화면, 확대와 스크롤을 포함해 여덟 경우가 통과했다. [Chrome 화면 밖 팝업 검증](evidence/parallel-implementation-2026-11-22/offscreen-popup-viewport-253.json)

N006은 중첩 표 전체의 주소를 확인한 뒤에만 반복 작업의 지문을 제공한다. 253 HWP·HWPX에서 합계 1,000셀은 주소와 지문을 다섯 개씩 제공했다. 1,001셀은 둘 다 제공하지 않았고 원본 바이트는 유지됐다. 같은 부모 셀 문단에 표 두 개를 둔 대조에서는 지정한 둘째 표만 저장·재열기에 반영됐다. [중첩 표 조회 한도 검증](evidence/parallel-implementation-2026-11-22/nested-table-complete-read-evidence-253.json)

N043은 Windows 파일 쓰기 응답을 받은 뒤 재읽기가 실패하면 저장 결과를 확인할 수 없다고 알린다. 합성 HWP·HWPX와 모의 Windows 메시지에서 이미 써진 사본을 재열었고, 열린 문서의 편집 내용과 기존 파일 연결이 유지됐다. 기존 원본 확인 없이 같은 파일에 다시 쓰려는 시도는 원본 충돌로 처리돼 추가 쓰기가 없었다. 기존 오류 문구를 확인하던 두 검사를 결과 유형을 확인하도록 갱신한 뒤 집중 검사 43건이 통과했다. [저장 후 재읽기 실패 검증](evidence/parallel-implementation-2026-11-22/committed-save-readback-state-253.json)

공식 253 r13은 Chrome 편집기 2,426건과 실행기 150건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r13 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r13-regression.json)

R04의 공개 쪽 배치 조회는 저장이 진행 중이면 수동 검사와 같은 문서 작업 확인을 거친다. 합성 HWP·HWPX의 모의 저장 중에는 조판 갱신과 엔진 조회가 없었고 저장이 끝나면 두 진입점에서 한 쪽을 정상 검사했다. N040은 검토 ZIP 보관이 취소돼도 동시에 만들어진 같은 이름의 빈 파일을 보존한다. 모의 폴더에서 두 형식의 취소 중 파일 쓰기를 마치지 않았으며, 정상 보관의 검토 메모, 붙임, 원본과 저장 파일을 확인했다. 기록이 중단되면 새 빈 파일이 남을 수 있다. 통합 검사 29건이 통과했다. [쪽 배치 조회와 검토 ZIP 검증](evidence/parallel-implementation-2026-11-22/layout-query-and-review-archive-race-253.json)

N039는 일반 본문 한 문단에서 기존 탭 양쪽의 입력·삭제를 기록하면 수동 재생에서 탭 양쪽을 각각 변경한다. HWP·HWPX의 기존 실패 네 건에서 탭과 서식, 한 번의 되돌리기와 다시 실행, 저장·재열기를 대조했다. 모델 요청에 쓰는 기존 검증 규칙과 표 셀 기록도 확인했고 통합 집중 검사 15건이 통과했다. [기존 탭을 보존하는 수동 재생 검증](evidence/parallel-implementation-2026-11-22/manual-replay-preserved-body-tabs-253.json)

공식 253 r15는 Chrome 편집기 2,428건과 실행기 150건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r15 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r15-regression.json)

N017은 환경 가져오기가 중간에 실패하면 현재 값이 이번 가져오기가 쓴 값인 항목만 복원한다. 같은 프로필의 다른 편집기가 저장한 최근 글꼴 수와 기존 부가 필드는 유지됐고, 가져오기가 기록한 용지 기본값은 복구됐다. 집중 검사 110건과 작업트리에 반영한 환경 백업 검사 9건이 통과했다. 저장값 비교와 복원 사이에 다른 쓰기가 들어올 가능성은 남아 있다. [환경 복구와 보호 셀 여백 검증](evidence/parallel-implementation-2026-11-22/preference-rollback-and-protected-spacing-253.json)

N022는 보호된 표 셀을 클릭한 상태에서 문단 여백 단축키를 실행하면 서식과 실행 취소 이력을 유지한다. 합성 HWP·HWPX의 보호 셀 8건은 저장 바이트를 보존했다. 일반 본문과 표 셀 16건은 여백 1pt 변경, 첫 줄 들여쓰기 유지, 한 번의 실행 취소와 저장·재열기를 통과했다. 보호 셀이 포함된 수동 복합 선택과 독립 한글 비교는 후속 검증 범위다. [환경 복구와 보호 셀 여백 검증](evidence/parallel-implementation-2026-11-22/preference-rollback-and-protected-spacing-253.json)

N019는 문맥 메뉴의 계산식 명령을 작업창의 표 메뉴와 Studio 표 리본에도 연결했다. 공식 253 r16 Chrome에서 합성 HWP·HWPX의 본문 비활성, 표 셀 활성, 기존 블록 계산식 열기와 새 메뉴 클릭을 확인했다. 취소 뒤 원본과 이력이 유지됐고, 계산 결과 `12.00`, 이웃 셀과 본문, 한 번의 실행 취소와 다시 실행을 대조했다. 브라우저 작업 폴더에 저장하고 작업창에서 다시 열었다. 집중 검사 15건이 통과했다. [표 계산식 메뉴 연결 검증](evidence/parallel-implementation-2026-11-22/table-formula-menu-routing-253.json)

공식 253 r16은 Chrome 편집기 2,429건과 실행기 150건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. 보호 셀 여백의 생성 소스도 같은 빌드에서 HWP·HWPX 24개 동작을 다시 확인했다. [253 r16 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r16-regression.json)

N029는 기본 탭과 줄 번호를 검토할 때 저장·재열기에서 확인한 값을 보여준다. HWP·HWPX에서 요청 `27.003 pt`가 `27.005 pt`로 저장된 결과를 원래 `40 pt`와 비교했다. HWPX에서는 줄 번호의 매기기 방식, 시작 번호, 표시 주기 및 본문과의 간격을 대조했다. 편집·검토 집중 검사 28건이 통과했다. [승인 검토·보호 셀·Gemini 검증](evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json)

N022는 일반 셀과 보호 셀을 함께 선택한 경우 문단 여백 단축키 적용을 막는다. HWP·HWPX 6건에서 저장 바이트와 선택 및 실행 취소 이력을 보존했다. 보호 셀을 선택에서 빼자 일반 셀의 여백 1pt 변경, 실행 취소와 다시 실행, 저장·재열기가 통과했다. 같은 복합 선택의 정렬과 굵게는 별도 검증 과제다. [승인 검토·보호 셀·Gemini 검증](evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json)

N024는 Gemini 인증 결과 확인 중 연결 저장과 취소가 겹치면 실제 저장 결과를 표시한다. 모의 인증과 암호화 저장 지연에서 성공을 표시했고, 실패 시 원래 연결을 유지했다. 인증 대기 단계의 취소, 만료, 재인증 후에 도착한 이전 응답은 저장되지 않았다. 실제 Google 계정 연결과 철회 검증이 남아 있다. [승인 검토·보호 셀·Gemini 검증](evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json)

공식 253 r17은 Chrome 편집기 2,431건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r17 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r17-regression.json)

N031은 본문과 쪽 배치를 함께 읽으면 모델이 받은 한 번의 배치 검사 결과를 답변에 사용한다. 본문 조회에 쪽 배치 호출이 없으면 편집기가 추가 검사를 시작하지 않는다. 실제 문서 변경을 끝낸 뒤 중지 신호를 받은 모의 사례는 변경 영수증을 유지하고 후속 검사를 건너뛰었다. [조회 근거와 보호 셀 굵게 검증](evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json)

N032는 파일명 검색으로 찾은 구간이 비어 있거나 공백뿐이면 인용 복구의 근거로 사용하지 않는다. 일반 공백 발췌와 뒤에 원문이 있지만 발췌 범위가 비어 있는 경우를 거절했고, 금액 원문이 있는 발췌는 읽고 인용했다. 도구·실행 기록 집중 검사 54건이 통과했다. [조회 근거와 보호 셀 굵게 검증](evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json)

N021은 보호 셀을 직접 선택하거나 F5 선택에 포함하면 Ctrl+B와 Alt+Shift+B의 공통 굵게 명령을 거절한다. 공식 253 HWP·HWPX의 보호 사례 8건에서 저장 바이트와 선택 및 실행 취소 이력을 유지했고, 보호 셀을 제외한 일반 선택 4건에서 적용·원복·저장과 재열기를 확인했다. 정렬은 별도 경로다. [조회 근거와 보호 셀 굵게 검증](evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json)

공식 253 r18은 Chrome 편집기 2,437건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. 이 빌드에서 생성된 단축키 소스와 네이티브 엔진을 사용해 보호 셀 굵게 등 18개 동작을 다시 확인했다. [253 r18 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r18-regression.json)

N018은 화면 갱신에 성공한 뒤에만 저장 준비 이력을 확정한다. HWP·HWPX에서 표 높이 변경 후 화면 갱신 실패를 주입하자 원래 문서와 동일한 다시 실행 명령이 복구됐다. 다시 실행한 결과의 저장 바이트가 일치했고 첫 화면 갱신 중 문서가 교체된 경우 새 문서의 이력과 캐럿은 유지됐다. 이 실패 주입은 실제 OS 파일 기록 전 단계에서 실행했다. [이력·반복 제목·초안 검증](evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json)

G125는 반복 제목 셀의 넘침 경고에서 보고된 쪽의 원문과 셀 경로가 일치하는 위치로 이동한다. HWP·HWPX의 가시 제목 4건은 2쪽 위치로 이동했고 확인할 수 없는 2건은 이동을 거절했다. 공식 253 r19 Chrome의 쪽 배치 검사에서 사용자와 같은 경고 클릭으로 8건을 대조했다. 2쪽의 실제 캐럿과 스크롤 위치가 바뀌었고 원본·편집 이력은 유지됐다. [이력·반복 제목·초안 검증](evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json)

N032는 새 문서 탭이 열린 뒤 초안 작성이 실패하거나 중지되면 새 탭을 실행 기록에 남기고 부분 적용으로 분류한다. 처음 복구 저장이 실패한 탭도 열린 상태를 구분한다. 모의 실행에서 모델·탭 열기·문서 변경을 재시도하지 않았으며, 열기 전 실패 및 정상 완료도 대조했다. 편집기 집중 검사 68건이 통과했다. [이력·반복 제목·초안 검증](evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json)

공식 253 r19는 Chrome 편집기 2,439건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r19 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r19-regression.json)

253 r20 집중 검사에서 N018은 복구 화면을 갱신하는 동안 문서가 바뀌면 이전 작업이 새 문서의 캐럿을 갱신하지 않는다. Node에서 캐럿 갱신이 1건에서 0건으로 줄었고, 새 문서 바이트와 적용 이벤트 0건을 대조했다. 호스트의 손상 표시와 실패 분류는 별도 확인 범위다. [복구 예약과 중첩 셀 인용 검증](evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json)

N044는 이전 체크포인트 쓰기가 지연 실패한 뒤 새 편집을 관측했다면 다음 저장을 예약한다. 모의 IndexedDB와 공식 엔진에서 HWP↔HWPX로 같은 탭을 교체하며 새 이름과 원문을 저장·재열기했다. 새 편집이 없는 경우에는 다시 저장하지 않았고 다른 창의 최신 복구본을 보존했다. 복구본 쓰기 경합을 포함한 집중 검사 27건이 통과했다. [복구 예약과 중첩 셀 인용 검증](evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json)

N034는 일반 표 셀 안에서 글자처럼 놓인 중첩 표 하나의 바로 뒤 문구를 인용하면 해당 셀의 실제 글줄로 이동한다. 공식 253 r20 Chrome에서 HWP·HWPX 첨부 채팅의 출처를 6건 클릭했다. 두 표로 위치를 확인할 수 없는 경우에 임시 확인 탭을 닫았고, 저장된 인용 주소·원본 파일·작업 탭을 보존했다. HWP 확인용 사본은 캐럿 정보만 바뀌었고 HWPX 사본은 바이트가 일치했다. [복구 예약과 중첩 셀 인용 검증](evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json)

공식 253 r20은 Chrome 편집기 2,440건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r20 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r20-regression.json)

N018은 저장 준비 또는 AI 적용의 늦은 실패를 처리하기 전에 시작 시점의 문서와 현재 문서가 같은지 확인한다. HWP·HWPX에서 문서를 교체하자 뒤늦은 오류가 새 문서를 읽거나 수정 상태로 표시하지 않았고 새 문서의 저장 준비와 편집 대상 조회는 계속됐다. 같은 문서에서 바이트 복구 성공과 복구 실패의 기존 처리를 포함해 생성본 12건을 대조했다. [호스트 복구·장문·네이티브 저장 검증](evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json)

N030은 장문의 중간에 문구를 삽입할 때 경계 양쪽을 조회했는지 확인한다. 합성 HWP·HWPX 1,001문단에서 한쪽만 읽은 경계의 삽입 4건을 편집 준비 전에 차단했다. 이어 읽은 두 범위의 사이, 문단 시작·끝, 이미 읽은 이모지 교체 8건은 저장·재열기와 실행 취소·다시 실행을 통과했다. 두 형식의 이모지 뒤 스칼라 4,000, UTF-16 길이 4,001과 이어 읽은 분해 글자를 대조했다. [호스트 복구·장문·네이티브 저장 검증](evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json)

N043은 Windows 호스트에서 파일 교체가 끝난 뒤 재읽기 오류를 받으면 저장 결과 확인 불가로 표시한다. 실제 Windows 파일 저장 검사 13건에서 교체 뒤 재읽기 실패에 기존 지문을 유지했다. 모의 IPC를 통해 편집기까지 같은 오류 유형이 전달되고 이전 지문으로 반복해서 쓰지 않는 것을 확인했다. 장문과 저장 집중 검사 107건이 통과했다. 전체 Tauri 호스트 컴파일은 MSVC의 `link.exe`가 없고 설치된 GNU 환경에서 Tauri 빌드 스크립트가 종료돼 검증을 완료하지 못했다. [호스트 복구·장문·네이티브 저장 검증](evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json)

공식 253 r21은 Chrome 편집기 2,449건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r21 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r21-regression.json)

N035는 등록 자료의 추출을 마친 뒤 색인과 캐시에 내보내기 전에 폴더 권한과 등록 위치를 다시 확인한다. 파일을 읽는 도중과 이웃 문서를 추출하는 동안 권한을 철회했다. 합성 TXT·HWPX로 재열어 본 SQLite에서 철회 자료는 검색 결과 1건에서 0건으로 줄었고 계속 승인한 자료는 남았다. 전경 요청은 기존 권한 오류를 표시했다. [자료 권한과 저장 응답 검증](evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json)

N043은 Windows의 파일 쓰기 응답이 끊기면 알려진 이전 지문으로 디스크를 다시 확인한다. 모의 IPC의 HWP·HWPX에서 이미 새 바이트가 쓰인 경우를 취소 대신 저장 결과 확인 불가로 표시했다. 편집 상태와 이전 지문을 유지했고 파일을 확인하지 않은 재시도는 두 번째 쓰기 전에 막았다. 확인하지 못한 교체 응답은 임시 파일 정리를 시작하지 않는다. 집중 검사 54건이 통과했다. [자료 권한과 저장 응답 검증](evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json)

N034의 HWP·HWPX 저장·재열기 18건과 인용 이동 10건을 대조했다. 중첩 표 뒤 첫 줄 안의 글자와 다음 줄로 넘어간 글자의 화면 좌표 규칙이 달랐다. 따로 등록된 인용 주소가 없거나 가시 위치를 특정하지 못한 경우에는 기존 거절 조건을 유지한다. [자료 권한과 저장 응답 검증](evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json)

공식 253 r22는 Chrome 편집기 2,452건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r22 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r22-regression.json)

N012는 혼합 글자 모양이 있는 단일 본문 문단에 저장 글자 스타일을 적용한 뒤 실행을 취소하거나 다시 실행해도 선택 방향과 F3 단계를 복원한다. 253 r23 생성본의 HWP·HWPX 8건에서 저장 스타일 정의와 이웃 원문, 실행 취소·다시 실행과 재열기를 대조했다. 여러 문단 스타일, 붙여넣기, 일반 이력과 모양 복사 대조 8건 및 집중 검사 19건이 통과했다. [저장 글자 스타일의 선택 복원](evidence/parallel-implementation-2026-11-22/stored-character-style-history-selection-253.json)

공식 253 r23은 Chrome 편집기 2,453건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 모듈 경계 진단은 0건이다. 패치가 없는 엔진을 검사하는 한 건은 실행 조건에 맞춰 건너뛰었다. [253 r23 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r23-regression.json)

N035는 추출문이 합계 제한을 넘을 때 권한을 다시 확인한다. 권한이 철회된 TXT는 제외하고 계속 승인된 HWPX의 읽기와 캐시 갱신을 마쳤다. SQLite를 다시 열어 철회된 자료의 검색 결과가 0건, 승인된 자료는 1건임을 확인했다. 승인된 문서로만 한도를 넘기거나 전경 요청에서 권한이 철회되면 기존 오류가 표시된다. 파일은 합성 폴더 핸들에서 읽었다. [색인 한도·글자 스타일·보기 복원 검증](evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json)

N012는 같은 구역과 쪽에 있는 인접한 두 일반 본문 문단에서 저장 글자 스타일을 적용한 뒤 실행 취소와 다시 실행 시 선택 방향과 F3 단계를 복원한다. HWP·HWPX 8건에서 원문과 저장 스타일 연결, 이웃 속성과 재열기를 확인했다. 단일 문단, 세 문단, 한쪽 끝이 빈 선택, 실제 쪽 경계를 대조했다. [색인 한도·글자 스타일·보기 복원 검증](evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json)

R14는 v1 보기 기록을 문서 저장 시점별로 보관한다. 먼저 열린 창이 나중에 종료돼도 같은 탭의 현재 저장 시점에 해당하는 스크롤과 커서를 복원한다. 실제 작업대 종료 콜백과 합성 저장소에서 HWP·HWPX 문서 바이트와 업무·채팅이 유지됨을 확인했다. 실제 Windows 창 종료와 같은 시간값을 쓴 두 저장 시점은 검증 범위에 남아 있다. [색인 한도·글자 스타일·보기 복원 검증](evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json)

R12는 다른 문서 탭으로 옮긴 뒤 원래 탭의 일반 저장이 실패하면 그 탭에 닫을 수 있는 알림을 남긴다. 253 r24의 Chrome에서 HWP·HWPX 쓰기 실패를 주입했다. 현재 탭 채팅의 초점과 초안이 보존됐고 원래 탭으로 돌아가 알림을 닫고 다시 저장할 수 있었다. 현재 탭에서 발생한 오류는 기존 알림창으로 표시됐다. [탭별 저장 오류 검증](evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json)

공식 253 r24는 Chrome 편집기 2,460건, 실행기 150건과 작업표 검사 12건을 통과했다. 타입과 653개 파일의 모듈 경계 진단은 0건이다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r24 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r24-regression.json)

N028과 G131에서 기관 HyperCLOVA 연결은 모델 ID를 포함한 실제 호출 경로로 승인을 확인한다. HCX-007 서비스 경로 하나만 허용한 설정에서 연결 저장·복원, 합성 연결과 문서 조회 도구 검사, 생성 요청을 확인했다. 허용 목록에 없는 모델은 저장과 요청 전에 거절된다. 기관판 Chrome에서도 주소와 모델이 빈칸에서 시작하고 모델을 바꾸면 새 키를 요구함을 확인했다. 실제 기관망 접속과 승인 계정의 도구 동작 검증이 남아 있다. [기관 모델 경로 검증](evidence/parallel-implementation-2026-11-22/institution-hyperclova-model-route-253.json)

N004는 한 쪽의 일반 병합 셀에 수평 탭이 하나 있는 문단과 편집 가능한 일반 문단이 함께 있을 때 일반 문단의 Agent 편집을 허용한다. 합성 HWP·HWPX에서 탭의 위치와 간격, 이웃 셀과 혼합 서식을 유지하며 교체·저장·재열기와 실행 취소·다시 실행을 확인했다. 긴 문구가 탭 위치를 움직이면 원본 바이트로 복구한다. 모의 모델 응답을 사용했다. [병합 셀·쪽 감추기 검증](evidence/parallel-implementation-2026-11-22/merged-tab-and-page-hide-review-253.json)

N029는 참고 자료를 사용한 단일 쪽 감추기 요청을 승인하기 전에 사본을 저장하고 다시 열어 실제로 바뀐 설정을 확인한다. 합성 HWP·HWPX와 Chrome에서 둘째 쪽의 머리말·꼬리말 설정만 표시했고 같은 값인 테두리 설정은 변경 목록에서 빠졌다. 취소와 승인 뒤 저장·재열기에서 첫째 쪽과 본문을 보존했다. [병합 셀·쪽 감추기 검증](evidence/parallel-implementation-2026-11-22/merged-tab-and-page-hide-review-253.json)

N007은 병합과 캡션이 없는 두 쪽 반복 제목 표의 첫 본문 행 앞 삽입을 Agent에 연결했다. 첨부 자료의 표 번호와 행, 셀 값을 비교하고 승인용 사본에서 삽입 후 두 쪽의 제목과 기존 셀·서식을 확인한다. 합성 HWP·HWPX 13~16행 원본 8건에서 승인·취소, 실행 취소·다시 실행과 저장·재열기를 확인했다. 삽입 뒤 두 쪽의 제목 배치를 확인하지 못한 17행 사례는 승인 전에 중단됐다. 모의 모델 응답을 사용했다. [반복 제목 표 첫 본문 행 검증](evidence/parallel-implementation-2026-11-22/repeated-title-first-body-insert-253.json)

공식 253 r25는 Chrome 편집기 2,464건, 실행기 153건과 작업표 검사 12건을 통과했다. 타입과 653개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r25 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r25-regression.json)

N007의 첫 본문 행 삽입을 실제 로컬 Qwen과 공식 253 r25 Chrome에서 대조했다. 15행 HWP·HWPX의 승인·취소, 한 번 실행 취소·다시 실행과 저장·재열기에서 두 쪽의 반복 제목과 원래 셀을 보존했다. 17행 원본에서는 모델이 정확한 행과 셀 값을 반환해도 사본이 제목 배치를 확인하지 못해 승인을 열지 않았다. 로컬 모델 응답은 6회였다. [반복 제목 표 첫 본문 행 검증](evidence/parallel-implementation-2026-11-22/repeated-title-first-body-insert-253.json)

N024는 다른 창에서 같은 Gemini 연결의 수정이나 삭제를 저장하면 진행 중인 Google 인증 결과를 무효화한다. 토큰을 받는 중과 화면 확인을 기다리는 상태 모두에서 늦은 결과가 최신 설정을 덮거나 삭제한 연결을 되살리지 않았다. 다른 연결의 변경, 저장 실패, 인증 저장이 먼저 시작된 경우도 대조했다. 합성 토큰·저장소와 로컬 콜백을 사용했다. [두 창의 Google 인증 검증](evidence/parallel-implementation-2026-11-22/oauth-connection-owner-253.json)

N011은 글자 스타일 하나를 내보낼 때 선택한 정의만 포함한다. 바탕글에 고급 테두리가 있어도 선택한 글자 스타일은 저장할 수 있다. HWP·HWPX 원본과 대상의 교차 8건에서 가져오기와 실행 취소·다시 실행, 저장·재열기, 기존 Agent의 가져온 저장 정의 적용을 확인했다. Agent에 합성 응답을 사용했다. 253 r26 Chrome의 서식 메뉴 네 건에서 내보내기와 가져오기 취소·승인, 저장·재열기를 확인했다. [글자 스타일 단독 가져오기·내보내기 검증](evidence/parallel-implementation-2026-11-22/character-only-style-package-253.json)

N013의 기관 번호키는 프로필의 패키지 정의와 현재 문서에 저장된 글자·문단 모양을 함께 대조한다. 같은 이름과 ID를 가진 다른 정의는 HWP·HWPX 모두 Ctrl+1 적용을 거절했다. 승인된 13pt 정의는 같은 키로 적용하고 저장 후 재열어 확인했다. 합성 프로필과 실제 Chrome을 사용했다. [기관 번호키의 저장 정의 검증](evidence/parallel-implementation-2026-11-22/institution-style-slot-definition-253.json)

공식 253 r26은 Chrome 편집기 2,466건, 실행기 156건과 작업표 검사 12건을 통과했다. 타입과 653개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r26 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r26-regression.json)

N029는 적용 뒤 **변경 확인** 창에서도 같은 문단과 쪽을 확인해 감추기 전후 값을 표시한다. 253 r27 Chrome의 합성 HWP·HWPX에서 둘째 쪽 머리말과 꼬리말 값만 표시했고, 저장·재열기에서도 같은 결과를 확인했다. 본문이나 쪽 주소가 달라 소유 문단을 확인할 수 없는 비교는 생략한다. [적용 후 쪽 감추기 비교](evidence/parallel-implementation-2026-11-22/post-apply-page-hide-changes-253.json)

N007은 병합·캡션이 없는 한 쪽 또는 두 쪽 표의 첫 반복 제목 행 앞 삽입과 첫 제목 행 삭제를 AI 검토에 연결했다. 같은 작업을 지정한 첨부 자료를 대조하고, 사본에서 제목 구분과 기존 셀·서식, 쪽별 저장·재열기를 확인한 다음 승인을 열었다. 합성 HWP·HWPX 양성 14건에서 승인·취소, 실행 취소·다시 실행과 재열기를 검증했다. 2쪽에서 3쪽으로 늘어난 삽입은 승인 전에 중단했다. [첫 반복 제목 행 AI 검증](evidence/parallel-implementation-2026-11-22/first-repeated-title-row-agent-253.json)

공식 253 r27은 Chrome 편집기 2,470건, 실행기 157건과 작업표 검사 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r27 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r27-regression.json)

N004는 한 쪽의 병합 셀에 기본 십진 번호가 붙은 문단이 하나 있을 때 같은 셀의 일반 문단을 편집할 수 있게 한다. HWP·HWPX에서 번호 `1.`과 원문이 그려진 위치, 저장 번호 정의, 혼합 서식과 이웃 셀을 확인했다. 길이 변경으로 번호 문단이 이동하는 예는 원복했다. [병합 셀 번호와 줄바꿈 검증](evidence/parallel-implementation-2026-11-22/merged-paragraph-numbering-and-soft-break-253.json)

N005는 한 쪽의 2×2 병합 셀에 저장된 두 문단을 네 셀로 분배할 때 실제 문단 경계를 확인한다. 첫 문단 안의 줄바꿈은 같은 문단의 원문으로 유지한다. 합성 HWP·HWPX에서 원문과 이웃 배치, 문단·글자 서식, 원복과 저장·재열기를 검증했다. [병합 셀 번호와 줄바꿈 검증](evidence/parallel-implementation-2026-11-22/merged-paragraph-numbering-and-soft-break-253.json)

N007의 첫 제목 행 삭제에서 로컬 Qwen이 두 요청 문구를 모두 `unknown`으로 반환했다. 삽입과 삭제의 안내와 응답 형식을 각각 적용한 뒤 동일한 자연어로 재검증했다. 공식 r27 편집기와 수정 런처를 사용한 Chrome 12건에서 HWP·HWPX 삽입·삭제 8건과 배치·쪽 수 거절 4건을 확인했다. 실제 로컬 응답은 18회였다. [첫 반복 제목 행 AI 검증](evidence/parallel-implementation-2026-11-22/first-repeated-title-row-agent-253.json)

N004와 N005의 r28 Chrome에서는 열린 문서와 검사용 사본의 글꼴 측정이 달라 신규 편집이 중단됐다. 번호 문단 옆 편집 사본과 줄바꿈이 있는 2×2 분할의 사전검사·재열기 사본에 화면의 측정값을 전달했다. 격리 후보에 이어 공식 r29 Chrome에서도 번호 문단 편집 4건과 별개 셀 거절 2건, 줄바꿈 분할과 취소 4건이 통과했다. 두 형식의 저장 바이트는 격리 후보와 일치했다. 기존 탭 문단 옆 편집에서 재현된 측정 차이는 별도로 확인 중이다. [병합 셀 번호와 줄바꿈 검증](evidence/parallel-implementation-2026-11-22/merged-paragraph-numbering-and-soft-break-253.json)

공식 253 r29는 Chrome 편집기 2,472건, 실행기 157건과 작업표 검사 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r29 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r29-regression.json)

R14와 N044는 같은 저장 시각을 가진 복구본도 체크포인트 UUID로 구분한다. 합성 HWP·HWPX로 같은 첫 문단에 유효한 커서를 둔 두 창을 종료해, 최종 문서의 바이트와 스크롤·커서가 함께 복원되는 것을 확인했다. 구형 v1 보기 기록을 읽고 UUID에 맞는 항목이 없으면 IndexedDB에 저장된 보기를 사용한다. [저장 시각이 같은 복구본의 보기 검증](evidence/parallel-implementation-2026-11-22/view-journal-checkpoint-token-253.json)

N004의 탭 문단 옆 편집은 실제 열린 문서의 동일 병합 셀과 원문 지문을 확인했을 때 사본에 화면 글꼴 측정을 전달한다. 공식 r30 Chrome의 HWP·HWPX 대조 10건에서 탭 원문과 배치·이웃 셀, 편집 원복과 저장·재열기를 확인했다. [병합 셀 탭 문단의 화면 조판 검증](evidence/parallel-implementation-2026-11-22/merged-tab-canvas-witness-253.json)

N007은 마지막 반복 제목 바로 앞에 제목 행을 넣는 요청을 별도로 확인한다. 첨부 자료의 표·행·셀 값을 요청과 대조하고 검사용 사본에서 제목과 기존 셀·서식, 원래 쪽 수, 저장 후 배치를 검증한다. 일반 표와 마지막 제목에 가로 병합이 하나 있는 표의 1쪽·2쪽 HWP·HWPX 8건을 적용·취소 또는 재열기했다. 쪽 수가 늘어나는 4건은 승인 전에, 세로 병합·보호나 3쪽인 8건은 모델 호출 전에 거절했다. [마지막 반복 제목 앞 삽입 검증](evidence/parallel-implementation-2026-11-22/last-repeated-title-row-insertion-253.json)

공식 r30 Chrome에서도 실제 로컬 Qwen으로 마지막 제목 앞 삽입 4건과 거절 4건을 확인했다. HWP·HWPX의 일반 표와 가로 병합 원본을 저장·재열기했다. 쪽 수가 늘어나는 거절은 적용 전에 표시됐으며, 메시지의 ‘첫 반복 제목’ 표기는 정리가 남았다. [마지막 반복 제목 앞 삽입 검증](evidence/parallel-implementation-2026-11-22/last-repeated-title-row-insertion-253.json)

공식 253 r30은 Chrome 편집기 2,475건, 실행기 158건과 작업표 검사 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r30 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r30-regression.json)

R14와 N044는 공식 r30 Chrome에서도 같은 저장 시각의 합성 복구·보기 기록을 넣고 작업대를 다시 열어 검증했다. 이전 기록의 `pagehide`를 뒤에 발생시켜도 최신 UUID의 HWP·HWPX 바이트, 스크롤 300px, 확대 150%, 커서 오프셋 3을 복원했다. 동일 프로필의 두 번째 기본 창은 제품의 창 잠금으로 차단됐다. [저장 시각이 같은 복구본의 보기 검증](evidence/parallel-implementation-2026-11-22/view-journal-checkpoint-token-253.json)

N043과 R15는 준비된 GNU 런타임과 LLVM 링커로 전체 Windows Tauri `cargo check`와 `cargo build`를 통과했다. Jueony 호스트의 저장 IPC 타입을 검사했고 공식 253 r30 프런트엔드를 포함한 x86-64 개발용 실행 파일을 생성했다. 실행 파일의 PE 정보와 SHA-256, 함께 생성된 WebView2 로더를 확인했다. 사용되지 않는 `WindowStore::begin` 경고가 한 건 있었다. Windows의 호스트 단위 검사 35건에서 문서 창, 파일 연결, 최근 문서, 저장과 재읽기를 확인했다. 이 실행 파일의 앱 시작과 설치·서명 검증은 남았다. [Windows Tauri 빌드 검증](evidence/parallel-implementation-2026-11-22/windows-tauri-llvm-check-253.json)

N004는 한 쪽짜리 문서에서 같은 병합 셀의 가로 글자 폭만 달라지는 경우 화면 측정을 검사용 사본에 전달한다. 공식 r31 Chrome의 HWP·HWPX 대조 14건 중 탭 없는 이모지 문단 두 건에서 같은 길이 교체, 주변 배치 보존, 실행 취소·다시 실행, 저장·재열기를 확인했다. 기존 탭·번호·일반 한글 편집 여섯 건의 저장 바이트가 유지됐고 다른 병합 행이나 길이 변경 여섯 건은 원본을 보존하며 거절됐다. 엔진 검사 14건에서는 편집 중 이웃 글줄이 이동하면 원래 바이트로 되돌리는 것도 확인했다. Chrome에는 합성 문서와 모의 응답을 사용했다. [병합 셀 일반 문단의 글자 폭 검증](evidence/parallel-implementation-2026-11-22/plain-merged-cell-canvas-width-253.json)

N007의 공식 r31 Chrome·로컬 Qwen 8건에서 마지막 반복 제목 행을 넣었을 때 쪽 수가 늘어나는 HWP·HWPX 두 건의 문구가 ‘반복 제목 행 편집 후 원래 쪽 수를 유지하지 못했습니다.’로 표시됐다. 두 건 모두 승인 단계 전에 중단됐고 편집 버퍼와 파일이 유지됐다. 정상 삽입 네 건은 취소, 승인, 되돌리기·다시 실행, 저장·재열기를 다시 통과했다. 기존 3쪽 문서 두 건은 모델 호출 전에 거절했다. [마지막 반복 제목 앞 삽입 검증](evidence/parallel-implementation-2026-11-22/last-repeated-title-row-insertion-253.json)

공식 253 r31은 Chrome 편집기 2,475건, 실행기 158건과 작업표 검사 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r31 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r31-regression.json)

R14·R15·N044의 Windows 검수판은 공식 r31 프런트엔드를 실제 WebView2로 시작했다. 브라우저가 읽은 앱 빌드 기록·셸·WASM의 해시가 일치했다. 독립 빈 문서 창을 닫고 다시 열어 동일 ID와 저장 범위를 확인했다. 추가 HWP·HWPX 두 건은 자동 복구를 끈 상태에서 닫기 취소로 편집을 유지한 뒤 ‘복구본을 저장하고 종료’를 실행했다. 같은 독립 창을 다시 열었을 때 미저장 편집과 복구 바이트가 일치했고 합성 원본도 유지됐다. 편집기 API로 파일 연결 없이 연 합성 문서를 사용했다. [Windows r31 독립 창·미저장 편집 검증](evidence/parallel-implementation-2026-11-22/windows-tauri-r31-isolated-window-lifecycle-253.json)

같은 Windows 검수판의 프로세스를 종료하고 새로 시작한 뒤에도 HWP·HWPX의 같은 독립 창과 탭을 다시 열었다. 두 문서가 미저장 상태로 열렸고 이전 프로세스의 복구 기록, 새 프로세스 IndexedDB, 새 편집기의 문서 바이트가 일치했다. [Windows r31 프로세스 재시작 검증](evidence/parallel-implementation-2026-11-22/windows-tauri-r31-isolated-window-lifecycle-253.json)

N007은 마지막 반복 제목 앞의 삽입 지점보다 앞에서 끝나는 1열×2행 제목 병합 한 곳을 허용한다. 공식 r32 Chrome과 로컬 Qwen의 합성 1·2쪽 HWP·HWPX 네 건에서 승인과 취소, 기존 제목의 원문·서식·쪽별 위치와 쪽 수, 한 번의 되돌리기·다시 실행, 저장 재열기를 대조했다. 삽입 위치를 가로지르는 네 건은 모델 호출과 승인 전에 차단돼 원본을 유지했다. 적용 소스의 편집기·실행기 집중 검사 59건도 통과했다. [삽입 지점 앞의 세로 병합 검증](evidence/parallel-implementation-2026-11-22/last-repeated-title-earlier-vertical-merge-253.json)

N033은 ‘오늘 기준’과 ‘오늘 기준으로’가 앞에 붙은 조회에서 현재 시행 중인 판본을 선택한다. 합성 HWP·HWPX와 문자열 검색·SQLite BM25 대조 52건에서 문제 16건을 교정했다. 현행판에 근거가 없을 때는 구판과 미래판을 요청에 전달하지 않았고, 날짜 지정·판본 비교·문서 표제와 일치하는 사업명 등 대조 36건의 결과는 같았다. 적용 소스의 검색 검사 24건이 통과했다. [오늘 기준 판본 검색 검증](evidence/parallel-implementation-2026-11-22/today-effective-edition-retrieval-253.json)

공식 r32 Chrome과 로컬 모의 서비스에서도 두 형식과 두 검색 방식으로 조회 16건을 검증했다. 근거가 있는 12건은 현행 별첨 한 구간만 전달했다. 근거가 없는 네 건은 구판과 미래판을 제외했지만 일반 생성 경로에서 합성 작업 문서의 본문을 전달했다. 이 경로의 본문 전달을 차단하는 후속 검증이 남았다. 실제 외부 요청은 0건이었다. [r32 오늘 기준 모의 서비스 검증](evidence/parallel-implementation-2026-11-22/today-effective-edition-retrieval-253.json)

공식 253 r32는 Chrome 편집기 2,479건, 실행기 159건과 작업표 검사 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r32 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r32-regression.json)

N011은 대상 문서의 바탕글에 점선 문단 테두리가 있어도 글자 전용 스타일을 가져온다. 공식 r33 Chrome의 실제 메뉴에서 HWP·HWPX 네 가지 출발·대상 조합을 승인하고 되돌리기·다시 실행·저장 재열기를 검증했다. 기존 문단·탭·테두리와 배치를 유지했고, 문단 스타일이 포함된 네 패키지는 기존 검사에서 거절됐다. 격리 검사에서는 새 글자 스타일의 지정 범위 적용도 확인했다. 통합 스타일 집중 검사 19건이 통과했다. [대상 문단 테두리 보존 검증](evidence/parallel-implementation-2026-11-22/character-style-import-target-paragraph-border-253.json)

N033은 선택 자료의 판본과 별첨 범위를 확인한 금액 조회에서 해당 시행판에 근거가 없으면 모델을 호출하기 전에 안내를 반환한다. 공식 r33 Chrome의 HWP·HWPX와 문자열·SQLite BM25에서 근거가 없는 네 건은 생성 API 호출 없이 끝났다. 근거가 있는 12건은 같은 현행판 위치를 인용했고 작업 문서 본문을 보내지 않았다. 일반 편집·판본 비교·전체 자료 전달 등 별도 대조 30건의 결과는 유지됐고, 통합 집중 검사 97건이 통과했다. [시행판 별첨 무답의 로컬 처리 검증](evidence/parallel-implementation-2026-11-22/missing-effective-appendix-amount-local-answer-253.json)

R15의 공식 r33 독립 실행 묶음은 별첨 금액 조회와 반복 제목 행의 실행기 계약을 함께 포함한다. 동봉 Node로 제공자와 두 계약을 읽고 서버를 시작해 루프백 상태 응답과 r33 프런트엔드 빌드 기록 해시를 확인했다. 검수 서버는 종료됐다. [r33 독립 실행 묶음 검증](evidence/parallel-implementation-2026-11-22/standalone-launcher-contracts-253-r33.json)

공식 253 r33은 Chrome 편집기 2,483건, 실행기 159건과 작업표 검사 12건을 통과했다. 타입과 658개 파일의 모듈 경계 진단은 0건이었다. 패치가 없는 엔진 전용 검사 한 건은 건너뛰었다. [253 r33 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r33-regression.json)

N032·N037의 읽기 전용 조회는 아무 결과도 읽지 않았을 때 모델이 추정한 답을 화면에 표시하지 않는다. 도구 미호출, 잘못된 문단 주소, 빈 검색, 미확인 쪽 배치와 장문 주소 목록만 읽은 경우를 포함한 여섯 재현에서 확인되지 않은 금액 대신 로컬 무답을 표시했다. 실제 본문과 빈 문단 확인은 기존대로 동작했고 도구·장문 집중 검사 60건이 통과했다. [미확인 조회 답변 검증](evidence/parallel-implementation-2026-11-22/unobserved-document-tool-answer-253.json)

N007은 마지막 반복 제목 앞에 행을 삽입할 때 제목 구간의 여러 병합을 원래 격자와 행·열 치수로 확인한다. HWP·HWPX 1·2쪽의 가로 3·4칸, 세로 3행, 직사각형 2×2와 복수 병합 등 24건에서 이전 제목의 원문·서식·쪽별 위치, 한 번 되돌리기·다시 실행, 저장 재열기를 대조했다. 삽입 경계를 가로지르거나 배치를 확인할 수 없는 24건은 모의 공급자 호출 전에 막았고 쪽 수가 늘어나는 네 건은 승인 전에 거절했다. 통합 집중 검사 61건이 통과했다. [반복 제목 복수 병합 검증](evidence/parallel-implementation-2026-11-22/disjoint-repeated-title-grid-253.json)

N038은 승인된 중첩 표의 새 아래쪽 캡션을 반복 작업으로 기록한다. 다른 HWP·HWPX 문서에서 같은 위치와 원문·서식·배치를 확인한 무캡션 표를 직접 선택한다. 실행 전 저장 사본을 검사하고 모델 재호출 없이 적용했다. 두 형식은 저장·재열기와 한 번의 되돌리기로 원래 바이트 복원을 통과했다. 대상 확인용 지문은 기록에 남고 모델 문맥에서 제거된다. [새 아래쪽 캡션 반복 작업 검증](evidence/parallel-implementation-2026-11-22/bottom-caption-attachment-repeat-253.json)

N043은 실제 Windows r31에서 최근 문서로 연 HWP·HWPX를 저장하고 재읽었다. 같은 바이트를 가진 다른 파일 ID의 교체 파일에는 쓰지 않았고, 원래 파일을 되돌리면 같은 연결로 저장할 수 있었다. 상단도 원본 충돌 안내를 표시하도록 최근 문서의 사라짐과 파일 ID·지문 변경을 구조화했다. Windows 저장 단위 검사 13건과 편집기 통합 집중 검사 47건이 통과했다. [최근 문서 원본 충돌 검증](evidence/parallel-implementation-2026-11-22/native-recent-bound-source-conflict-253.json)

공식 r34 Chrome과 로컬 Qwen에서 N007의 복수 병합 네 건은 삽입 후 기존 위치·서식과 저장 재열기를 보존했다. 삽입 지점을 가로지르는 네 건은 모델 호출 전에 원본을 유지하며 거절했다. N032·N037의 r33 Chrome 기준 대조는 합성 HWP·HWPX에서 근거 없이 표시된 금액 여섯 건과 실제 본문·빈 문단 대조 네 건을 기록했다. [반복 제목 복수 병합 검증](evidence/parallel-implementation-2026-11-22/disjoint-repeated-title-grid-253.json) · [조회 기준 대조](evidence/parallel-implementation-2026-11-22/unobserved-document-tool-answer-253.json)

공식 253 r34는 Chrome 편집기 2,497건, 실행기 159건과 작업표 검사 12건을 통과했다. 타입과 659개 파일의 모듈 경계 진단은 0건이었고 패치가 없는 엔진 전용 검사 한 건을 건너뛰었다. 같은 프런트엔드를 담은 격리 Windows 검수 실행 파일도 빌드했다. 실제 WebView2에서 수정한 저장 안내를 확인하는 검증과 N038의 별도 브라우저 반복 작업 검증은 남았다. [r34 통합 회귀](evidence/parallel-implementation-2026-11-22/default-build-253-r34-regression.json)
