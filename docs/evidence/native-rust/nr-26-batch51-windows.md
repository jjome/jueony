# NR-26 51차 Windows 실행 근거

최초 고정 소스 `6fe99bdbbbdb763637a5a1c9fbf444c6a788ee5e`에서 일반 전체 타입 검사는 0이었다. 격리 전체 타입 검사는 `window_work_tree.rs:398` 및 `:525`에서 시험의 `GetWindowRect` import가 빠져 E0425 두 건으로 종료 101이었다. 최초 로그 `build/nr26/batch51/type-isolated.log`의 SHA-256은 `F64ABA1B45F9D54F5D825217B70C137E1202637CC62E9CD23F1277C827C624BC`다.

시험 함수의 Win32 import만 고친 커밋 및 실행 소스 `8b5c086309e9f2790765936cae7f613c56a3c880`, 트리 `da92de2852f29809d7af884469245387fa677db4`, 아카이브 SHA-256 `7B02BFC42BB0B14EA78EC8B6B0B6973B52DE2FC433D6A6319B4008053005CFE1`. 시험의 팝업·보호 단언과 제품 코드를 유지했다. 공식 257패치 `ccf528d99a449241`의 준비 엔진과 Windows GNU `--release --locked --offline --jobs 1`로 일반·격리 전체 타입, 래퍼 시료 생성, 단일 앱 링크 및 개별 합성 프로필 실행을 순차 수행했다.

| 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 일반·격리 전체 타입 검사 | 2 | 0 |
| G038 공식 래퍼 시료 생성기 | 1 | 0 |
| 격리 앱 exact | 17 | 2 |
| 기본 lib exact | 2 | 0 |
| 공식 래퍼 exact | 14 | 0 |

단일 앱 링크는 종료 0이다. 생성기는 기본 래퍼 `--lib`, `rhwp::nested_cell::tests::g038_export_nested_order_fixtures --exact --include-ignored`로 한 건을 실행했다. 정상·보호 각 파일을 읽기 전용으로 만들었으며 격리 앱 실행 뒤 SHA-256이 그대로였다. G038 중첩·평면 양형식 메뉴, 래퍼의 중첩·평면, N029 정렬 보고, N015 그림 쌍·단일·사각형, G091 DirectWrite·복구, N031 localhost, N009 HWP SUM 및 G113 래퍼 HWPX/비라틴 HWP 대조가 통과했다.

- N023 `workspace_work_tree_opens_protected_hwp_hwpx_and_rejects_old_rows`는 101. 첫 실패는 `window_work_tree.rs:540`의 144 DPI 트리 행 선택이다. 이 배율의 팝업 위치 관측 전 중단했다. 기본 트리 제어는 통과했다.
- G113 `g113_representative_menu_adds_verified_hwp_latin_run`은 101. 잠긴 업무와 팝업 도중 잠금, 정상 허용·같은 형식 재열기, Latin 슬롯·인접 run, 한 단계 Undo와 원본 확인은 통과했다. 이후 별도 합성 HWP 셀 클릭에서 `cell_view_active()`가 거짓이었다(`window_body_font.rs:737`). 셀에서 글꼴 명령을 거절하는 후속 단언은 실행되지 않았다.

| 새 시료 | SHA-256 |
| --- | --- |
| nested-order.hwp | `5EFDA69960CAB149F608A94C0224F3407351C6FDA5CB3157E421D7FBDDBDC08A` |
| nested-order-protected.hwp | `314C6FB7C0DCE4B4E68E2ED5303AD9BB4D9BCAB3FF466E1242052048DC671E7A` |
| nested-order.hwpx | `D877D435E6A8CA3BFA8A818FAAD2ACDDB42D1D6FF175400C913562A2B7547C5D` |
| nested-order-protected.hwpx | `B4922FCD190CAFE6253D8B49077C0AF1BD3E6362708B15A8D51C0BD04E5D2FEB` |

실행 경로 `build/nr26/batch51-popup-import`. 정확 등록명·명령·종료 코드·로그 지문은 `app-results.json`, `non-app-results.json`, `nested-export-command.json` 및 각 빌드 command JSON에 있다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `D74BE323BCC57BD8B994D83D7FC4B1A15FDF8E853F5C5C496CEFE3C060C7A285` |
| nested-export-wrapper.exe | `6A84A387ED40E54775DD038B92C1360547967332D05EC8A8332F065C3D75379B` |
| optional-default-lib.exe | `27731406A509B0A2D004567C30CC72C43C02632D069653C86C798206E4F3EDFF` |
| optional-wrapper.exe | `DF8E3D6FB838CED1F33AFFB3F7682A6C9BCA6A163A8700D167E1313A72A0B902` |
| app-results.json | `FD7457D57B964F0EA874846A283BAD21B91A4B9F7F048531AB3F26ED52587B77` |
| non-app-results.json | `7EBC2E865F84E961AF09CA5E8687ED1669CF2AE484EE354CB8AAB2831DCA23EC` |

전후 경로 3,727개와 기존 시료 경로 52개, 신규 시료 4개의 지문이 일치했다. 50차 최초 실패 로그, e2 ZIP, a43c59f9 ZIP `F95A849E1E0729C5C7C768D05665042FCF5223B38ADA51E8ED00E6AE4E9BAE63` 및 영수증 `C8FFDBB47A9FD17DA94BC09383EC88ADAF3D01740A0CACD58EA2E1E6AE2349F9`를 포함한다. 합성 문서와 폐기 프로필, localhost에서 검증했다. 운영 설치, 한글 2024, 실제 계정·외부 API 및 물리 장치 검수는 미실행이다.

프로젝트 작업 폴더의 `build/nr26/preserved-g038-nested-51`에 새 중첩 시료 네 개와 `sha256.json`을 보존했다. 감독 검수에서 위 지문의 시료 생성기 EXE로 G038 양형식, G113 두 표적, N009 합성 SUM을 개별 재실행해 모두 통과했다.
