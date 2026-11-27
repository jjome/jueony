# NR-26 108차 Windows 첫 프레임 진단

107차 동결 `c229bf05b6759dbdd7588c83bb903cba7f676cc2`를 기반으로 `window.rs`만 계측했다. 동결 `08523760ef82a96e87fca06362451251efb5a8f9`, 트리 `85fdd2ae9d4ca96eff37c12af759fa1a97ff5090`. 창 소스 아카이브 SHA-256 `93cb89da0665c6950a45c2f78c6ef1ec6585d966acf777c1a9aca7379ddd5d7c`. 차이 SHA-256 `bb2c7bee203a0dcf1c8100de51660718f51a7d85b22e87e00f743d33cf9b10a1`. 계측은 동기 첫 프레임 구간의 현재 스레드에서만 기록하며 오류가 있을 때 HRESULT 숫자만 기록한다.

| 표식 | 위치 |
| --- | --- |
| F01/F02 | `InvalidateRect` 호출 전/후 |
| F03/F04 | `UpdateWindow` 호출 전/후 |
| F05/F06 | `first_frame` 참/거짓 선택 |
| F07/F08 | 저장된 `paint_error` / `E_FAIL` 폴백 선택과 HRESULT |
| P01 | `WM_PAINT` 분기 진입 |
| P02/P03 | `BeginPaint` 호출 전/후 |
| P04/P05 | `Renderer::draw_in_viewport` 호출 전/후 |
| P06 | 렌더 반환 오류 HRESULT |
| P07/P08 | `EndPaint` 호출 전/후 |
| P09/P10 | `WindowState::paint` 반환 / `window_proc` 콜백 반환 직전 |

제품 수정 없이 107차와 같은 정규 258 `bc7528ec27af3a28`, Windows GNU release locked/offline/jobs 1, `rhwp.codegen-units=255`, 이전 폐기 소스의 절대 경로와 mutable target을 썼다. 기존 창 파일은 빌드에만 교체한 뒤 원래 SHA-256으로 복원했다. 공식 258 매니페스트 SHA-256은 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`이다.

빌드 종료 0, 2분 27초. 절대 소스 경로와 Cargo에서 엔진·래퍼 `fresh=true`, 진단 앱 `fresh=false`를 확인했다. 새 EXE SHA-256 `04e11f02f9c286b988f831d59719e378a485d3c25ad1689981b470a6306ea97e`. 공식 258과 폐기 사본 각각 2,118개 파일, 105·107차 이전 원시 및 EXE 220개가 전후 동일했다.

## 실제 실행

각 실행 전 폐기 Known Folder와 기관 정책 환경 미설정을 확인했다. 두 행렬은 동일 합성 HWP SHA-256 `01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee`, 같은 15개 동반 파일과 143/187자 ASCII 실행 파일 경로를 사용했다. 각 길이에서 빈 입력/합성 HWP, 예상 제목 직후/1,500 ms 지연 닫기를 조합해 조합당 3회씩 실행했다. 구형 EXE 대조는 별도 폐기 디렉터리에서, 같은 길이·스케줄로 순차 실행했다.

| 실행 | 143자 | 187자 | 시간 초과 |
| --- | --- | --- | --- |
| 108차 첫 프레임 계측 EXE | 12/12 종료 0 | 12/12 종료 0 | 0 |
| 107차 보존 EXE 동시기 재검 | 12/12 종료 0 | 12/12 종료 0 | 0 |
| 107차 원래 기록 | 12/12 종료 0 | 2/12 종료 0, 10/12 `0xC0000409` | 0 |

새 실행 48회 모두 시작·예상 제목·닫기·프로세스 종료를 관측했다. 모든 108차 실행의 동기 순서는 `F01/F02/F03/P01/P02/P03/P04/P05/P07/P08/P09/P10/F04/F05/04H`로 동일했다. `UpdateWindow` 호출 중 `WM_PAINT`가 한 번 진입했고, 렌더러와 `EndPaint`가 반환한 뒤 콜백이 반환했다. `first_frame=true`로 종료했다. `P06`, `F06`, `F07`, `F08`은 한 번도 관측되지 않아 최초 실패 HRESULT와 폴백은 미확인이다.

이번 두 행렬에서는 실패를 재현하지 못했다. 107차 보존 EXE도 이번에는 모두 정상 종료했으므로 추가 표식이 실패를 없앴다고 결론 내릴 수 없다. 이전에 확인한 `04G` 이후부터 `04H` 전까지의 실패 경계가 현재 유효하다. 실패 함수와 제품 수정은 확정하지 않았다.

| 증거 | SHA-256 |
| --- | --- |
| 108차 Cargo 원시 | `72dc8d559f10da125c4cd918b0eb9869b42b055564b6837203cb61788c8a3f12` |
| 108차 개별 결과 | `85f2a31ba88b023e972e36f614e338d549a36c57a36a34bb57b03cdf609e4810` |
| 108차 실행 기록 및 stdout/stderr 지문 | `37bea57c28ee7cecc789ebfa85667ba1c9dd3d2c8f4c3d4a9fddad132cdf19ec` |
| 108차 페이로드 전후 | `0cfb7bd9157664a6754416ece65e290df62e81d4d08eaa06f4989c70b6c661c8` |
| 107차 보존 EXE | `e5480f4d1e5ad22bdc3d0230d80ca3be1398f57ec77a38d245ee5292dc9946e0` |
| 107차 동시기 재검 개별 결과 | `bd4fc61fd968b072e81c890ad45e4230d4b323f30c62baeb31af8dc4d468688a` |
| 107차 재검 실행 기록 및 stdout/stderr 지문 | `ba3867794af82298fb5fe1228dce7e16fd5d34569543d90a4350d29f3ef604a1` |

원시 경로는 각각 `build/nr26/batch108-startup/runs`, `build/nr26/batch108-control/runs`다.
