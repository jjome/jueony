# NR-26 fa2c1dda8 Windows 통합 후속 검수

제품 fa2c1dda8ff2b9dafab34cd67042eeec95df46b4, 트리 8b5046830ad3030c2a660cef727a37eca77f7753. Windows GNU Rust/Cargo 1.93.1. 소스 아카이브 SHA-256 c4b22746026adb1a7497bb6fa3294b129d6f676615f863437929df84f33349b0, Cargo.lock 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7. 준비 엔진 2d33cc40da36477e 256패치, 준비 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539.

명령 공통부는 cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu다.

| 타입 구성 | 종료 | 출력 SHA-256 |
| --- | ---: | --- |
| 기본 --all-targets | 0 | e427df04fd464e85cc6ee4ed314e834a1cedb9369ab6a1fdb2fa710f60b69391 |
| --test native_r10_context_boundary | 0 | d83af55e66498827f53e39d1fdb7c1bbbb149515aeaa2a319cecf08d7c40492e |
| --all-targets + native-isolated-desktop-tests,model-loopback-tests | 0 | cb2566e1b6e46c5396d3cc8ad2050173f8e42d1588f3b47fd81fc73fc3ed4017 |

첫 스냅샷 구성에서 앱이 상대 경로로 포함하는 apps/editor/src-tauri/src/storage.rs가 누락되어 세 Cargo 명령이 OS 오류 3으로 종료했다. 동일 제품 커밋에서 해당 Git blob을 복원해 스냅샷을 다시 만들었다. 최초 아카이브와 출력은 snapshot-incomplete 아래에 보존했다. 이어 기본 전체 검사에서 저장소 루트 fixtures/rag-evaluation의 두 JSON 누락을 확인해 같은 커밋의 fixtures를 추가했다. 두 번째 아카이브와 실패 로그는 snapshot-without-root-fixtures에 보존했다. 공유 저장 파일 포함 뒤 통과한 R10 타입 결과는 사용했다.

정적 검사에서 메뉴 enum ID 288개의 유일성을 확인했다. 메뉴 로그 SHA-256 5a15b6f4aebd238de0770607f3a30d91e4dda0d7e60210da9101bcfac02803c5. 1846 삭제, 1842 삽입, 1823 첫 행 삭제의 등록·디스패치도 검사했다.

준비 엔진 캐시 rlib SHA-256 840bfaed9fb78a9336b0a43684fb80714ba87b5596a4633185f5d58d0edc73b4. 이 소스에서 별도로 컴파일한 래퍼 rlib SHA-256 e3e49c56c8a9002037a0efb480bbaf06b2b13d5e388da56d990af25c8cb19a43. 격리 앱 시험 EXE SHA-256 59f857874fbcdf62158020e41c2e8b8f3a37d3246daa6c37c6bd208e47922d3c.

작업 16의 링크 완료 확인에는 제품 8db0b589362496b9eae97a7b0ee965a94c011db1의 배포 영수증 SHA-256 c449c8c3ebbcd971ef00dd1eb6365162e9ef57fcaa45167864e72b16a8490a44를 사용했다.

| 합성 실행 표적 | 결과 | stdout SHA-256 |
| --- | --- | --- |
| native_openai_n007_vertical_reverse_binary | PASS | 596831ef1ea2bffd84eb21fa8ab1d76d9df61ef79a4a40ebef25d9ae52864813 |
| native_openai_n007_vertical_reverse_xml | PASS | e3fa404b8694c9605fbd0d001682e76be4dc00007d8edb8dfbaccf4a281ee1ec |
| native_n038_records_and_replays_split_top_caption | PASS | 3f9fbf40ae2d5f7002e9b2ce41e456823a77860557459d74bf5e81a614a7e653 |
| native_n006_edits_positioned_caption_after_approval | PASS | 280d0f84e9c9f0a80779984f93b263a04f8cee1e240e5ca14e9ee02c1b4d6a9f |
| native_g122_calculation_menu_formats_and_late_source_guard | PASS | 1ba41284ac33816c2a7cd40359a94e75a0e3fd8089c72f4a1bcf3a4f074c8483 |
| native_document_view_restores_only_for_the_bound_file_and_workspace | PASS | e5d29583765af5c0e7724d5b9d8071c21b0f0538c8e1cec2e494bf791ecc77f9 |
| native_openai_n007_vertical_merge_row_hwp | PASS | cdd650c247f97fe997db0d717a9046b57e43dd0b64ec73d977be93d8512edfd7 |
| native_openai_n007_vertical_merge_row_hwpx | PASS | e5df6daf3a635b8f16164e590a066f6bb5217695912a48fdca05a37ab2222246 |
| native_openai_n007_delete_first_body_row_hwp | PASS | 66c550be5e3a7e17f86e2d3a72a97ccdc6e9d86579a42849e4e75a0cbfd36d5f |
| native_openai_n007_delete_first_body_row_hwpx | PASS | f77cb87cce103019b0ef4e5a749367b61f1f36312fc0ab8cd8a2099d3b1c43d9 |
| win32_menu_ids_match_only_genuine_menu_commands | PASS | 569990a346a35bc868c85c38ef0012a3a7b96ea91a9757dd3d5a08cc91ba7ba7 |

Win32 표적 합계 11 통과, 0 실패, 0 미실행. 원시 자료는 독립 작업트리의 build/task17/fa2c1dda8 아래에 보관했다. check*/command.json 및 output.log는 Cargo 구성, r10-run-fresh의 명령과 approved-hwnd는 단일 Win32 앱 시험, r10-runtime은 R10과 수동 표 행·열 표적, compile-gate.jsonl은 메모리, 경쟁 링크 및 R10 시작 전 CPU 유휴율 확인 기록이다. R10 단계는 현지 측정에서 CPU 유휴율 30% 이상일 때 시작하도록 설정했다.

운영 배포·설치 GUI, 한글 2024, 실제 공급자 계정, 물리 입력·프린터는 미실행이다.

| 별도 실행 | 통과/실패/무시 | 로그 SHA-256 | EXE SHA-256 |
| --- | --- | --- | --- |
| native_r10_context_boundary | 71/0/0 | 14bf943a291c215eb26f2d8066469218af34cb7cfdff5dc0c129ba42a599b1d9 | b6e0e1340baf9402d6868ca3e6b3585d0191a2e02ee096f671eb3293058301c4 |
| manual_simple_table_column | 3/0/0 | 65b80a4893d164f311e04119ba930501d4444fd31af25de6f336d50c8fea372c | d505c325721ce574c66106425cd0263b4b5d46075fefb0d29f05811accd20483 |

1846은 HWP/HWPX 각각에서 실제 소유 HWND와 합성 루프백 응답으로 전송·편집 승인 경계, 가운데 빈 행 삭제, 동형식 재열기와 원본 보존을 검증했다. 같은 시험 EXE로 두 형식의 1842 삽입과 1823 첫 본문 행 삭제도 다시 실행했다. 스키마 26 위쪽 분할 캡션 레시피는 업무 범위, 취소와 승인, 원본 보호 및 재생을 검증했다. 기존 1826 직접 캡션, 업무 범위 Calc와 최근 문서 회귀도 포함했다.

격리 앱 링크 시작 시점에 3.841GiB가 가용했고 경쟁 링크가 없었다. R10 실행 파일의 첫 컴파일은 검수 실행기의 래퍼 종속 검색 경로가 빠져 E0463으로 종료했다. 초기 로그는 r10-runtime/link-without-wrapper-search-path에 보존했다. 같은 소스와 준비된 라이브러리에 검색 경로를 지정한 실행은 4.332GiB와 CPU 유휴율 66.9%에서 R10, 4.382GiB와 84.6%에서 행·열 표적의 링크를 각각 시작했다. 두 링크와 실행이 모두 종료 코드 0이었다.
