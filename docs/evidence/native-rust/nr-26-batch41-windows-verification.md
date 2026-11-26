# NR-26 41차 최초 Windows 타입 검수

기준 `64999887d`. N005 `f3ef0a4ae 750d03ea3 06ddd0694 95d801cf0`, G110 `6da1bae1b 11822db9e`, G113 `ab3f57801 10892a5ed 8143f8940 918e37dd4 e9eb201f8`를 순서대로 충돌 없이 적용했다. 고정 소스 `bbb98570afe99090b1046eced6cb4dbbbfb0eae0`, 트리 `5922b250d4716c72a32d14695a50fd463b6c04cc`, 아카이브 SHA-256 `7a9207540a7dbcaefbc3faa8de8c7a44de0c5d3f125525088da57ea674f41d28`. 40차 고정과 N005 단위 시험 교정 직전 `5085358fb`의 N005 6경로가 일치했다. 최종에는 그중 HWND 시험의 ULP 단언과 래퍼 lib 등록 파일의 G113 추가가 있다. 기존 40차 96조합 및 예산 래퍼 근거는 따로 유지한다.

최초 사전 검사에서 원 작업트리 G038 시료 6경로가 사라져 중단됐다. 이전 영수증의 각 SHA-256에 맞는 40차 읽기 전용 보존 사본을 41차 아래 복사했고, `preserved-first-attempt.json`과 `preservation-relocated-inputs.jsonl`에 원래 경로와 대체 경로를 함께 남겼다. 이후 전달된 안정 경로 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/nr26/preserved-g038`도 읽기 전용으로 대조했다. 여섯 SHA-256 전부 일치하며 후속 입력용 `build/nr26/batch41/g038-stable-sources.json`의 SHA-256은 `a459ac22b64955f9ed7a328c0be3c292f810f474704e07ccc32501c6d32eb2e3`이다. 이번 실행의 대체 기록은 유지했다.

`build/nr26/batch41/run-core-approved.ps1 -IsolatedSlotConfirmed`에서 공식 257 Windows GNU `--release --locked --offline --jobs 1` 일반·격리 타입은 둘 다 101이었다. `window.rs:4397`의 `VK_MENU` 미해결 E0425 및 `preview.rs:5903`의 바이너리에서 라이브러리 내부 전용 `editable_body_addresses_in_section` 호출 E0624, 후속 E0282를 재현했다. 앱 링크, 격리 앱 10건 및 기본/래퍼 3건의 런타임은 미실행이다. 2351개 보존 경로를 실패 종료 후 다시 확인했다. 실제 한글 2024, 실계정, 장치·운영 설치는 미실행이다.

| 파일 | SHA-256 |
| --- | --- |
| type-regular.log | 1d1060aab5ca941d33c3d669f9e2e1d890bf1469591d9dc820af5ba82c344a66 |
| type-isolated.log | 2a8256bcc69d070c6e207138514fb757024c99c75c94c2ac8f4adb7150840bb1 |

## G110 수정 대기 중 분리 확인

두 최초 원시 로그의 오류는 동일한 G110 세 건뿐이다. 일반 로그에는 rhwp-wrap 검사 단계가 있으며, 두 로그 모두 N005 분할·ULP 또는 G113 글꼴·설정 경로에 별도 오류를 기록하지 않았다. 두 구성은 실패로 종료했으므로 이 로그만으로 개별 타입 통과를 판정할 수 없다.

40차와 41차의 앱 및 래퍼 Cargo.lock·래퍼 Cargo.toml·준비 스크립트는 일치한다. 같은 공식 257 target과 프로필을 재사용할 준비가 됐다. 기본 `--lib`의 `representative_font_v1_preserves_names_without_ttf_proof_and_v2_reopens_exact_slots`와 래퍼 `--manifest-path engine/rhwp-wrap/Cargo.toml --lib`의 `g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected`, `g113_new_ttf_declarations_and_language_references_survive_both_formats`를 `run-file.ps1`에 준비했다. N005 `hwp_subdivision_height_comparison_rejects_visible_changes`는 격리 앱 단위 시험이며 `run-hwnd.ps1`에 포함했다. 새 Cargo나 링크·런타임은 실행하지 않았다.

## G110 수정 후 고정 실행

별도 ref `codex/jueony-nr26-batch41-g110-fixed`에 `4094df01088453881e80fcb1ccaec6f3c00e21b7`만 추가했다. 실행 소스 `08419a53ae16e235d7732058549427d9efc65668`, 트리 `c625249c5089952ceef662e754f68ae5d694c43f`, 아카이브 SHA-256 `1c2a8ed21bba94f180146526ea6e99051b0f61dd9ff3d5652d50ca9d77f41ee1`. `build/nr26/batch41-g110-fixed/run-core-approved.ps1 -IsolatedSlotConfirmed` 일반·격리 타입 및 앱 단일 링크 종료 0. 기존 공식 257 Windows GNU 캐시와 저메모리 프로필 사용. `--list` 등록으로 앱 정확 10건을 별도 폐기 프로필에서 한 건씩 실행해 9/10 통과했다.

- G110 Ctrl+T의 검증된 본문 선택, 기존 역순 Unicode Delete 및 새 탭 격리가 모두 통과했다.
- G113 새 HWPX 메뉴와 기존 양형식 메뉴가 모두 통과했다. 새 HWP 선언은 거절 대조다.
- N005 HWPX 5×5, 양형식 4×4 및 파일 정밀도 단위 시험이 통과했다. HWP 5×5는 40차의 표 높이 비교를 넘긴 뒤 `window_agent_subdivision_wire_test.rs:841`의 재열기 글자 조각 Y 좌표가 350.72841829423083 대 350.7284182942309 DIP여서 종료 101이었다.
- `run-file.ps1` 기본 설정 v1/v2 1/1, 같은 257 래퍼 3/4 통과. N005 5~8축과 예산/범위 거절 2/2 및 G113 TTF/REP 1/1 통과. G113 단일 슬롯 래퍼는 UTF-8 경계에 맞지 않는 범위를 거절하고 선언 상태가 같은지 확인한 뒤 `body_fonts.rs:318`에서 다시 인코딩한 전체 HWPX 바이트가 열기 전 시료 바이트와 달라 101이었다. 그 뒤 양성·체크포인트 및 HWP 거절 단언은 해당 래퍼에서 미확인이다.

최초 실패·안정 경로를 더한 기존 2382개와 이번 시료 14개의 전후 지문이 일치한다. 한글 2024, 실제 계정·물리 장치, 운영 설치는 미실행이다.

| build/nr26/batch41-g110-fixed 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | c39148d8f063427fa2fa87b348f5fdab7deffadb060d0cbf9cd51a28e70aafa1 |
| app-results.json (FQN·종료 코드·출력 지문) | 2ba58e3c55c518a95ad30ad7bf15fec15229541981b08ab680454741f3dcc506 |
| optional-default-lib.exe | 895b1442eee8777e202874e6c8934c000f13bddb7e167d60a8adc fef1d6ae768 |
| optional-wrapper.exe | f9bbf4cb89960b493743619c278fa9ddba9712e4b53ad0ddf85d9444bc545e09 |
| approved-hwnd/native_openai_n005_hwp_5x5.stderr.log | 854fe615bda6e518f50d4186b49f9d00fb65f85c1e9772954d5c1bf0b2fa38ce |
| g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected.log | a46fd7752c7bb5d47eef31bf701bd94cf800adfc1fffea29dcfeb259b86f52f9 |
