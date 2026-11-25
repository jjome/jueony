# NR-22 N033 구본 근거 제외 검증

기준 `b5f3adc468fe2330417a969bd139b6ec8d73d518`, 후보 `f33b609336b7fabc5e99c1ac1ca83225fe15db4b`. 같은 제목과 검색어를 가진 HWP 구본과 HWPX 최신본에 서로 다른 신청 마감일을 넣었다. 테스트 추가 후 제품 코드를 수정하기 전에는 구본만 선택한 최신 질문과 판본 미지정 질문이 모두 구본 날짜를 반환했다. 후보에서는 둘 다 인용 0건이며, 최신본과 명시적 구본 요청을 포함한 답변 가능 사례 3건은 모두 기대한 첫 인용을 반환했다. 전체 색인 코퍼스 하니스 9건 통과, 3.27초.

## 검색 경계

본문 판본 메타데이터에 구본·폐기·대체 상태가 명시된 선택 자료를 최신 질문과 판본 미지정 질문의 인용 후보에서 제외한다. 명시적 과거 판본 질문은 기존 점수와 구본 우선순위를 적용한다. 판본 표시가 없는 자료는 기존 근거 기준으로 평가한다. 정확 문자열 검색과 선택 코퍼스의 검색어 가중치는 유지한다.

이 시험에서 무답은 질문 검색의 인용 목록이 비어 있다는 뜻이다. 합성 파일의 연결 자료 선택, 질문 색인과 인용 읽기를 독립 하니스에서 검사했다. 실제 제품의 Win32 선택 자료 창, 답변 생성·표시, 모델 요청·전송 동의, 실제 계정·키 및 외부 네트워크는 미실행이다.

## 비교 명령과 로그

Windows GNU Rust 1.93.1, 공식 256패치 엔진 캐시. `build/n033-retired/build.ps1`은 현재 래퍼·앱 라이브러리와 `native_rag_corpus` 실행 파일을 오프라인으로 빌드한다. 수정 전은 기준의 검색 코드에 신규 회귀 사례만 더한 상태에서 단일 필터를 실행했다. 수정 후는 후보의 검색 코드와 최종 회귀 기대값으로 다시 빌드해 코퍼스 전체를 실행했다.

```powershell
& ./build/n033-retired/build.ps1
$p = (New-Item -ItemType Directory -Force build/n033-retired/profile).FullName
$env:TEMP = $p
$env:TMP = $p
# 수정 전 빌드
& ./build/n033-retired/n033.exe --exact native_question_no_answer_distinguishes_identical_amounts_and_related_documents --nocapture --test-threads=1 2>&1 | Tee-Object build/n033-retired/before.log
# 후보로 다시 빌드
& ./build/n033-retired/build.ps1
& ./build/n033-retired/n033.exe --nocapture --test-threads=1 *> build/n033-retired/after.log
```

| 로그 (`build/n033-retired/`) | 결과 | SHA-256 |
| --- | --- | --- |
| `before.log` | 종료 101, 오탐 2건 재현 | `c1dc3f8e7a53d58bb02926dcc2ab00bbf5ac3f5b6e40ad7639e713815b5bbd0a` |
| `after.log` | 종료 0, 9건 통과, 해당 오탐 0건 | `e69266cd036967566a7a6f098144f34245772f8d97bc6bb6d01977146eed985f` |
