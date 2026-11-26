# NR-26 41차 최초 Windows 타입 검수

기준 `64999887d`. N005 `f3ef0a4ae 750d03ea3 06ddd0694 95d801cf0`, G110 `6da1bae1b 11822db9e`, G113 `ab3f57801 10892a5ed 8143f8940 918e37dd4 e9eb201f8`를 순서대로 충돌 없이 적용했다. 고정 소스 `bbb98570afe99090b1046eced6cb4dbbbfb0eae0`, 트리 `5922b250d4716c72a32d14695a50fd463b6c04cc`, 아카이브 SHA-256 `7a9207540a7dbcaefbc3faa8de8c7a44de0c5d3f125525088da57ea674f41d28`. 40차 고정과 N005 단위 시험 교정 직전 `5085358fb`의 N005 6경로가 일치했다. 최종에는 그중 HWND 시험의 ULP 단언과 래퍼 lib 등록 파일의 G113 추가가 있다. 기존 40차 96조합 및 예산 래퍼 근거는 따로 유지한다.

최초 사전 검사에서 원 작업트리 G038 시료 6경로가 사라져 중단됐다. 이전 영수증의 각 SHA-256에 맞는 40차 읽기 전용 보존 사본을 41차 아래 복사했고, `preserved-first-attempt.json`과 `preservation-relocated-inputs.jsonl`에 원래 경로와 대체 경로를 함께 남겼다. 이후 전달된 안정 경로 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/nr26/preserved-g038`도 읽기 전용으로 대조했다. 여섯 SHA-256 전부 일치하며 후속 입력용 `build/nr26/batch41/g038-stable-sources.json`의 SHA-256은 `a459ac22b64955f9ed7a328c0be3c292f810f474704e07ccc32501c6d32eb2e3`이다. 이번 실행의 대체 기록은 유지했다.

`build/nr26/batch41/run-core-approved.ps1 -IsolatedSlotConfirmed`에서 공식 257 Windows GNU `--release --locked --offline --jobs 1` 일반·격리 타입은 둘 다 101이었다. `window.rs:4397`의 `VK_MENU` 미해결 E0425 및 `preview.rs:5903`의 바이너리에서 라이브러리 내부 전용 `editable_body_addresses_in_section` 호출 E0624, 후속 E0282를 재현했다. 앱 링크, 격리 앱 10건 및 기본/래퍼 3건의 런타임은 미실행이다. 2351개 보존 경로를 실패 종료 후 다시 확인했다. 실제 한글 2024, 실계정, 장치·운영 설치는 미실행이다.

| 파일 | SHA-256 |
| --- | --- |
| type-regular.log | 1d1060aab5ca941d33c3d669f9e2e1d890bf1469591d9dc820af5ba82c344a66 |
| type-isolated.log | 2a8256bcc69d070c6e207138514fb757024c99c75c94c2ac8f4adb7150840bb1 |
