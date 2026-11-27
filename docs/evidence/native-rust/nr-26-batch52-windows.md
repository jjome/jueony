# NR-26 52차 Windows 실행 근거

원래 동결 `6ece91145e6d8c3d9a01a9508d9845b146e29b63`의 일반 전체 타입은 종료 0이었다. 격리는 종료 101이었다. G113 시험 `window_body_font.rs:774`의 좌표 두 곳에서 E0277, G099 `window_footnote_test.rs:968`의 캡처 클로저에서 E0308이 나왔다. 원시 `build/nr26/batch52/type-isolated.log` SHA-256은 `BEF9046FB548CFDC58541C572BE2B713651659C6B997076EA85411063E4ACFF2`다.

시험 전용 교정 및 실행 소스 `e1ca498cff3b45d60174b1284f284ed38f0751ad`, 트리 `99fdf6a27f28a517376d825f833b1aa2e4c27ab2`, 아카이브 SHA-256 `571740FF63DA88CBD747775F961AACC66BDEF528C3E61E19996EC7205DFF9A30`. 좌표는 기존 시험처럼 u32로 묶었고, 폐기 루트는 비캡처 워커 안에서 다시 읽었다. 제품 코드와 소유·보호 단언은 유지했다.

공식 257패치 `ccf528d99a449241`에서 Windows GNU `--release --locked --offline --jobs 1` 일반 및 격리/루프백 전체 타입과 격리 앱 단일 링크가 모두 종료 0이었다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 exact | 20 | 3 |
| 기본 lib exact | 1 | 0 |
| 기본 N013 갤러리 파일 시험 | 3 | 0 |
| 공식 래퍼 | 6 | 0 |

N023은 96·144·192 DPI 가시 트리 행에서 팝업의 모니터 작업 영역을 검사했고, 폭이 부족한 144 DPI의 숨은 트리에서 오래된 위치를 거절했다. N013 갤러리·단축키 실제 시험과 기본 파일 3건에서 승인 취소 및 범위, 대상 업무 보호, 승인 뒤 동명 선점 방지, 원본·설정 보존을 확인했다. N015 그림 쌍·단일 대조와 N021 Ctrl+Enter·B120 쪽 나누기는 독립 표적으로 통과했다. G038 중첩 양형식과 G113 기존 대표 글꼴 대조 및 공식 래퍼 5건도 통과했다.

| 실패 표적 | 최초 관측 |
| --- | --- |
| G099 혼합 각주 | `window_footnote_test.rs:1067`에서 실제 역방향 선택 `(6, 3)`, 기대 `(6, 4)`. 같은 이름의 대체 파일 거절까지 도달하지 않았다. |
| G113 HWP 대표 글꼴 | 보호·팝업 중 잠금·정상 적용·저장·Undo 이후 셀 제어 준비 중 `window_body_font.rs:761`의 보기 선택 지문에서 `InvalidEntry`. HWND 셀 클릭과 셀 내 명령 거절 단언 전이다. |
| 기존 스타일 사본 | `window_body_style.rs:3195`에서 대상 리소스 매칭 거절 뒤 스타일 수가 실제 0, 기대 1. 새 N013 JSON 갤러리 표적과 분리한다. |

기존 스타일 사본 FQN `window::window_body_style::tests::native_style_export_save_dialog_and_import_roundtrip`을 51차 소스 `8b5c086309e9f2790765936cae7f613c56a3c880`의 기존 격리 EXE에서 `--list` 확인 후 새 폐기 프로필로 한 번 재실행했다. EXE SHA-256 `D74BE323BCC57BD8B994D83D7FC4B1A15FDF8E853F5C5C496CEFE3C060C7A285`. 51차도 한 표적, 종료 101이며 같은 리소스 매칭 메시지와 0 대 1이 `window_body_style.rs:3101`에서 재현됐다. 추가 빌드 없이 실행했고 52차 합계와 별개다. 원시 `batch51-style-control/stderr.log` SHA-256 `5A9E8CE9BD3B398A1BA97CD46B417CC0E9E99678A6D96A0D08C772962118913A`.

원시 루트 `build/nr26/batch52-test-types`. Cargo와 정확 실행 명령은 command JSON, 실제 FQN·종료코드·개별 로그 지문은 다음 결과 목록에 있다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `8E4DB9BB3D3F5C51122F5CAEDE1D6B8A68DC6F92A47E0489F89C031F9EEC4565` |
| optional-default-lib.exe | `3D6B27F0702C61245F347DB1DEE9203B15C3CA03359B1E57780E63142CBAD3CC` |
| optional-gallery.exe | `68F6980B714090448AACB626C08E060AB37100726EEE260D3A4345B8F6BF7BD8` |
| optional-wrapper.exe | `CDA2AFDAB8979F2C7728A8AA38D610F8C9838F0A0338F57318A7B0574D3F7806` |
| app-results.json | `9ABC98E4D74312DF82EE018996281BA6B90CBCD29B5A49E140C1F3DB351C8048` |
| non-app-results.json | `AEF9D0DF527830B2B4226E191234CDD5E2BC111CE6B0810411B4AB98E6AFD8EA` |

a43c59f9 ZIP `F95A849E1E0729C5C7C768D05665042FCF5223B38ADA51E8ED00E6AE4E9BAE63`과 영수증, 이전 실패 로그를 포함한 경로 3,905개 및 기존 시료 경로 56개의 전후 SHA-256이 일치했다. 사용자 자료·계정, 실제 외부 API, 운영 설치, 한글 2024 및 물리 장치는 미실행이다.
