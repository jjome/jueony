# NR-26 107차 Windows 시작 구간 진단

105차 진단 `94f32bb89bf8f0a758b85672aa206f0433ad8282`에 44d만 적용했다. 동결 `c229bf05b6759dbdd7588c83bb903cba7f676cc2`, 트리 `26c653f5942c5c5c30306bd55e6d6951641eafc3`, 44d 원시 SHA-256 `6fcac97e11b8fe57f59fa87e9659b9750841909a8cbb740a47fc464ef4713a48`. 적용 검사와 적용 모두 종료 0. `window.rs`에 stderr 표식 여덟 줄만 추가했다. 44a/b/c 원본과 [105차 기준 결과](nr-26-batch105-startup.md)를 보존했다.

| 체크포인트 | 정확한 위치 |
| --- | --- |
| 04A | `WindowState` 할당 후, `GetModuleHandleW`와 창 클래스 등록 전 |
| 04B | `RegisterClassW` 성공 후, `CreateWindowExW` 호출 전 |
| 04C | 창 프로시저가 `WM_NCCREATE` 분기에 진입한 직후, `CREATESTRUCTW` 읽기 전 |
| 04D | `CreateWindowExW` 반환 직후, 성공/오류 분기 전 |
| 04E | `Window::create` 성공 반환 후. 메뉴 설치, TSF 연결, 접근성 연결 시도 이후 |
| 04F | 최근 문서·보기 프로필과 문서 탭 초기화 시도 후, `ShowWindow` 호출 전 |
| 04G | `ShowWindow` 반환 직후, `draw_first_frame` 호출 전 |
| 04H | `draw_first_frame` 성공 반환 직후, 초기 문서 열기와 채팅 창 복원 전 |

빌드는 105차 폐기 소스의 절대 경로와 Windows GNU 최적화 release, locked/offline/jobs 1, 기존 단일 mutable Cargo target을 썼다. 빌드 중에만 창 파일을 동결본으로 바꾼 뒤 원래 SHA-256을 복원했다. 별도 원시 폴더에 새 EXE만 보관했다. 공식 258 `bc7528ec27af3a28` 매니페스트 SHA-256은 `d7bc87b768f4564cd515e2c1bd19cb04301813a932e59514595370046a5a88f2`이다.

첫 빌드는 Cargo 종료 101이었다. 공유 캐시에서 `rhwp`가 `fresh=true`로 반환된 뒤 래퍼의 첫 오류는 `cell_endnote_view.rs:2:5`에서 `serde_json`의 `StableCrateId` 충돌이었다. 이후 `serde` 충돌도 기록됐다. 첫 stderr SHA-256은 `d92d2f82f0dd4cafc954c0f32e69fec6eb61bff64a44d9bd4c961c689d30755d`. 재시도에서는 rhwp에만 별도 `codegen-units=255`를 주고 같은 소스와 release 최적화 수준을 유지했다.

재시도 최적화 빌드는 14분 18초 후 종료 0. 엔진·래퍼·앱은 각각 `fresh=false`였고 Cargo 절대 소스 경로를 확인했다. 동결 아카이브의 4,298개 파일을 컴파일 경로와 대조해 모두 일치했다. 공식 258과 빌드용 사본은 각각 2,118개 파일의 전후 SHA-256이 일치했다. 이전 105차 EXE와 원시를 포함한 103개 파일도 전후 일치했다.

## 실제 시작과 종료

빌드 전과 실행 직전에 AppContainer 폐기 Known Folder, 비어 있는 Jueony 폴더 상태와 기관 정책 환경 미설정을 확인했다. 빌드 성공 직후 첫 행렬은 PowerShell이 이전 JSON과 새 ordered dictionary를 같은 방식으로 비교하지 못해 프로세스 실행 전 중단됐다. 파일 이름별 SHA를 직접 비교하도록 하네스만 교정하고 같은 EXE로 새 `runs2`를 실행했다. 두 ASCII EXE 경로는 143자와 187자이며, 각 15개 동반 파일은 105차와 같은 SHA였다. 행렬 전후 32개 페이로드 항목과 합성 HWP SHA-256 `01fa85048a4095d8e62c82d70085a5d1e986186c06fa115199b156fdf73e79ee`를 대조했다.

| 경로 / 시작 입력 | 예상 제목 직후, 3회 | 예상 제목 1,500 ms 후, 3회 |
| --- | --- | --- |
| 143 / 빈 시작 | 종료 0 세 번 | 종료 0 세 번 |
| 143 / 합성 HWP | 종료 0 세 번 | 종료 0 세 번 |
| 187 / 빈 시작 | `0xC0000409` 세 번, 닫기 요청 세 번 | `0xC0000409` 세 번, 닫기 요청 0 |
| 187 / 합성 HWP | `0xC0000409` 두 번, 정상 1회 | `0xC0000409` 두 번, 정상 1회 |

실제 시작 24회, 시작 예외·시간 초과·표식 누락 0회. 정상 14회는 모두 `01/02/02A/03/04/04A/04B/04C/04D/04E/04F/04G/04H/05/06/07`을 기록했다. 실패 10회는 모두 `04G`가 마지막이며 `04H`에 도달하지 않았다. 실패한 HWP 4회는 HWND만 관측됐고 예상 문서 제목은 0회였다. 실패 10회 중 7회는 닫기 요청 없이 종료됐다. 187자 경로에서 간헐 정상도 관측됐으므로 보편적인 길이 임계값은 확정하지 않았다.

실패 구간은 `ShowWindow` 반환 뒤부터 `draw_first_frame` 성공 반환 전까지다. 이 순서에서는 초기 HWP 열기까지 도달하지 않았다. 최초 프레임에는 `InvalidateRect`, 동기 `UpdateWindow`와 `WM_PAINT`, 저장된 `paint_error` 또는 `E_FAIL`을 선택하는 경로가 있다. stderr에는 표식 외 오류가 없었고, 실행 시작 예외도 없었다. 따라서 첫 HRESULT와 `E_FAIL` 폴백 도달은 미확인이다. `0xC0000409`는 관측한 프로세스 종료 상태다.

다음 작은 진단 후보는 현재 경로의 동작을 유지하면서 `InvalidateRect` 후, `UpdateWindow` 진입·반환, `WM_PAINT` 진입·반환, 그리고 이미 저장된 `paint_error` 및 `E_FAIL` 폴백 선택만 정수 표식으로 구분하는 것이다. 동기 페인트 내부 종료와 오류를 반환한 뒤의 정리 경로를 구분할 수 있다. 이번 기록으로 특정 렌더러 호출이나 제품 수정은 확정하지 않았다.

## 증거 지문

| 증거 | SHA-256 |
| --- | --- |
| 44d 동결 아카이브 | `73745b4943f4e95bd693010fc9bd025527b8eee2eb0e3c485cf10d8f8657f35b` |
| 실제 절대 소스 인벤토리 | `c5e9cae49f2c9e032773b6ad90682a765d72b791747523613df2d9b3e56c42d0` |
| 최적화 재시도 Cargo 원시 | `9c90e553bd60697a8750df5dc28e26c108321c0231d42f1eeeecc8857f94d858` |
| 새 44d EXE | `e5480f4d1e5ad22bdc3d0230d80ca3be1398f57ec77a38d245ee5292dc9946e0` |
| 24회 실행 결과 | `092b8204fdaefd03efae41cf3275d2b520bfb09c0b0228c066e33ef6df04aa22` |
| 실행별 stdout/stderr 지문 포함 원시 | `4e39d6f7d2432df675efa1eeae9a957f4e4f32f06d26af2c21a60193f70629ef` |
| 페이로드 전후 | `fcf173b97e35fe1c5e3424a18b3d7e8967d8644a9efc671a9c3d5e466af7c067` |
| 최초 행렬 하네스 오류 | `1928ea50bfac574f71a0fe42418e4e4b05c5a7f8ea8346ff782ba82afbe58128` |

최초 빌드와 동결 원시는 `build/nr26/batch107-startup`, 별도 빌드 재시도와 새 EXE는 `build/nr26/batch107-startup-retry`, 실제 실행 원시는 그 아래 `runs2`에 있다.

프로젝트의 `build/nr26/preserved-batch107-startup`에 최초 로그와 최종 실행, 진단 EXE 등 원시 110개를 보존했다. 통합 목록 SHA-256은 `7b705847598b7ccd61df1e3f4f9e721a154dd392a1ab6969909549fc476e92f9`다.

## 기존 진단 EXE의 직접 디버거 대조

같은 `e5480f4d…` 실행 파일과 동반 파일 15개를 별도 187자 ASCII 경로에 복사했다. 폐기 Known Folder 사전검사를 통과한 뒤 기존 LLVM LLDB로 빈 문서를 시작했다. 원본·복사본의 EXE 지문이 일치했다. 실행은 `0xc0000409`에서 중단돼 주 스레드 호출을 수집했다.

`Window::run`의 `UpdateWindow` → `window_proc` → `Renderer::draw_once` → `ID2D1Factory::CreateHwndRenderTarget` → `d2d1.dll` → `D3D11CreateDevice` → `amdxx64.dll` → `amdihk64.dll` 순서였다. 마지막 AMD 모듈에서 fail-fast 명령이 실행됐다. 이 실행은 드라이버 초기화 중 종료된 경로를 입증한다. 드라이버 내부에서 경로 차이가 발생한 이유와 CPU 렌더링 대조는 별도 확인한다.

원시는 `build/nr26/b107-owned-lldb/lldb.stdout.log`에 있다. SHA-256 `3fe364cd86e2398d3b70cce23ceb3bd4bb53ca2b7db13258ccd2d1a6951b0b79`.

## 독립 Direct2D 타깃 대조

앱의 문서·프로필·레이아웃 없이 Win32 창에서 `CreateHwndRenderTarget`, `BeginDraw`, `EndDraw`만 호출하는 소형 진단을 빌드했다. 두 ASCII 경로에 같은 진단 EXE를 복사해 같은 창 크기, 작업 디렉터리, 즉시 그리기에서 타깃 유형만 인자로 바꿨다. 각 조건을 세 번 실행했다.

| 실행 파일 경로 | 기본 타깃 | 소프트웨어 타깃 |
| --- | --- | --- |
| 143자 | `EndDraw` 성공 3/3 | `EndDraw` 성공 3/3 |
| 187자 | 타깃 생성에서 `0xC0000409` 3/3 | `EndDraw` 성공 3/3 |

별도 진단에서도 문서 처리 전 같은 종료 상태가 재현됐다. 187자 경로에서 소프트웨어 타깃의 첫 그리기와 정상 프로세스 종료를 확인했다. 편집기 제품의 전체 시작·입력·렌더링 성능은 별도 시험 범위다. 원시는 `build/nr26/b107-render-probe/results.json` SHA-256 `5c7bbdd62a0e28885c289c8565e5ca8e1fc8faf979e04289223ac5debcad6aef`, 진단 EXE SHA-256 `7a1a00b36573f0b9830fad465b31bdd24331e319948d703a3619d98a200a8c75`다.
