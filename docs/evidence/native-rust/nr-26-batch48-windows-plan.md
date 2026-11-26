# NR-26 48차 Windows 검수 준비

기준 `e2b459cd6`에 B128 `6f5f27647 b7b086297 1104ce2c 910a80a2b`, G129 `e78b86f95`, N029 `bee1bdb95`, G038 증명 `e865899f6`를 순서대로 충돌 없이 적용했다. 준비 소스 `a29e8d1786cd951dd5ce2bb1dd3be5325dcd08da`, 아카이브 SHA-256 `cfb40a6ba6c56673b9fda26164d42110c62cf2845784f690150da4d288767f57`. 별도 확대 ref에서 시험 전용 G113 `07e831d51 70dde698b e1da813eb0cfacc9268483844017120bbc7b0a7b`만 추가했다. 최종 준비 소스 `351c059b266cbf092ea0dbdf3f8e11426ae8f558`, 트리 `2d2050fcec8c6f43c408ca58eff1087761e9cefb`, 아카이브 SHA-256 `f612f08049024a99c68ede9641dedc316f49c2d4c3d67748395fe2c9c9bcab6a`. 47차의 최초 raw 실패와 기존 키트·안정 시료·준비본을 포함한 3305개 경로를 보존 목록에 기록했다.

앱 후보 11건은 새 암호 없는 사본·기존 암호 변경과 보호 사본 양형식, N029 열 너비·A033·명명 이력, G038 기존 평면 격자 양형식이다. 암호 없는 사본은 보호 열기 창 버튼 123을 사용하고 주 메뉴 enum은 47차와 동일하다. 기본 라이브러리 1건, 기본 `--test native_docx_table_copy` 8건(새 `direct_bold_runs_reopen_without_changing_text_or_approval` 포함), 공식 257 래퍼 7건을 준비했다. 래퍼는 B128 두 쪽 표·책갈피 대조, G038 제품 미연결 중첩 증명과 평면 대조, G113 라틴 run의 `g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`다. G113은 36바이트 PARA_LINE_SEG의 지정 비트 한 개를 대조하며 HWP 사용자 메뉴는 범위 밖이다.

`build/nr26/batch48-expanded`의 PowerShell 실행기 구문 및 `git diff --check` 통과. #16 릴리스 종료와 슬롯 신호를 기다린다. 타입·링크·런타임 및 실제 EXE 등록 검사는 미실행이다.

## 실제 실행 결과

고정 소스 `351c059b266cbf092ea0dbdf3f8e11426ae8f558`, 공식 257패치 엔진 `ccf528d99a449241`. Windows GNU에서 `--release --locked --offline --jobs 1`로 기본 및 격리/루프백 전체 대상 타입 검사가 각각 0으로 끝났다. 저메모리 프로필의 격리 앱 테스트 링크 한 번과 HWND 실행기의 종료 코드도 각각 0이었다. 실제 명령과 Cargo 인수는 실행 스크립트와 command JSON에 저장했다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 정확 표적(B128 양형식 및 암호·보호 사본 대조, N029 너비, A033, 명명 이력, G038 평면 격자 양형식) | 11 | 0 |
| 기본 라이브러리 B128 원본/출력 경합/복구 보호 | 1 | 0 |
| 기본 DOCX 파일 시험(직접 굵기·본문·번호·표·파일 보호) | 8 | 0 |
| 공식 257 래퍼(B128 2건, G038 평면 격자 2건, G113 라틴 run 1건 통과) | 5 | 2 |

G038 중첩 leaf proof-only 두 형식은 각각 101로 종료했다. `rhwp::nested_cell::tests::g038_nested_leaf_order_preservation_probe_{hwp,hwpx}`의 첫 실패는 `nested_cell.rs:428`에서 합성 입력의 첫 페이지 셀 투영이 기대한 2개 중 1개만 반환한 것이다. 원본 개방과 한 쪽 확인은 통과했으며, 스타일 순서 변경·저장·재열기 단언에는 도달하지 않았다. 실패는 시료와 투영의 경계에서 확인했으며 어느 쪽이 원인인지는 아직 확인하지 못했다. G113의 HWP 라틴 run 파일 증명은 지정 PARA_LINE_SEG 비트 대조와 함께 통과했다. HWP 글꼴 사용자 메뉴와 중첩 leaf 사용자 연결은 시험 범위 밖이다.

원시 경로 `build/nr26/batch48-expanded`. 정확 FQN, 개별 로그 SHA-256 및 종료 코드는 `app-results.json`과 `non-app-results.json`에 있다. 아래 지문도 같은 폴더 기준이다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `ABBFCA81201048A86B66A0A4788FF63769EFB1B2E806360604456066278B2507` |
| optional-default-lib.exe | `F7FEE026DFD13A490B5E449C23B9E36ED7D53AAD63A93433CB504BA564632EB7` |
| optional-docx-table-copy.exe | `7C8566B2ECC9A6B79D501558686273F2D49A27FDF34B7D8F872DC4873E9C5C38` |
| optional-wrapper.exe | `EDD1613670EA76549E25BF88D3E88915FD4F468C257B737AAB0B76A91D9EC655` |
| app-results.json | `DC6ADE68F78E2442CF9B1BFCF82571168A8C09D0C322EDD15E43199C494A7D5D` |
| non-app-results.json | `808309515C97FBCF5ACF7C43CA180D4070DE41B659B24906137B9569738F0EF6` |

보존 목록 3310경로(새 릴리스 산출물 5개 포함) 및 시료 경로 24개의 전후 SHA-256이 전부 일치했다. 새 e2b459cd ZIP SHA-256은 `E2C3394946669C297B74DFFFE7BD8F989A5EBF830FA12371AD15229D8ACC3703`. 사용자 설치·실계정·한글 2024·물리 장치는 미실행이다.
