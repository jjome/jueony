# NR-26 0a683348 Windows 통합 타입 및 실행 검수

고정 제품 0a6833487cf5e0f6fffeb5c84b7d921abb3dfa8d, 트리 4b9da73dca7a9a187389f417a4fef6e3d9a93bc7. 분리 아카이브 SHA-256 cb31f426cf60f73c9722bcc4febc382b0d5ad257a0f5ead92726125179ab139a. Windows GNU Rust/Cargo 1.93.1, 준비 엔진 2d33cc40da36477e 및 256패치 매니페스트 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 대조했다.

기존 전용 캐시로 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --all-targets를 실행했다. 기본과 격리·루프백 기능 구성 모두 종료 101이었다. win32_pdf_reference_dialog가 새 등록 PDF OCR 분기를 가져올 때 reference_office_selection.rs:289의 pdf_ocr_copy_dialog(E0432)와 :294의 story_dialog(E0433)이 테스트 크레이트 루트에 없다. :295–296에 E0282 두 건이 이어졌다. 좁은 수정 후보는 OCR 대화상자 호출을 앱 쪽 콜백으로 주입하고 PDF 확인 하니스가 기존 읽기 전용 검색 경계를 가져오도록 유지하는 것이다. 수정판은 확인하지 않았다.

기존 의존성 지문을 대조하고 읽기 전용으로 재사용했다. 정확한 0a683348 래퍼·편집기 라이브러리와 시험 EXE 세 개를 새 출력 경로에 rustc로 컴파일했다. 합성 임시 프로필에서 각 EXE를 --nocapture --test-threads=1로 실행했다.

- R10 65건 통과, 실패 0, 종료 0. 기존 HWP/HWPX·Excel 인용의 읽기 및 승인 경계 포함.
- native_section_break 2건 통과, 실패 0, 종료 0. A028 도메인의 승인 설정 적용과 HWP/HWPX 한 단계 Undo/Redo, 기존 쪽 경계 보존 확인.
- native_pdf_flow 1건 통과, 실패 0, 종료 0. PDF 사본 생성과 편집 문서 보존 범위이며 D2Coding 대체 글꼴이 없다는 경고가 있었다. 실제 글꼴 렌더와 OCR worker 경로는 미실행이다.

| 파일 | SHA-256 |
| --- | --- |
| 기본 타입 로그 | 06b11dfe3e2daf8d028c0bbf36b2b10290df5935e158239159fed2632f3a53e5 |
| 격리·루프백 타입 로그 | 26fa34c76e12a6a7074181d0ea6f85562ca240ca4aa17064ca7afc3a91230ed6 |
| R10 EXE / 로그 | 745cfef133369eeab63263b448471d8df14c9f4175256b862db41e2bec21f6f3 / cfc43392c91307578e4c3cfee66d82ff954c10d8836bc76871e11c7d03facfb8 |
| 구역 나누기 EXE / 로그 | a3c957a9d0df4c2b2cfe9efef3f7f901c5fd64482c827e7b8c038249b4a47254 / 354f7e545937516a9844b53efa93e879779a4a1c6144ae77a35e35a4f0ad14dd |
| PDF 사본 EXE / 로그 | 007302122b8466732a3836625d0f5e037686162f80f6c674fea6063b03491e18 / c9c1991d6341ff2a4ff6b4f7c2282f112aa053601c12ff82fa1647728c3f013f |

build/task17/0a683348에서 run-with-local-cache.ps1의 check 및 check-isolated와 build-runtime.ps1을 실행했다. 원시 타입 로그는 check-f78e452f-cb3d-4df2-81b5-a51b746cc686 및 check-isolated-1a963852-b721-4604-9176-e59376a3b5ab, 실행 로그와 명령은 r10-run에 있다. A039, G019 TSF, 다섯 정렬 매크로와 G115의 개별 GUI 실행, 새 A028 Win32 및 A031/A032 후보, 정규 릴리스 링크·설치는 미검증이다. 제품 소스와 공유 main·진행표·원격은 수정하지 않았다.
