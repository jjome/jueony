# NR-26 6d8d408b Windows 타입 및 실행 검수

고정 제품 6d8d408b4b80b7ffb3278355e650d0d8ff8b3f0a, 트리 25934737786c426527b741e629481d2a4ed5d9bc. Git 아카이브 ID 및 SHA-256 0c38118ebfd85fcdda13a9500e1cf9e8febdc2e86181bc4fd4b3616a4deef0c8. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e와 256개 패치 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 대조했다.

고정 앱 매니페스트에 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets를 순차 실행했다. 기본 구성과 native-isolated-desktop-tests,model-loopback-tests 구성 모두 종료 0이었다. 병합 셀 비교 강조를 포함한 앱 코드의 타입 범위이며 실제 강조는 실행하지 않았다.

4f3c55fd에서 검증한 로컬 의존성을 읽기 전용으로 재사용하고, 6d8d408b의 래퍼·편집기 라이브러리와 R10·native_section_merge 테스트 EXE를 새로 컴파일했다. 기존 R10의 EXE를 재사용하지 않았다. 두 EXE는 합성 TEMP·AppData에서 --nocapture --test-threads=1로 실행했다.

- R10 65 통과, 0 실패, 종료 0. Excel·HWP/HWPX 인용 승인 경계 포함.
- native_section_merge 2 통과, 0 실패, 종료 0. HWP·HWPX에서 인접 구역 병합 후 단일 직접 평면 표의 소유·네 셀, 디스크 재열기 및 Undo를 확인했다. 이는 A026의 도메인 경계다. 실제 메뉴·루프백 승인은 별도 미실행이다.

| 파일 | SHA-256 |
| --- | --- |
| 기본 타입 로그 | 58616fbb552d61ba3f2ed9c9fd26e755932d0c7459eb612e677e344a3aceab27 |
| 격리·루프백 타입 로그 | de8bf9a3d34b7b04356cb5bf3181f3a166666afeb0082ae02220d56c80e71826 |
| R10 EXE | e5119a88ae9fa80343b3c71c9f4b5e840b1c0c0b0b4dfcfda659e5b4cb7b38d0 |
| R10 실행 로그 | 8a047f078dc61dbc796f514dbc08113df83a915b95b157640a0beabd45dc0f8c |
| native_section_merge EXE | 9f58f44cc501ace6f9a1656fc22f1c5a12d9aa12770fb9a16417f5c7d95568c8 |
| native_section_merge 실행 로그 | 539b6be22540e0582faef17c45bb4a7fe88cb08e40a6657c006ff5453a34b286 |

build/task17/6d8d408b의 run-with-local-cache.ps1로 check, check-isolated를, build-r10-and-merge.ps1로 두 하니스를 실행했다. 원시 로그와 명령은 check-f06e7769-0cbd-4058-8fd9-6867770741f0, check-isolated-4653c339-2622-4c5f-9bff-1c152019004d, r10-run에 있다. 정규 앱 링크·설치, 실제 HWND와 운영 제공자는 미검증이다. 제품 소스, 공유 main·진행표·원격은 수정하지 않았다.
