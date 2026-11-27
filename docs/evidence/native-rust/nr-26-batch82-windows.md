# NR-26 82차 Windows 검수

**지정 7건 중 6건 통과.** 승인 제품 `5143ab128885d144476e2db2342aed46acb7c8af`, 동결 소스 `8022ec949a97ced029a3aee6a1662d25843006c9`, 트리 `61db8fce3e461abb39d7a1771c00491ec1d60f19`. 공식 rhwp 257 `ccf528d99a449241`, Windows GNU release offline/locked/jobs 1. 80차 교정의 컴파일 `target`을 단일 슬롯에서 재사용했다. 일반·격리 전체 타깃 타입 검사는 모두 0. 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests`로 한 번 링크해 종료 0. Cargo는 `fresh=false` 및 82차 `product/apps/editor-native/src/main.rs` 절대 경로를 기록했고, 새 EXE 사본의 SHA-256이 Cargo 산출물과 일치했다.

| 그룹 | 통과 | 근거 |
| --- | ---: | --- |
| 격리 HWND | 4/4 | G114 전체 표와 Undo, HWP 사각형 복사·붙여넣기 및 잘라내기·재열기, 합성 WinHTTP A009 스타일 이름 변경 |
| 나머지 격리 EXE 표적 | 2/3 | 비GUI 할당 한도와 Windows 이동 가능 메모리 왕복 통과. 창을 만드는 A009 합성 승인·readback 표적은 초기 프레임에서 실패. |

7개 모두 등록된 전체 이름으로 `--exact` 1건을 실행했다. WinHTTP 표적은 `--ignored`를 사용했다. `a009_synthetic_style_rename_approval_readback`는 승인·readback 단계 전에 `src/window.rs:152:33`에서 `HRESULT(0x80004005), Direct2D did not draw the initial page.`로 종료 101이었다. 지정 HWND WinHTTP 시험은 별도로 종료 0이었다. N016은 지정 범위에 없었다.

재사용 실행기에 남아 있던 비지정 일반 lib 호출은 Cargo가 `unexpected argument '--lib'`로 거절했다. 컴파일·링크·시험 실행은 없었다. 최초 stderr를 보존했다. 지정 격리 링크는 한 번만 수행했다. 합성 시료 62개와 이전 원시 자료·보관 EXE 204개의 SHA-256은 실행 전후 일치했다.

통과한 표 조각 `2c93fd90e`와 사각형 조각 `fe02cc455`를 로컬 `main`에 반영했다. 격리 WinHTTP와 별개로, A009 일반 앱의 비GUI 승인·재읽기 표적을 같은 동결 소스에서 다시 실행한다. 최초 검수 파일 70개를 `build/nr26/preserved-batch82-verification`에 지문 대조 후 보관했다.

원시 경로 `build/nr26/batch82`. `results.json`에 전체 등록명·명령·실행 건수·종료 코드와 stdout/stderr 지문을 기록했다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `bd81c5aa82f0ca26ab263dcad6cb567b47d50d815c02f9ab5785409fc42f10e6` |
| 결과 JSON | `b5f61c73e98909418883b0d1cf98d2efb2a4db470735d13fccd03cf7d78a7a99` |
| 격리 앱 EXE | `334ab30b6cdff9923a48535f8a5049359e6c7865fc60dc2efa2b653abf7191d9` |
| 최초 A009 단위 실패 stderr | `b0ff216a20e9d81cb3aec03ea80fbcd3c818782b9debfd64088618f34063d9c9` |
| 일반 전체 타입 로그 | `1e2b512c8fd7317764130655672a44f24385be80b970c4f0cb8fb4357286ec24` |
| 격리 전체 타입 로그 | `4fe722157f569232c349f45aa3aa73432fea20bc3ba2dd454fcc45e53b5ad773` |

## A009 일반 앱 후속

같은 동결 소스의 일반 앱 `--bin jueony-editor-native`를 Windows GNU release offline/locked/jobs 1로 링크해 종료 0이었다. Cargo의 `fresh=false`, 빈 기능 목록, 82차 `product/apps/editor-native/src/main.rs` 경로를 대조했다. `agent_review::style_rename_tests::a009_synthetic_style_rename_approval_readback` 비GUI 구성을 `--exact`로 1건 실행해 종료 0과 빈 stderr를 확인했다. 최초 격리 실행 결과는 6/7이다. 격리 WinHTTP 통과와 일반 앱 승인·재읽기 통과에 근거해 문단 스타일 소유자 `803e537f8`을 로컬 `main`에 반영했다. 제품·래퍼 트리가 동결 소스와 일치한다.

일반 EXE SHA-256 `8d55d8f9e746aa3150fb2b1fa36e4e6ec4fd1f61431e74923a95dd88563f89db`, `style-ordinary/result.json` SHA-256 `a043b1b28af0517c352be047ff7d0c4fc32efba2ea95615def0cdd25e2695cd4`. 최초 실행기·로그·격리 EXE를 포함한 기존 64개 파일의 SHA-256은 후속 전후 일치했다. 루트 보관본은 최초와 후속을 포함해 84개다.
