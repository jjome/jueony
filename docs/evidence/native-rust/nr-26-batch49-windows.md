# NR-26 49차 Windows 통합 검수

제품 기준 `6366a9a888167769ba47cc50f902ea3714004bcb` 위에 `4e0590bff dee0df31b 875b293e3 051e4b8f6 26afc1204 2878b9dfa 29bac2762 fcefcfa75`만 순서대로 적용했다. `git range-diff`로 여덟 패치의 일치를 확인했다. `8002dd8e` 준비본과 앱 및 엔진 경로를 대조했을 때 차이는 48차에서 실패한 시험 123줄을 뺀 `engine/rhwp-wrap/src/rhwp/nested_cell.rs` 한 파일이었다. 기준 대비 앱 16개 변경 경로와 근거 7개 경로는 원시 `changed-paths.txt`에 있다. Cargo.lock 변경은 없다.

- 실행 소스 `a2f7b5004b68de16eb14f078dbf7560866baaf25`, 트리 `b782dd9b0fa887e3f671c66bc9e23149bb162431`.
- 아카이브 SHA-256 `75078E086577AA11317753DD46D7C24883A1C568C29F3D9A1AA192A648A05663`.
- 공식 257패치 준비 엔진 `ccf528d99a449241`, 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`.

Windows GNU `cargo check --release --locked --offline --jobs 1 --all-targets`는 일반 및 `native-isolated-desktop-tests,model-loopback-tests` 모두 종료 코드 0이다. 저메모리 단일 격리 앱 링크도 0이다. 첫 실행은 엔진 junction 생성 권한에서 종료 코드 1로 멈췄다. 초기 로그를 보존하고 승인된 환경에서 제품 수정 없이 다시 실행했다.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 정확 표적 | 10 | 1 |
| 기본 라이브러리 비교 | 2 | 0 |
| 기본 `--test native_r10_context_boundary`, N004 | 1 | 0 |
| 기본 `--test native_docx_table_copy` | 3 | 0 |

격리 앱에서 B077, B120 선택 및 선택 없는 대조, B079, N038, G091 두 케이스, N004, N029 너비 대조와 Win32 메뉴 감사가 각각 한 건씩 통과했다. B079 명령 enum에 ID 1861의 선언이 하나이며 전체 메뉴 감사도 통과했다. N004는 기본 R10의 실제 목록에서 등록을 확인해 기능 플래그 없이 별도 실행했다. DOCX는 직접 굵게·기울임과 번호 및 단순 표 대조를 확인했다.

최초 제품 하니스 실패는 `window::window_history_summary::tests::saved_cell_alignment_is_reported_only_for_a_matching_flat_table`, 종료 코드 101이다. `window_history_summary.rs:351`에서 같은 seed에 후속 리비전 두 건을 적용한 뒤 이전 `baseline`을 `encode_document`로 읽으면서 `StaleVersion`이 발생했다. 비교·이름 이력의 정렬 단언에 도달하지 않았다. 각 리비전이 현재일 때 형식별 바이트를 캡처하는 방향을 검토할 수 있다. 이 차수에서 소스와 단언은 수정하지 않았다.

원시 경로 `build/nr26/batch49`. 명령은 `cargo-test-command.json`, `approved-hwnd/*-command.json`, `optional-*-command.json` 및 실행 스크립트에 있다. 아래 지문은 SHA-256이다.

| 파일 | 지문 |
| --- | --- |
| type-regular.log | `75159BD2170694FAA3E4BD841B09D309A385C9B3C19BA45C64C66597806B36E9` |
| type-isolated.log | `43EFCC7489A14C7C6E62E6AA042D7EB78F182C36DDC8FAA386A763DE7B825DEE` |
| isolated-app-tests.exe | `6C2BBDD50711C839AB24979B519554F576656F6663F7B3654A3FC0358166744F` |
| optional-default-lib.exe | `41EE0CAB63AFEC3794E046E1FD320C7783B5EBEE7F5070AB527B05127C2F69A3` |
| optional-r10.exe | `23E9CB45A8564E678C0BA26695158FDA8CCA6A16F317A5DADF749A0E006A684A` |
| optional-docx-table-copy.exe | `898D335492732C265256C51ACC42EF7290DF6938E94171086DC8C89C3B69C577` |
| app-results.json | `26343FC5AE50687229817750C41097D88A387651A83961EAD3D97D84BDD59538` |
| non-app-results.json | `A0396D947215310351E9164BED8B0C65AE9F4AFDCD5E0EC1F9FA33B74B0CC8C0` |
| N029 최초 실패 stderr | `674EE74B24648553EC8EB170CFFB2582142D2E8CBEE077AC066431355FF114C3` |

48차 원시 결과와 e2b459cd ZIP을 포함한 보존 경로 3,435개 및 시료 24개의 전후 지문이 일치했다. ZIP SHA-256은 `E2C3394946669C297B74DFFFE7BD8F989A5EBF830FA12371AD15229D8ACC3703`. G113 신규 제품, G038 신규 중첩 증명, 50차 후보, 운영 설치, 실제 계정, 한글 2024 및 물리 장치는 이번 실행 범위 밖이다.

감독 검수에서 위 지문의 동일한 `optional-docx-table-copy.exe`를 작업공간의 분리된 임시 폴더에서 `--test-threads=1`로 실행했다. 별표나 이름 필터 없이 DOCX 파일 시험 8개 전체를 실행해 모두 통과했다. 실행에는 2.81초가 걸렸다.
