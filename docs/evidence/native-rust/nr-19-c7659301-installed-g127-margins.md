# NR-19 G127 정규 설치 미리보기 및 PDF 여백

제품 `c76593013ef699c66c6ce575d895b91187387525`의 오프라인 키트를 공식 PowerShell 설치기로 작업트리 아래에 설치했다. 설치 전·후 매니페스트 SHA-256 `03b68f4f20aa9f48a74120a845793f02d9229d441c485ac31eefba9396d06813`, GUI `410463a636b9eb7073fc3380d85397c68612befa29f3f686134ca9464dd2bd5f`, CLI `bf8c0b68d0444700f2f190f4afb4e23403401677e4b2cddb55f2073e0e5d5730`을 대조했다. 합성 5쪽 Letter 가로 HWP/HWPX를 서로 다른 비어 있는 폐기 Known Folder에서 열었다. 로그에 두 프로필의 다른 지문이 남았다.

## 통과한 범위

설치 앱의 소유 범위·순서·미리보기·저장 창에서 홀수와 역순, Letter 가로, 12.7 mm를 선택했다. HWP와 HWPX의 2쪽 미리보기에서 첫 장은 문서 5, 3쪽, 둘째 장은 문서 1쪽이었다. 저장 취소 후 출력이 없음을 확인하고 2쪽·4쪽 PDF를 각각 새 경로에 저장했다. 4쪽 미리보기는 문서 5, 3, 1쪽을 표시했고 용지와 여백 선택을 유지했다.

| 모드 | 독립 Poppler 검사 | 양형식 공통 PDF SHA-256 |
| --- | --- | --- |
| 2쪽 | 792×612pt 두 장, 첫 장 왼쪽 5/오른쪽 3, 둘째 장 왼쪽 1/오른쪽 빈 슬롯 | `667c30eceb2c5b15bcb224911656da43d6c5c2fa9d22d84172c787d234360905` |
| 4쪽 | 792×612pt 한 장, 좌상 5/우상 3/좌하 1/우하 빈 슬롯 | `edbae4189c8018919026bef6bc727aad233deaa11e21b81eff65dafb39b774be` |

배치 행렬은 네 면 36pt(12.7 mm) 여백과 12pt 간격에 일치했다. 72 DPI 렌더에서 네 면과 마지막 슬롯에 표식이 없었다. PDF의 PAGE 표식은 렌더 PNG에서도 확인했다. HWP 원본·입력 사본 해시 `db61f6acdec93cc7f273d8559e8e0b07ff85a720bf8bd820da0afe14eb2776cb`, HWPX `4da41a55df3539c55b28d7b5969a894643360bc2927c56a311dfc0825fd2b4ba`는 모두 유지됐다.

## 종료 실패

이 절은 최초 관측을 기록한다. 아래 대기 방식 대조와 전체 재검수에서 정상 종료 기준을 통과했다.

PDF 검증과 별개로 정규 종료 기준은 실패했다. 소유 주 창으로 `WM_CLOSE`를 보냈을 때 두 형식 모두 실제 프로세스 종료 코드 `2170`을 반환했다. 파일 메뉴 **창 닫기** 재시험에서도 양형식이 `2170`을 반환했다. HWP 대조군은 문서만 열고 파일 메뉴로 닫으면 코드 `0`, 미리보기 첫 장을 그린 뒤 저장 없이 닫으면 `2170`이었다. 따라서 이 환경에서 재현하는 데 PDF 저장은 필요하지 않았다. 원인과 일반 Windows 환경 재현 여부는 확인하지 못했다. 실제 프린터와 스풀러, Rust 전체 링크는 미실행이다.

## 재현과 원시 증거

작업트리의 무시 경로 `build/g124/g127-installed-4506e517`에 원시 문서, 설치, PowerShell 실행기, PDF, PNG와 로그가 있다. 매 실행은 새 폐기 Known Folder와 새 결과 디렉터리를 지정한다. `run-installed.ps1`에 `-SourceRoot`, `-InstallDirectory`, 위 제품의 `-ProductCommit`과 `-PackageSha256`, `-Format hwp|hwpx`, `-ScratchDirectory`를 전달한다. 대조군 스위치는 `-FileMenuClose -CloseOnly` 또는 `-FileMenuClose -PreviewOnly`다. 설치 검수기가 종료 코드에서 멈추면 `verify-pdf.ps1 -TwoUp <preview-2.pdf> -FourUp <preview-4.pdf>`로 결과를 별도 검증한다.

| 원시 파일 | SHA-256 |
| --- | --- |
| `c7659301-final-hwp.log` | `ff4ea2173d7de85bc3c968f0ead0b0e5cb4ba472eb8c4ecb8da539bac740f881` |
| `c7659301-final-hwpx.log` | `997f30e0e5d79b0fa3cb288e64923bbe818d085c11506eacad0fb0820734d0fb` |
| `c7659301-final-hwp-pdf.log` | `848248905a3f7484a79000ec0c918f4bb4a8eeffae7e6829e96d44d5690e9d80` |
| `c7659301-final-hwpx-pdf.log` | `d48eeae9345c41af7cf4ce7d107d20b68a9365a999499c61eaaf3ad0d60813fa` |
| `c7659301-menu-hwp.log` | `08eea922f2d8753b42954ad80d88aeb2c36d8869435500ff222c24a19a9df933` |
| `c7659301-menu-hwpx.log` | `8755ba59298443fa7ad4930a47a9135d4c0dab96e94d78fad48a8affe8b06757` |
| `c7659301-control-hwp.log` | `f43ba34bb842e34087a5589acf56d7e1ccf3950cf038493d8d6e0eb6b0f5445d` |
| `c7659301-preview-hwp.log` | `3e6cef8cef0b19e252380f090a59727e27f8160d65314cd103380364a9f2b612` |

## 종료 대기 방식 대조와 재검수

같은 최소 드라이버, 합성 HWP, 별도의 비어 있는 폐기 Known Folder에서 설치 제품 `c76593013ef699c66c6ce575d895b91187387525`와 `b3d52ebc01b7e73cd47c9a6aec125428bd99981a`를 대조했다. 순서는 범위 취소, 다시 진입, 홀수·역순, 첫 미리보기 완성, 미리보기 닫기, 정확한 주 창에 `WM_CLOSE`였다. Win32 `IsWindow`로 닫힌 미리보기와 살아 있는 주 창을 확인하고 주 창 파괴와 프로세스 종료를 차례로 기록했다. 종료가 확인된 후 .NET `Process.ExitCode`와 같은 프로세스 핸들의 Win32 `GetExitCodeProcess`를 각각 읽었다. 모든 아래 대조에서 두 판독값이 일치했고 강제 종료 경로는 호출되지 않았다.

| 설치 제품 | `WaitForExit(20)` 반복 | `HasExited` + 20 ms 간격 | 작업 17 기존 드라이버 |
| --- | --- | --- | --- |
| `b3d52ebc` | 2170 | 0 | 0, 136 ms |
| `c7659301` | 2170 | 0 | 0, 130 ms |

두 키트의 표에서 같은 비교 드라이버의 캡처 설정도 각 행 안에서 고정했다. `b3d52ebc`는 상속 stderr, `c7659301`은 캡처를 사용했다. 별도의 캡처 실행에서 두 키트의 stderr에는 동일한 D2Coding 대체 글꼴 경고만 있었다. 2170은 .NET 판독 오류가 아닌 이 호스트에서 실제로 관측한 코드다. 재현을 가르는 조건으로 검수기의 동기 대기가 확인됐다. 해당 대기에서 Windows가 2170을 반환하는 내부 원인은 확인하지 못했다.

두 제품 사이의 `print_raster.rs`는 동일하다. 완성된 미리보기는 작업자의 `JoinHandle`을 회수한 다음 표시된다. 작업자의 WinRT 아파트는 렌더 범위에서 초기화·해제된다. 대조 중 `WM_CLOSE`는 이미 미리보기 창이 사라진 뒤 주 창에 보냈다. 제품의 정상 메시지 루프는 `WM_DESTROY`에서 `PostQuitMessage(0)`를 사용한다. 미리보기를 완성한 뒤 닫는 경로에서 제품·WinRT 수명 변경을 뒷받침하는 차이가 확인되지 않아 제품 파일은 수정하지 않았다.

빌드 경로의 `run-installed.ps1`은 동기 대기를 없애고 제한 시간 내 `HasExited`를 폴링하도록 수정했다. `compare-shutdown.ps1`에서 `-PreviewOnly`가 동기 대기, `-PreviewOnly -PollOnly`가 폴링이다. 각 키트의 매니페스트 해시와 새 결과 폴더를 제공한다. `c7659301` 전체 HWP/HWPX 재검수는 `-PollOnly`로 2쪽·4쪽 미리보기, 저장 취소, 새 PDF, 792×612pt, 36pt 흰 여백, 5→3→1 및 빈 슬롯, 원본 해시와 종료 코드 0을 모두 확인했다. 두 PDF 해시는 위 최초 출력과 동일했다.

| 추가 원시 파일 | SHA-256 |
| --- | --- |
| `isolate-samewait-b3-hwp.log` | `514478f121e204648384599fd53b8326b15c78893da296732eb6fb4710921a8e` |
| `isolate-poll-b3-hwp.log` | `c9ac97bdfbe7e730dc80af0ed85cbcf6e90c499530f612f4aa58388883f6bd02` |
| `isolate-samenowait-c765-hwp.log` | `6dee1efb38865c803f000114c0778e6cdbef648af8ba8cebec2bad41cffbc0a3` |
| `isolate-samepoll-c765-hwp.log` | `f9d73fa6dc21839a7ddbe0f85ab6be8db0153a499ef5c8c4084900c30b1df9af` |
| `compare-original-b3-hwp.log` | `310c3f7657d683d79cef8a952766336289cf5800bc5996f2e4fcaa9115257a7a` |
| `compare-original-c765-hwp.log` | `d0d520496943d609c738a5560001840502c29f5d9bd11d71d2233d5cea287e63` |
| `isolate-fullpoll-c765-hwp.log` | `84e2035647daa53bce76cefc2241a8f9b1c46c21cb69dfec098492bd91fff752` |
| `isolate-fullpoll-c765-hwpx.log` | `2f2e96b77bd5480ca6f76fec3cb12dad626ae94c6de875553fa42bbae403b000` |
