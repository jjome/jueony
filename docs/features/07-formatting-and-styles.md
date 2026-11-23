# 글자·문단·스타일·번호

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

글자·문단 모양, 스타일, 목록·개요·탭과 관련 빠른키 및 Agent 명령.

## 진행 요약

실행 작업 **25개**, 상위 범위 **18개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 21/25 · 부분 4 | 완료 0/18 · 부분 18 |
| 검증 | 완료 0/25 · 부분 25 | 완료 0/18 · 부분 9 · 미검증 9 |
| Agent 연결 | 연결 14/16 · 부분 2 · 해당 없음 9 | 연결 0/18 · 부분 10 · 미연결 8 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/18개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **구현** [N011](<07-formatting-and-styles.md#n011>) **스타일 가져오기·내보내기** — 한컴 한글 13·11 HWPX 원본의 저장 스타일을 양방향 이식해 10수준을 대조했다. 고정 HWP 원본에서도 7수준 번호 스타일을 별도 HWP로 옮긴 뒤 저장·재열기에서 문단·글자 정의가 일치했다. 고급 테두리·탭·대상 개요 불일치 등 다른 스타일 81건은 거절됐다. 언어별 글꼴·글자와 문단 테두리·7수준 번호를 함께 가진 스타일을 HWP·HWPX에 두 번 가져왔다. 둘째 스타일에 별도 이름이 붙고 글꼴·테두리·번호 정의는 재사용됐다. 기존 본문과 번호, 되돌리기·다시 실행과 실제 저장·재열기를 Chrome에서 대조했다. 독립 한글 출력 비교가 남았다. 번호 글자 모양이 참조하는 7개 언어별 글꼴과 테두리의 전체 지문을 격리 문서에서 맞춘 뒤 이식한다. 실제 Chrome 서식 메뉴에서 HWP·HWPX 정상 이식 다섯 건과 변형·누락 거절 열 건을 대조했다. 저장·재열기에서 번호 모양과 원본이 유지됐고, 이력이 거의 찬 상태에서 기존 스냅샷 98개를 원래 HWP 바이트로 복원했다. 긴 한국어·영어 스타일 이름이 충돌할 때 문자를 나누지 않고 번호를 붙인다. 253 엔진의 HWP·HWPX 저장과 재열기에서 기존 이름과 미리보기의 결과가 유지됐다. 글자 스타일만 선택하면 바탕글 없이 해당 정의만 내보낸다. HWP·HWPX 교차 8건에서 기존 원문과 서식, 가져오기 원복과 저장·재열기를 확인했다. 기존 Agent는 모의 모델을 통해 가져온 정의를 이모지가 있는 확인된 범위에 적용했다. 253 r26 Chrome의 실제 서식 메뉴 HWP·HWPX 네 건에서 글자 스타일 하나의 내보내기, 가져오기 취소·승인과 저장·재열기를 확인했다. 대상 바탕글에 점선 문단 테두리가 있어도 글자 전용 패키지를 가져온다. HWP와 HWPX 네 교차 조합에서 기존 문단·탭·테두리와 배치, 지정 범위 적용·되돌리기·다시 실행·저장 재열기를 확인했다. 문단 스타일이 포함된 패키지의 기존 제한은 유지됐다. 통합 스타일 검사 19건이 통과했다. 공식 r33 Chrome의 실제 메뉴에서 네 가지 출발·대상 조합의 취소·승인·되돌리기·다시 실행·저장 재열기가 통과했다. 혼합 패키지 네 건의 제한도 유지됐다.
- **구현** [N012](<07-formatting-and-styles.md#n012>) **범위 글자 스타일의 영구 정의 연결** — 로컬 Qwen으로 머리말과 병합 셀의 저장 글자 스타일을 적용했다. 서식 명령으로는 본문 사각 글상자의 한 문단에서 뒤집은 선택 범위에도 적용해 HWP·HWPX 저장·재열기와 되돌리기를 확인했다. 본문의 단순 사각형 글상자 한 문단에서 글상자 ID, 원문, 유일한 부분 문자열과 저장 글자 스타일을 지정해 로컬 Qwen으로 적용했다. HWP·HWPX에서 원문 오기와 적용 취소, 확인 후 선택 범위, 한 번 되돌리기와 저장·재열기를 대조했다. 같은 문구의 다른 글상자와 기존 스타일 정의가 유지됐다. 각주의 복합 문단과 중첩 특수 영역, 독립 한글 비교가 남았다. 본문 각주의 한 문단에서 역방향 선택한 이모지와 한글에 저장 글자 스타일을 적용했다. HWP·HWPX의 Chrome에서 인접 각주와 본문 보존, 한 번 원복·다시 실행, 저장·재열기를 확인했다. 재조판으로 같은 쪽·순번을 다른 각주가 차지하면 기존 선택의 적용을 거절했다. 로컬 Qwen으로 쪽과 각주 순번, 각주 전체 원문과 유일한 부분 문자열, 저장 스타일 이름을 지정했다. HWP·HWPX에서 승인·취소·저장·재열기와 한 번 되돌리기를 검증했다. 다른 각주를 가리킨 모델 응답과 승인 대기 중 문서가 바뀐 요청은 거절했다. 245 Chrome에서는 본문 각주의 이모지 앞뒤를 드래그하면 실제 Unicode 범위를 선택한다. HWP·HWPX의 단일 문단과 두 번째 문단의 정·역방향을 대조했다. 같은 쪽 형제와 다른 쪽의 동순번 각주를 분리했고, 기존 단일 문단 스타일의 실행 취소와 저장·재열기를 확인했다. 두 문단 본문 각주의 둘째 문단에서 이모지를 포함한 선택 구간에 기존 저장 스타일을 적용했다. 격리 앱의 HWP·HWPX에서 수동·실제 Qwen 승인과 취소, 원복, 저장 재열기 및 승인 중 동시 변경 보존을 확인했다. 공식 246에서 네이티브 2건, 수동·기존 한 문단 각 2건, 실제 Qwen 승인 및 경합 4건을 확인했다. 두 문단 본문 각주의 첫 문단에서는 자동 번호와 앞 공백 뒤의 선택 구간에 저장 글자 스타일을 적용한다. 격리 HWP·HWPX의 수동 편집과 실제 Qwen에서 둘째 문단과 번호 서식을 보존했고, 승인 경합·조판 실패·재열기를 대조했다. 공식 248의 HWP·HWPX에서 첫 문단과 기존 각주 수동 편집 여섯 건, 실제 Qwen 응답 일곱 건, 승인 경합과 재열기를 확인했다. 공식 251의 HWPX 표 셀 미주에서 한 줄의 내부 선택에 고유 저장 글자 스타일을 적용했다. 번호와 주변 글자를 보존하고 되돌리기와 저장 재열기 뒤 같은 정의 연결을 확인했다. 같은 HWP는 줄이 4px 이동해 거절했고, 선택과 원본을 유지했다. 보호·번호 의존 범위도 원본을 유지했다. 공식 251 r2의 HWPX에서 실제 Qwen으로 지정한 미주 범위와 저장 스타일을 확인했다. 승인·저장·재열기와 원복, 취소·다른 셀 응답·승인 대기 중 변경 차단을 확인했다. HWP와 잘못된 HWPX 요청 8건은 모델 호출 전에 차단했다. 기존 Agent 취소 타이밍을 복원한 251 r3에서 실제 Qwen 4건과 HWP·잘못된 요청의 사전 차단을 재검증했다. 격리 253에서 한 쪽 HWP 셀 미주의 저장 글자 색을 바꿀 때 원본 조판을 보존했다. Chrome의 HWP·HWPX 양방향 선택, 실제 서식 메뉴, 되돌리기·저장·재열기와 다른 본문 편집을 대조했다. 다른 본문 편집의 조판도 바꾸던 첫 변경안은 실제 대조에서 제외했다. 격리 253의 HWP·HWPX에서 셀 미주 저장 스타일을 실제 Qwen으로 각각 네 건 검증했다. 조판과 저장을 확인한 한 작업만 모델에 보내고, 승인·취소와 대상 변경·리비전 경합 차단, 저장·재열기·원복을 확인했다. 공식 253의 HWP·HWPX에서 셀 미주 색의 수동 적용 네 건과 실제 Qwen 여덟 건을 통과했다. 정확한 셀·원문·범위만 적용하고 번호와 이웃을 보존했으며, 잘못된 17개 요청은 모델 호출 전에 거절했다. 선택 방향과 원복·저장·재열기, 잘못된 응답과 승인 대기 중 변경을 대조했다. 혼합 글자 모양의 단일 문단에서 저장 글자 스타일 적용 이후 실행 취소·다시 실행으로 선택 방향과 F3 단계를 복원했다. HWP·HWPX의 원문·정의와 재열기 8건을 대조했다. 같은 구역과 쪽의 인접한 두 일반 본문 문단에서 저장 글자 스타일 적용 후 선택 방향과 F3 단계를 복원한다. HWP·HWPX 8건의 Undo·Redo, 원문·저장 정의 유지 및 재열기와 대조 8건을 확인했다.
- **구현** [N013](<07-formatting-and-styles.md#n013>) **스타일마당과 사용자 번호키 재할당** — 통합 서식 메뉴에서 기관 프로필을 가져오고 적용한 뒤 기존 Ctrl+1을 재지정하고 Ctrl+2를 새로 지정했다. Chrome에서 실제 키 입력, HWPX 저장·재열기 뒤 배정 및 다른 스타일 목록에서의 차단을 확인했다. 도구 모음 버튼에 포커스가 있을 때 번호키가 본문 스타일을 바꾸지 않도록 했다. HWP·HWPX에서 Chrome 재실행 뒤 배정, 본문에서의 Ctrl+1/2 적용 및 실제 저장·재열기를 대조했다. 더 다양한 기관 프로필과 독립 한글 비교가 남았다. 공식 251 r3의 HWP·HWPX에서 번호키 배정을 저장하고 Chrome을 다시 열었다. 스타일 목록이 다른 문서와 내용이 바뀐 기관 프로필에서는 이전 Ctrl+2가 원본을 유지했다. 새 프로필을 현재 문서에 적용한 뒤 Ctrl+2로 새 스타일을 썼고 별도 저장본을 재열어 확인했다. 공식 252는 빈 HWP·HWPX의 스타일마당 미리보기에서 작성·수정 날짜가 없을 때만 확인을 요구했다. 취소 시 원본을 유지하고 적용 후 두 형식의 날짜와 스타일을 저장·재열어 대조했다. 사본에서 저장 날짜의 상태를 대조한 뒤 새 지문을 사용하고, 열린 문서의 증거가 바뀌면 적용을 거절했다. 스타일마당 가져오기 저장 직후 다른 창의 유효한 설정 변경이나 삭제가 확인되면 그 결과를 보존한다. 모의 저장소 두 경쟁과 기존 실패 복원을 대조했다. 기관 번호키는 프로필의 패키지와 현재 native 저장 정의를 대조한다. 공식 253 r26 Chrome에서 같은 이름·ID의 다른 정의를 HWP·HWPX 모두 거절했고 승인된 정의는 Ctrl+1 적용·저장·재열기를 확인했다. 기존 v1과 사용자 수동 지정도 대조했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [입력 · 상위 기능 점검](<#work-1>)
- [글자 모양](<#work-2>)
- [문단 모양](<#work-3>)
- [스타일](<#work-4>)
- [문단 번호](<#work-5>)
- [글머리표](<#work-6>)
- [개요 번호](<#work-7>)
- [서식 · 상위 기능 점검 (1)](<#work-8>)
- [서식 · 상위 기능 점검 (2)](<#work-9>)
- [문단 여백·첫줄 빠른키](<#work-10>)
- [스타일마당](<#work-11>)
- [입력·선택 · 독립 실행 작업](<#work-12>)
- [서식·스타일 · 독립 실행 작업](<#work-13>)

<a id="work-1"></a>

### 입력 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B080](<07-formatting-and-styles.md#b080>) · 범위 | 문단 띠 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-2"></a>

### 글자 모양

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B096](<07-formatting-and-styles.md#b096>) · 범위 | 글자 모양 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A029](<07-formatting-and-styles.md#a029>) · 작업 | 본문 글꼴·글자 서식 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G113](<07-formatting-and-styles.md#g113>) · 작업 | 새 글꼴 선언과 언어별 글꼴 참조 보존 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G120](<07-formatting-and-styles.md#g120>) · 작업 | 글자·문단 대화상자의 오래된 적용 대상 거절 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-3"></a>

### 문단 모양

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B097](<07-formatting-and-styles.md#b097>) · 범위 | 문단 모양 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A016](<07-formatting-and-styles.md#a016>) · 작업 | 문단 기본 테두리·배경 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A017](<07-formatting-and-styles.md#a017>) · 작업 | 문단 사용자·자동 탭 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A030](<07-formatting-and-styles.md#a030>) · 작업 | 본문 문단 서식 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-4"></a>

### 스타일

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B098](<07-formatting-and-styles.md#b098>) · 범위 | 스타일 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A008](<07-formatting-and-styles.md#a008>) · 작업 | 다음 문단 스타일 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A009](<07-formatting-and-styles.md#a009>) · 작업 | 문단 스타일 이름 변경 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A010](<07-formatting-and-styles.md#a010>) · 작업 | 저장 모양을 공유하는 스타일 생성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A039](<07-formatting-and-styles.md#a039>) · 작업 | 기존 문단 스타일 적용 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N011](<07-formatting-and-styles.md#n011>) · 작업 | 스타일 가져오기·내보내기 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [N012](<07-formatting-and-styles.md#n012>) · 작업 | 범위 글자 스타일의 영구 정의 연결 | ◐ 부분 | ◐ 부분 | ☑ 연결 |

<a id="work-5"></a>

### 문단 번호

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B099](<07-formatting-and-styles.md#b099>) · 범위 | 문단 번호 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A012](<07-formatting-and-styles.md#a012>) · 작업 | 새 기본 문단 번호 생성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A013](<07-formatting-and-styles.md#a013>) · 작업 | 문단 번호 모양 복제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A015](<07-formatting-and-styles.md#a015>) · 작업 | 저장된 번호·글머리표 적용·해제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-6"></a>

### 글머리표

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B100](<07-formatting-and-styles.md#b100>) · 범위 | 글머리표 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A014](<07-formatting-and-styles.md#a014>) · 작업 | 기본 글머리표 생성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-7"></a>

### 개요 번호

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B101](<07-formatting-and-styles.md#b101>) · 범위 | 개요 번호 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A011](<07-formatting-and-styles.md#a011>) · 작업 | 구역 개요 정의의 수준 적용·해제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-8"></a>

### 서식 · 상위 기능 점검 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B102](<07-formatting-and-styles.md#b102>) · 범위 | 단계 증가·감소 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B103](<07-formatting-and-styles.md#b103>) · 범위 | 진하게·기울임·밑줄 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [B104](<07-formatting-and-styles.md#b104>) · 범위 | 위·아래 첨자 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [B105](<07-formatting-and-styles.md#b105>) · 범위 | 보통 모양 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B106](<07-formatting-and-styles.md#b106>) · 범위 | 크기·자간·장평 조정 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [B107](<07-formatting-and-styles.md#b107>) · 범위 | 문단 정렬 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [B108](<07-formatting-and-styles.md#b108>) · 범위 | 빠른 내어쓰기 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B110](<07-formatting-and-styles.md#b110>) · 범위 | 스타일 번호 바로키 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-9"></a>

### 서식 · 상위 기능 점검 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B183](<07-formatting-and-styles.md#b183>) · 범위 | 문단 첫 글자 장식 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-10"></a>

### 문단 여백·첫줄 빠른키

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B109](<07-formatting-and-styles.md#b109>) · 범위 | 문단 여백·첫줄 빠른키 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [N022](<07-formatting-and-styles.md#n022>) · 작업 | 문단 여백 복합키의 한글 차이 해결 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-11"></a>

### 스타일마당

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B184](<07-formatting-and-styles.md#b184>) · 범위 | 스타일마당 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [N013](<07-formatting-and-styles.md#n013>) · 작업 | 스타일마당과 사용자 번호키 재할당 | ◐ 부분 | ◐ 부분 | ◐ 부분 |

<a id="work-12"></a>

### 입력·선택 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G020](<07-formatting-and-styles.md#g020>) · 작업 | Ctrl+1~0 기본 스타일과 입력 문맥 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G021](<07-formatting-and-styles.md#g021>) · 작업 | 문단 여백·첫 줄 증감 빠른키 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-13"></a>

### 서식·스타일 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G036](<07-formatting-and-styles.md#g036>) · 작업 | 글자 스타일의 선택 범위 모양 적용 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G037](<07-formatting-and-styles.md#g037>) · 작업 | 문단 끝 Enter의 다음 스타일 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G038](<07-formatting-and-styles.md#g038>) · 작업 | 스타일 순서 이동과 참조 재배치 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G039](<07-formatting-and-styles.md#g039>) · 작업 | 특수 영역의 스타일 모양 전파 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="b080">
<summary>B080 · 문단 띠</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 한글 도움말 규격에 맞춰 높이 300 HWPUNIT·문단 너비·검정 채움·테두리 없음의 문단 기준 사각형으로 생성한다.
- 다음 작업: 단일단 최상위 본문에서 기존 shape 모델 생성·속성 검증·snapshot rollback/undo·본문 보존·HWP/HWPX 저장 재열기와 byte-exact undo를 검증했다. 입력 메뉴의 문단 띠와 Studio insert:para-band를 연결했다. Chrome의 HWP·HWPX에서 높이 300 HWPUNIT, 문단 너비, 검정 채움, 한 번 되돌리기·다시 실행 및 저장·재열기를 확인했다. 다단에서는 메뉴를 비활성화했다. 다단 계산과 독립 한글 비교가 남았다.
- UI 명령: `insert:para-band`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [paragraph-band-b080.ts](<../../apps/editor/src/adapters/rhwp/paragraph-band-b080.ts>) · [paragraph-band-b080.test.ts](<../../apps/editor/tests/paragraph-band-b080.test.ts>) · [paragraph-band-insert-menu-236.json](<../evidence/parallel-implementation-2026-11-22/paragraph-band-insert-menu-236.json>)
- 원래 기록: `PARTIAL;PARAGRAPH_BAND_SHAPE_ROUNDTRIP_PASS_2026_11_09;STUDIO_COMMAND_STUB_PENDING;PARAGRAPH_BAND_STUDIO_COMMAND_2026_11_23`

</details>

<details id="b096">
<summary>B096 · 글자 모양</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 오래된 문서/선택 대상 거절·취소·정상 서식 undo/저장 자동 검사 완료. 혼합 서식·입력 대기 서식 등 전체 범위와 한글 비교 남음.
- UI 명령: `format:char-shape`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/fourth/manifest.json>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b097">
<summary>B097 · 문단 모양</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 일반 대화상자 대상 검증·취소 및 중첩 기본 탭 변경 자동 검사 완료. 문단 모양 전체 항목·구역 조판과 한글 비교 남음.
- UI 명령: `format:para-shape`
- 근거: [engine-result.json](<../evidence/sections-tabs-2026-10-12/engine-result.json>) · [parity-result.json](<../evidence/sections-tabs-2026-10-12/parity-result.json>) · [hancom-baseline.json](<../evidence/sections-tabs-2026-10-12/hancom-baseline.json>) · [manifest.json](<../evidence/basic-editor-2026-10-24/fourth/manifest.json>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b098">
<summary>B098 · 스타일</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 기존 스타일 관리에 기본 스타일 JSON 교환 추가: 언어별 글꼴·서식·다음 스타일 연결·이름 충돌·기존 문서 유지·undo/저장 검사. 한글 STY·번호/개요/테두리/배경/사용자 탭 스타일·사용자 번호키·범위 정의 연결 남음.
- UI 명령: `format:style-dialog; format:style-package`
- 근거: [parity.json](<../evidence/pre-agent-2026-10-13/checks/parity.json>) · [style-order-engine.json](<../evidence/pre-agent-2026-10-13/checks/style-order-engine.json>) · [style-stories-engine.json](<../evidence/pre-agent-2026-10-13/checks/style-stories-engine.json>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b099">
<summary>B099 · 문단 번호</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 다단계 번호·재시작 비교
- UI 명령: `format:para-num-shape`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b100">
<summary>B100 · 글머리표</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 문자·그림 목록 차이 확인
- UI 명령: `format:bullet-shape`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b101">
<summary>B101 · 개요 번호</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 일반 번호와 독립 기능 대조 필요
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b102">
<summary>B102 · 단계 증가·감소</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 명령 존재; 해당 물리 키 매핑 없음
- UI 명령: `format:level-increase`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b103">
<summary>B103 · 진하게·기울임·밑줄</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 동일 그룹 각각 매핑 존재
- UI 명령: `format:bold`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b104">
<summary>B104 · 위·아래 첨자</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 입력 대기 속성·혼합 범위 비교
- UI 명령: `format:superscript`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b105">
<summary>B105 · 보통 모양</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 초기화 속성 집합 실측 필요
- UI 명령: `ext:jueony-normal`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b106">
<summary>B106 · 크기·자간·장평 조정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 각 증가 단위와 clamp 검수
- UI 명령: `format:font-size-increase`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b107">
<summary>B107 · 문단 정렬</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 각 정렬 키 등록; 브라우저 선점 별도
- UI 명령: `format:align-justify`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b108">
<summary>B108 · 빠른 내어쓰기</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 본문/평면 셀 첫 줄 커서의 실제 폭으로 내어쓰기·반복 no-op·undo·두 형식 저장 검수. 범위/다음 시각 줄/중첩·특수 영역과 실제 한글 비교 남음.
- UI 명령: `ext:jueony-hanging-indent`
- 근거: [result.json](<../evidence/pre-agent-editor-2026-10-12/final/result.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b109">
<summary>B109 · 문단 여백·첫줄 빠른키</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **PARTIAL**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 개별 왼쪽/오른쪽/첫줄 ±1pt 및 음수 첫줄을 실제 한글 저장 XML에서 확인. 양쪽 Ctrl+F7/F8은 이 설치가 공식 도움말 및 앱과 반대: 기본 키 설정 조사 필요. 다른 크기·대체키·범위/반복/특수 영역 비교 남음.
- UI 명령: `ext:jueony-paragraph-spacing`
- 근거: [result.json](<../evidence/selection-spacing-2026-10-12/verified/result.json>) · [native-spacing.json](<../evidence/navigation-history-2026-10-12/native-spacing.json>) · [native-key-sequence.json](<../evidence/navigation-history-2026-10-12/native-key-sequence.json>)
- 원래 기록: `PARTIAL;INDIVIDUAL_DELTAS_MATCH_BOTH_F7_F8_DIFFER`

</details>

<details id="b110">
<summary>B110 · 스타일 번호 바로키</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: Ctrl+1..0 기본 스타일 연결·undo·HWPX 재열기 검수. 사용자 재할당과 실제 한글 적용 비교는 남음.
- UI 명령: `ext:jueony-default-style`
- 근거: [result.json](<../evidence/basic-state-2026-10-12/browser-verified/result.json>) · [native-dialog-diagnosis.json](<../evidence/basic-state-2026-10-12/native-dialog-diagnosis.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_INPUT_BLOCKED`

</details>

<details id="b183">
<summary>B183 · 문단 첫 글자 장식</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 현재는 엔진이 실제 보존하는 HWPX 그림 기반 dropcapstyle이 이미 존재할 때만 안전하게 다룬다.
- 다음 작업: 기존 HWPX picture-backed 드롭캡의 조회·DoubleLine/TripleLine/Margin 변경·snapshot undo·저장 재열기를 실제 WASM에서 검증했다. 신규 드롭캡 생성·HWP 보존/편집·전용 UI·Agent 명령 연결과 한글 직접 비교는 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [paragraph-drop-cap-b183.ts](<../../apps/editor/src/adapters/rhwp/paragraph-drop-cap-b183.ts>) · [paragraph-drop-cap-b183.test.ts](<../../apps/editor/tests/paragraph-drop-cap-b183.test.ts>)
- 원래 기록: `PARTIAL;EXISTING_HWPX_PICTURE_DROP_CAP_PASS_2026_11_09;CREATE_HWP_UI_AGENT_PENDING`

</details>

<details id="b184">
<summary>B184 · 스타일마당</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 기관 스타일 프로필·스타일 패키지·번호키 배정과 문서 적용을 안전한 가져오기/미리보기/원자 적용 계약으로 제공한다.
- 다음 작업: 프로필 저장·portable JSON 가져오기/내보내기·충돌/stale/readback 차단·HWP/HWPX 적용 및 snapshot undo·번호키 스타일 ID 재결합을 선별 검사 16개로 재검증했다. 실제 앱 shell 메뉴 진입·전체 스타일마당 UI·한글 직접 비교·Agent 연결은 남음.
- 근거: [style-gallery-profile.ts](<../../apps/editor/src/modules/document/domain/style-gallery-profile.ts>) · [style-gallery-portable.ts](<../../apps/editor/src/adapters/browser/style-gallery-portable.ts>) · [style-gallery-controller.ts](<../../apps/editor/src/adapters/rhwp/style-gallery-controller.ts>) · [style-gallery-profile.test.ts](<../../apps/editor/tests/style-gallery-profile.test.ts>) · [style-gallery-controller.test.ts](<../../apps/editor/tests/style-gallery-controller.test.ts>) · [style-gallery-binding.test.ts](<../../apps/editor/tests/style-gallery-binding.test.ts>) · [style-gallery-portable-n013.test.ts](<../../apps/editor/tests/style-gallery-portable-n013.test.ts>)
- 원래 기록: `PARTIAL;STYLE_GALLERY_CORE_REVERIFIED_2026_11_09;SHELL_HANCOM_AGENT_PENDING`

</details>

<details id="a008">
<summary>A008 · 다음 문단 스타일</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- Agent 명령: `set_next_paragraph_style`
- 근거: [83-agent-next-paragraph-style.md](<../83-agent-next-paragraph-style.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a009">
<summary>A009 · 문단 스타일 이름 변경</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- Agent 명령: `rename_paragraph_style`
- 근거: [82-agent-paragraph-style-rename.md](<../82-agent-paragraph-style-rename.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a010">
<summary>A010 · 저장 모양을 공유하는 스타일 생성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- Agent 명령: `create_paragraph_style`
- 근거: [81-agent-paragraph-style-create.md](<../81-agent-paragraph-style-create.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a011">
<summary>A011 · 구역 개요 정의의 수준 적용·해제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B101](<07-formatting-and-styles.md#b101>) 개요 번호
- Agent 명령: `set_paragraph_outline`
- 근거: [80-agent-paragraph-outline.md](<../80-agent-paragraph-outline.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a012">
<summary>A012 · 새 기본 문단 번호 생성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B099](<07-formatting-and-styles.md#b099>) 문단 번호
- Agent 명령: `set_basic_numbering`
- 근거: [79-agent-basic-numbering.md](<../79-agent-basic-numbering.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a013">
<summary>A013 · 문단 번호 모양 복제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B099](<07-formatting-and-styles.md#b099>) 문단 번호
- Agent 명령: `clone_paragraph_numbering`
- 근거: [78-agent-numbering-clone.md](<../78-agent-numbering-clone.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a014">
<summary>A014 · 기본 글머리표 생성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B100](<07-formatting-and-styles.md#b100>) 글머리표
- Agent 명령: `set_basic_bullet`
- 근거: [77-agent-basic-bullets.md](<../77-agent-basic-bullets.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a015">
<summary>A015 · 저장된 번호·글머리표 적용·해제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B099](<07-formatting-and-styles.md#b099>) 문단 번호
- Agent 명령: `set_paragraph_list`
- 근거: [76-agent-paragraph-lists.md](<../76-agent-paragraph-lists.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a016">
<summary>A016 · 문단 기본 테두리·배경</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B097](<07-formatting-and-styles.md#b097>) 문단 모양
- Agent 명령: `format_paragraph_decoration`
- 근거: [75-agent-paragraph-decoration.md](<../75-agent-paragraph-decoration.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a017">
<summary>A017 · 문단 사용자·자동 탭</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B097](<07-formatting-and-styles.md#b097>) 문단 모양
- Agent 명령: `set_paragraph_tabs`
- 근거: [74-agent-paragraph-tabs.md](<../74-agent-paragraph-tabs.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a029">
<summary>A029 · 본문 글꼴·글자 서식</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B096](<07-formatting-and-styles.md#b096>) 글자 모양
- Agent 명령: `format_characters`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a030">
<summary>A030 · 본문 문단 서식</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B097](<07-formatting-and-styles.md#b097>) 문단 모양
- Agent 명령: `format_paragraph`
- 근거: [17-editor-control-implementation.md](<../17-editor-control-implementation.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a039">
<summary>A039 · 기존 문단 스타일 적용</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- Agent 명령: `apply_paragraph_style`
- 근거: [17-editor-control-implementation.md](<../17-editor-control-implementation.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="g020">
<summary>G020 · Ctrl+1~0 기본 스타일과 입력 문맥</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 본문/입력 중 키 충돌 보호; 한글 전체 맥락 비교 남음
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [37-basic-editing-state-result.md](<../37-basic-editing-state-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g021">
<summary>G021 · 문단 여백·첫 줄 증감 빠른키</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 개별 delta·undo·저장; 일부 복합키 한글 차이 남음
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [38-paragraph-selection-state-result.md](<../38-paragraph-selection-state-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g036">
<summary>G036 · 글자 스타일의 선택 범위 모양 적용</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 본문/검증된 같은 중첩 셀 범위; 영구 정의 연결 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g037">
<summary>G037 · 문단 끝 Enter의 다음 스타일</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 유효 다음 ID와 문단 중간 분할 구분
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g038">
<summary>G038 · 스타일 순서 이동과 참조 재배치</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 본문·특수 영역 정의 참조와 다음 ID
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g039">
<summary>G039 · 특수 영역의 스타일 모양 전파</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 중첩 셀/머리말/각주; 직접 서식 유지
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n011">
<summary>N011 · 스타일 가져오기·내보내기</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: portable v1의 언어별 글꼴·충돌 이름·다음 스타일 순환·문단 TabDef/기본 BorderFill·basic character BorderFill과 CharShape 참조가 없는 완전한 7수준 개요 정의·문단 binding의 원본 인증·대상 remap·중간 실패 전체 rollback
- 다음 작업: 한컴 한글 13·11 HWPX 원본의 저장 스타일을 양방향 이식해 10수준을 대조했다. 고정 HWP 원본에서도 7수준 번호 스타일을 별도 HWP로 옮긴 뒤 저장·재열기에서 문단·글자 정의가 일치했다. 고급 테두리·탭·대상 개요 불일치 등 다른 스타일 81건은 거절됐다. 언어별 글꼴·글자와 문단 테두리·7수준 번호를 함께 가진 스타일을 HWP·HWPX에 두 번 가져왔다. 둘째 스타일에 별도 이름이 붙고 글꼴·테두리·번호 정의는 재사용됐다. 기존 본문과 번호, 되돌리기·다시 실행과 실제 저장·재열기를 Chrome에서 대조했다. 독립 한글 출력 비교가 남았다. 번호 글자 모양이 참조하는 7개 언어별 글꼴과 테두리의 전체 지문을 격리 문서에서 맞춘 뒤 이식한다. 실제 Chrome 서식 메뉴에서 HWP·HWPX 정상 이식 다섯 건과 변형·누락 거절 열 건을 대조했다. 저장·재열기에서 번호 모양과 원본이 유지됐고, 이력이 거의 찬 상태에서 기존 스냅샷 98개를 원래 HWP 바이트로 복원했다. 긴 한국어·영어 스타일 이름이 충돌할 때 문자를 나누지 않고 번호를 붙인다. 253 엔진의 HWP·HWPX 저장과 재열기에서 기존 이름과 미리보기의 결과가 유지됐다. 글자 스타일만 선택하면 바탕글 없이 해당 정의만 내보낸다. HWP·HWPX 교차 8건에서 기존 원문과 서식, 가져오기 원복과 저장·재열기를 확인했다. 기존 Agent는 모의 모델을 통해 가져온 정의를 이모지가 있는 확인된 범위에 적용했다. 253 r26 Chrome의 실제 서식 메뉴 HWP·HWPX 네 건에서 글자 스타일 하나의 내보내기, 가져오기 취소·승인과 저장·재열기를 확인했다. 대상 바탕글에 점선 문단 테두리가 있어도 글자 전용 패키지를 가져온다. HWP와 HWPX 네 교차 조합에서 기존 문단·탭·테두리와 배치, 지정 범위 적용·되돌리기·다시 실행·저장 재열기를 확인했다. 문단 스타일이 포함된 패키지의 기존 제한은 유지됐다. 통합 스타일 검사 19건이 통과했다. 공식 r33 Chrome의 실제 메뉴에서 네 가지 출발·대상 조합의 취소·승인·되돌리기·다시 실행·저장 재열기가 통과했다. 혼합 패키지 네 건의 제한도 유지됐다.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [style-package-native.ts](<../../apps/editor/src/adapters/rhwp/style-package-native.ts>) · [style-package-character-border-n011.test.ts](<../../apps/editor/tests/style-package-character-border-n011.test.ts>) · [style-transfer-n011-outline-binding.ts](<../../apps/editor/src/adapters/rhwp/style-transfer-n011-outline-binding.ts>) · [style-transfer-n011-outline-binding.test.ts](<../../apps/editor/tests/style-transfer-n011-outline-binding.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [qwen-portable-styles.json](<../evidence/parallel-implementation-2026-11-22/qwen-portable-styles.json>) · [hancom-numbering-roundtrip.json](<../evidence/parallel-implementation-2026-11-22/hancom-numbering-roundtrip.json>) · [hwp-binary-numbering-audit.json](<../evidence/parallel-implementation-2026-11-22/hwp-binary-numbering-audit.json>) · [repeat-portable-style-package.json](<../evidence/parallel-implementation-2026-11-22/repeat-portable-style-package.json>) · [portable-numbering-marker-history-239.json](<../evidence/parallel-implementation-2026-11-22/portable-numbering-marker-history-239.json>) · [style-import-and-agent-review-253.json](<../evidence/parallel-implementation-2026-11-22/style-import-and-agent-review-253.json>) · [character-only-style-package-253.json](<../evidence/parallel-implementation-2026-11-22/character-only-style-package-253.json>) · [character-style-import-target-paragraph-border-253.json](<../evidence/parallel-implementation-2026-11-22/character-style-import-target-paragraph-border-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_STYLE_PACKAGE_ROLLBACK_2026_11_08;STYLE_BORDER_BEHAVIOR_FLAGS_2026_11_08;PORTABLE_TABDEF_BASIC_BORDERFILL_2026_11_09;BASIC_CHARACTER_BORDERFILL_2026_11_09;CHARSHAPE_FREE_OUTLINE_BINDING_TRANSFER_2026_11_09;COMPLETE_REFERENCED_LIST_GRAPH_API_BLOCKED_2026_11_09;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;PORTABLE_STYLE_REPEAT_SHARED_RESOURCES_2026_11_23;PORTABLE_NUMBERING_MARKER_HISTORY_SAFE_239_2026_11_23;PORTABLE_STYLE_UNICODE_NAME_COLLISION_253_2026_11_23;CHARACTER_ONLY_PORTABLE_STYLE_PACKAGE_253;CHARACTER_ONLY_STYLE_MENU_253_R26;CHARACTER_STYLE_IMPORT_TARGET_PARAGRAPH_BORDER_253_R33;CHARACTER_STYLE_TARGET_BORDER_CHROME_253_R33`

</details>

<details id="n012">
<summary>N012 · 범위 글자 스타일의 영구 정의 연결</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 저장 글자 스타일과 직접 서식을 타입으로 분리하고 stored character-style reference의 capture·검증·UI 적용 시점 재해석·stale/race fail-closed·정의 변경 재열기 전파
- 다음 작업: 로컬 Qwen으로 머리말과 병합 셀의 저장 글자 스타일을 적용했다. 서식 명령으로는 본문 사각 글상자의 한 문단에서 뒤집은 선택 범위에도 적용해 HWP·HWPX 저장·재열기와 되돌리기를 확인했다. 본문의 단순 사각형 글상자 한 문단에서 글상자 ID, 원문, 유일한 부분 문자열과 저장 글자 스타일을 지정해 로컬 Qwen으로 적용했다. HWP·HWPX에서 원문 오기와 적용 취소, 확인 후 선택 범위, 한 번 되돌리기와 저장·재열기를 대조했다. 같은 문구의 다른 글상자와 기존 스타일 정의가 유지됐다. 각주의 복합 문단과 중첩 특수 영역, 독립 한글 비교가 남았다. 본문 각주의 한 문단에서 역방향 선택한 이모지와 한글에 저장 글자 스타일을 적용했다. HWP·HWPX의 Chrome에서 인접 각주와 본문 보존, 한 번 원복·다시 실행, 저장·재열기를 확인했다. 재조판으로 같은 쪽·순번을 다른 각주가 차지하면 기존 선택의 적용을 거절했다. 로컬 Qwen으로 쪽과 각주 순번, 각주 전체 원문과 유일한 부분 문자열, 저장 스타일 이름을 지정했다. HWP·HWPX에서 승인·취소·저장·재열기와 한 번 되돌리기를 검증했다. 다른 각주를 가리킨 모델 응답과 승인 대기 중 문서가 바뀐 요청은 거절했다. 245 Chrome에서는 본문 각주의 이모지 앞뒤를 드래그하면 실제 Unicode 범위를 선택한다. HWP·HWPX의 단일 문단과 두 번째 문단의 정·역방향을 대조했다. 같은 쪽 형제와 다른 쪽의 동순번 각주를 분리했고, 기존 단일 문단 스타일의 실행 취소와 저장·재열기를 확인했다. 두 문단 본문 각주의 둘째 문단에서 이모지를 포함한 선택 구간에 기존 저장 스타일을 적용했다. 격리 앱의 HWP·HWPX에서 수동·실제 Qwen 승인과 취소, 원복, 저장 재열기 및 승인 중 동시 변경 보존을 확인했다. 공식 246에서 네이티브 2건, 수동·기존 한 문단 각 2건, 실제 Qwen 승인 및 경합 4건을 확인했다. 두 문단 본문 각주의 첫 문단에서는 자동 번호와 앞 공백 뒤의 선택 구간에 저장 글자 스타일을 적용한다. 격리 HWP·HWPX의 수동 편집과 실제 Qwen에서 둘째 문단과 번호 서식을 보존했고, 승인 경합·조판 실패·재열기를 대조했다. 공식 248의 HWP·HWPX에서 첫 문단과 기존 각주 수동 편집 여섯 건, 실제 Qwen 응답 일곱 건, 승인 경합과 재열기를 확인했다. 공식 251의 HWPX 표 셀 미주에서 한 줄의 내부 선택에 고유 저장 글자 스타일을 적용했다. 번호와 주변 글자를 보존하고 되돌리기와 저장 재열기 뒤 같은 정의 연결을 확인했다. 같은 HWP는 줄이 4px 이동해 거절했고, 선택과 원본을 유지했다. 보호·번호 의존 범위도 원본을 유지했다. 공식 251 r2의 HWPX에서 실제 Qwen으로 지정한 미주 범위와 저장 스타일을 확인했다. 승인·저장·재열기와 원복, 취소·다른 셀 응답·승인 대기 중 변경 차단을 확인했다. HWP와 잘못된 HWPX 요청 8건은 모델 호출 전에 차단했다. 기존 Agent 취소 타이밍을 복원한 251 r3에서 실제 Qwen 4건과 HWP·잘못된 요청의 사전 차단을 재검증했다. 격리 253에서 한 쪽 HWP 셀 미주의 저장 글자 색을 바꿀 때 원본 조판을 보존했다. Chrome의 HWP·HWPX 양방향 선택, 실제 서식 메뉴, 되돌리기·저장·재열기와 다른 본문 편집을 대조했다. 다른 본문 편집의 조판도 바꾸던 첫 변경안은 실제 대조에서 제외했다. 격리 253의 HWP·HWPX에서 셀 미주 저장 스타일을 실제 Qwen으로 각각 네 건 검증했다. 조판과 저장을 확인한 한 작업만 모델에 보내고, 승인·취소와 대상 변경·리비전 경합 차단, 저장·재열기·원복을 확인했다. 공식 253의 HWP·HWPX에서 셀 미주 색의 수동 적용 네 건과 실제 Qwen 여덟 건을 통과했다. 정확한 셀·원문·범위만 적용하고 번호와 이웃을 보존했으며, 잘못된 17개 요청은 모델 호출 전에 거절했다. 선택 방향과 원복·저장·재열기, 잘못된 응답과 승인 대기 중 변경을 대조했다. 혼합 글자 모양의 단일 문단에서 저장 글자 스타일 적용 이후 실행 취소·다시 실행으로 선택 방향과 F3 단계를 복원했다. HWP·HWPX의 원문·정의와 재열기 8건을 대조했다. 같은 구역과 쪽의 인접한 두 일반 본문 문단에서 저장 글자 스타일 적용 후 선택 방향과 F3 단계를 복원한다. HWP·HWPX 8건의 Undo·Redo, 원문·저장 정의 유지 및 재열기와 대조 8건을 확인했다.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- Agent 명령: `apply_body_footnote_character_style;apply_cell_endnote_character_style;apply_textbox_character_style`
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [stored-character-style-ui-consumer-n012.ts](<../../apps/editor/src/adapters/rhwp/stored-character-style-ui-consumer-n012.ts>) · [stored-character-style-ui-consumer-n012.test.ts](<../../apps/editor/tests/stored-character-style-ui-consumer-n012.test.ts>) · [style-flow-patch.test.ts](<../../apps/editor/tests/style-flow-patch.test.ts>) · [stored-character-style-browser-n012.test.ts](<../../apps/editor/tests/stored-character-style-browser-n012.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [agent-stored-character-style.test.ts](<../../apps/editor/tests/agent-stored-character-style.test.ts>) · [qwen-portable-styles.json](<../evidence/parallel-implementation-2026-11-22/qwen-portable-styles.json>) · [style-shortcuts-and-textbox.json](<../evidence/parallel-implementation-2026-11-22/style-shortcuts-and-textbox.json>) · [qwen-root-textbox-character-style-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-root-textbox-character-style-236.json>) · [stored-footnote-character-style-242.json](<../evidence/parallel-implementation-2026-11-22/stored-footnote-character-style-242.json>) · [qwen-body-footnote-style-242.json](<../evidence/parallel-implementation-2026-11-22/qwen-body-footnote-style-242.json>) · [body-footnote-unicode-caret-245.json](<../evidence/parallel-implementation-2026-11-22/body-footnote-unicode-caret-245.json>) · [body-footnote-second-paragraph-style-246.json](<../evidence/parallel-implementation-2026-11-22/body-footnote-second-paragraph-style-246.json>) · [body-footnote-first-paragraph-style-248.json](<../evidence/parallel-implementation-2026-11-22/body-footnote-first-paragraph-style-248.json>) · [table-cell-endnote-stored-character-style-251.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-stored-character-style-251.json>) · [hwp-table-cell-endnote-style-paint-253.json](<../evidence/parallel-implementation-2026-11-22/hwp-table-cell-endnote-style-paint-253.json>) · [stored-character-style-history-selection-253.json](<../evidence/parallel-implementation-2026-11-22/stored-character-style-history-selection-253.json>) · [reference-budget-style-history-and-view-journal-253.json](<../evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;STORED_CHARACTER_STYLE_REFERENCE_2026_11_08;STUDIO_STORED_STYLE_CAPTURE_2026_11_09;STORED_STYLE_UI_CONSUMER_2026_11_09;STORED_STYLE_EDGE_UI_ROUNDTRIP_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;USER_REVIEWED_ROOT_TEXTBOX_STYLE_QWEN_2026_11_23;BODY_FOOTNOTE_STORED_STYLE_CHROME_242_2026_11_23;REVIEWED_ACTUAL_QWEN_BODY_FOOTNOTE_STORED_STYLE_242_2026_11_23;BODY_FOOTNOTE_UNICODE_CARET_245_2026_11_23;SECOND_BODY_FOOTNOTE_STYLE_246_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;FIRST_BODY_FOOTNOTE_PARAGRAPH_STORED_STYLE_248_2026_11_23;FIRST_BODY_FOOTNOTE_PARAGRAPH_STYLE_OFFICIAL_248_2026_11_23;TABLE_CELL_ENDNOTE_STORED_COLOR_STYLE_251_2026_11_23;TABLE_CELL_ENDNOTE_STORED_COLOR_STYLE_QWEN_251_2026_11_23;TABLE_CELL_ENDNOTE_STORED_COLOR_STYLE_QWEN_RECHECK_251_R3_2026_11_23;HWP_TABLE_CELL_ENDNOTE_COLOR_PAINT_CANDIDATE_253_2026_11_23;HWP_TABLE_CELL_ENDNOTE_QWEN_CANDIDATE_253_2026_11_23;HWP_TABLE_CELL_ENDNOTE_QWEN_OFFICIAL_253_2026_11_23;STORED_CHARACTER_STYLE_HISTORY_SELECTION_253_R23_2026_11_23;253-r24-two-body-style-history`

</details>

<details id="n013">
<summary>N013 · 스타일마당과 사용자 번호키 재할당</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 기관 프로필 v1·preview/apply·post-import digest·설정 저장·read-only 소비와 Ctrl+1~Ctrl+0 keymap/UI에서 profile/document/style stale·IME·대화상자·표/개체/특수 story를 fail-closed하고 portable profile/package JSON UI import/export를 CAS·rollback 계약으로 연결한다. 내용 없는 새 문서는 stored-time fingerprint와 created/modified 상태를 mutation 전에 고정해 typed warning·acknowledgement·stale 차단을 적용한다.
- 다음 작업: 통합 서식 메뉴에서 기관 프로필을 가져오고 적용한 뒤 기존 Ctrl+1을 재지정하고 Ctrl+2를 새로 지정했다. Chrome에서 실제 키 입력, HWPX 저장·재열기 뒤 배정 및 다른 스타일 목록에서의 차단을 확인했다. 도구 모음 버튼에 포커스가 있을 때 번호키가 본문 스타일을 바꾸지 않도록 했다. HWP·HWPX에서 Chrome 재실행 뒤 배정, 본문에서의 Ctrl+1/2 적용 및 실제 저장·재열기를 대조했다. 더 다양한 기관 프로필과 독립 한글 비교가 남았다. 공식 251 r3의 HWP·HWPX에서 번호키 배정을 저장하고 Chrome을 다시 열었다. 스타일 목록이 다른 문서와 내용이 바뀐 기관 프로필에서는 이전 Ctrl+2가 원본을 유지했다. 새 프로필을 현재 문서에 적용한 뒤 Ctrl+2로 새 스타일을 썼고 별도 저장본을 재열어 확인했다. 공식 252는 빈 HWP·HWPX의 스타일마당 미리보기에서 작성·수정 날짜가 없을 때만 확인을 요구했다. 취소 시 원본을 유지하고 적용 후 두 형식의 날짜와 스타일을 저장·재열어 대조했다. 사본에서 저장 날짜의 상태를 대조한 뒤 새 지문을 사용하고, 열린 문서의 증거가 바뀌면 적용을 거절했다. 스타일마당 가져오기 저장 직후 다른 창의 유효한 설정 변경이나 삭제가 확인되면 그 결과를 보존한다. 모의 저장소 두 경쟁과 기존 실패 복원을 대조했다. 기관 번호키는 프로필의 패키지와 현재 native 저장 정의를 대조한다. 공식 253 r26 Chrome에서 같은 이름·ID의 다른 정의를 HWP·HWPX 모두 거절했고 승인된 정의는 Ctrl+1 적용·저장·재열기를 확인했다. 기존 v1과 사용자 수동 지정도 대조했다.
- 상위 항목: [B184](<07-formatting-and-styles.md#b184>) 스타일마당
- UI 명령: `format:style-gallery-json;format:apply-style-gallery;format:style-shortcut-settings`
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [qwen-portable-styles.json](<../evidence/parallel-implementation-2026-11-22/qwen-portable-styles.json>) · [style-import-browser.tap](<../evidence/parallel-implementation-2026-11-22/style-import-browser.tap>) · [style-shortcuts-and-textbox.json](<../evidence/parallel-implementation-2026-11-22/style-shortcuts-and-textbox.json>) · [style-shortcut-editor-focus.json](<../evidence/parallel-implementation-2026-11-22/style-shortcut-editor-focus.json>) · [style-shortcut-profile-replacement-251-r3.json](<../evidence/parallel-implementation-2026-11-22/style-shortcut-profile-replacement-251-r3.json>) · [style-gallery-stored-date-roundtrip-252.json](<../evidence/parallel-implementation-2026-11-22/style-gallery-stored-date-roundtrip-252.json>) · [repeated-title-style-gallery-field-lock-253.json](<../evidence/parallel-implementation-2026-11-22/repeated-title-style-gallery-field-lock-253.json>) · [institution-style-slot-definition-253.json](<../evidence/parallel-implementation-2026-11-22/institution-style-slot-definition-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_STYLE_GALLERY_PROFILE_2026_11_08;STYLE_GALLERY_CONTROLLER_2026_11_08;ATOMIC_STYLE_SHORTCUT_PROFILE_2026_11_09;STYLE_SHORTCUT_CONSUMER_2026_11_09;POST_IMPORT_SHORTCUT_BINDING_2026_11_09;STYLE_SHORTCUT_UI_2026_11_09;FULL_BUILD_2026_11_09;EDGE_SMOKE_2026_11_09;EMPTY_DOCUMENT_STORED_TIME_WARNING_2026_11_09;PORTABLE_STYLE_PACKAGE_UI_2026_11_09;STORED_TIME_WARNING_EVIDENCE_2026_11_09;STYLE_PACKAGE_DIALOG_EDGE_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;STYLE_NUMBER_SHORTCUT_EDITING_FOCUS_2026_11_23;STYLE_SHORTCUT_REPLACED_PROFILE_SCOPE_251_R3_2026_11_23;STYLE_GALLERY_STORED_DATE_ROUNDTRIP_252_2026_11_23;PORTABLE_GALLERY_READBACK_PRESERVES_COMPETING_PROFILE_253_2026_11_23;INSTITUTION_STYLE_SLOT_STORED_DEFINITION_253_R26`

</details>

<details id="n022">
<summary>N022 · 문단 여백 복합키의 한글 차이 해결</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 기록된 개별 delta와 복합 조합 차이를 각각 재현
- 다음 작업: 기존 실제 한글 저장 증거에 맞춰 Ctrl+F7을 양쪽 여백 증가·Ctrl+F8을 감소로 교정하고 공개 단축키 표의 반대 매핑 차이는 감사 경고 2건으로 유지했다. 문단 계산·IME·navigation 포함 회귀 37/37을 통과했다. Chrome에서 HWP·HWPX의 단일 문단 및 역방향 두 문단 선택 4건에 Ctrl+F7/F8을 눌러 좌우 여백이 각각 +1pt/-1pt인지 확인했다. 저장·재열기 8건과 HWPX XML 4건에서 첫 줄 들여쓰기와 범위 밖 문단을 대조했다. 합성 조합 상태에서 두 물리 키 입력도 차단했다. 공개 표와 설치본 차이의 근본 원인 및 독립 한글 재검증이 남았다. 보호된 셀을 직접 클릭한 HWP·HWPX 8건에서 문단 여백 단축키로 인한 저장 바이트와 실행 취소 이력 변경을 막았다. 일반 본문과 표 셀 16건의 변경 및 저장·재열기도 확인했다. 보호 셀과 일반 셀을 F5로 함께 고른 HWP·HWPX의 문단 여백 변경 6건을 막아 저장 바이트·선택·이력을 보존했다. 보호 셀을 제외한 일반 선택은 1pt 변경·저장·재열기를 통과했다.
- 상위 항목: [B109](<07-formatting-and-styles.md#b109>) 문단 여백·첫줄 빠른키
- 근거: [38-paragraph-selection-state-result.md](<../38-paragraph-selection-state-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [paragraph-margin-chords-browser-236.json](<../evidence/parallel-implementation-2026-11-22/paragraph-margin-chords-browser-236.json>) · [preference-rollback-and-protected-spacing-253.json](<../evidence/parallel-implementation-2026-11-22/preference-rollback-and-protected-spacing-253.json>) · [section-review-protected-cell-gemini-253.json](<../evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;INSTALLED_PARAGRAPH_SPACING_KEYS_2026_11_08;TRUSTED_PARAGRAPH_MARGIN_CHORDS_2026_11_23;PROTECTED_CELL_SPACING_2026_11_23;MIXED_PROTECTED_CELL_SPACING_253_R17_2026_11_23`

</details>

<details id="g113">
<summary>G113 · 새 글꼴 선언과 언어별 글꼴 참조 보존</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 사용자가 새로 추가한 TTF 글꼴의 HWP/HWPX 저장 및 언어별 font ID 대응. 기존 미지원 글꼴 종류 변환은 보호 차단 유지
- 다음 작업: 한글 2024 직접 비교 보류. 세부 범위의 구현·자동 검사만 완료이며 상위 기능 전체 완료는 아님.
- 상위 항목: [B096](<07-formatting-and-styles.md#b096>) 글자 모양
- 근거: [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/second/manifest.json>)
- 원래 기록: `SCOPED_BASIC_EDITOR_IMPLEMENTED_AUTOMATED_2026_10_24`

</details>

<details id="g120">
<summary>G120 · 글자·문단 대화상자의 오래된 적용 대상 거절</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 열린 일반 글자/문단 모양 창에서 문서·버전·선택·편집기 변경 감지. 입력값/취소 유지 및 문서/history 보존. 중첩 기본 탭 간격 자체 변경 뒤 부모 문단 적용은 허용.
- 다음 작업: 기록된 세부 구현·자동 검사만 완료. 한글 직접 비교와 상위 기능 전체 문맥 검수는 남음.
- 상위 항목: [B096](<07-formatting-and-styles.md#b096>) 글자 모양
- 근거: [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/fourth/manifest.json>)
- 원래 기록: `SCOPED_BASIC_EDITOR_IMPLEMENTED_AUTOMATED_2026_10_24`

</details>

## 함께 보는 기능

- [본문 편집·입력·선택·찾기](<06-editing-and-selection.md>)
- [쪽·구역·용지·배경](<09-pages-and-sections.md>)
- [화면·메뉴·작업 창·단축키](<12-ui-and-shortcuts.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
