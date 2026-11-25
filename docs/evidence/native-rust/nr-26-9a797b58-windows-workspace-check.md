# NR-26 9a797b58 Windows 통합 검증

제품 `9a797b58a57be7bacc650d3e10734f91ce468936`, 트리 `5ef508227a3c08c0cb21b2306db53b8f74ab9bcb`. `git archive`의 커밋 ID를 확인해 분리 스냅샷을 만들었다. 아카이브 SHA-256 `f6ded982fce19f05483dd2d8ef0833748fc729f6ad493dd3097116058e04f7e9`. 로컬 준비 엔진 `2d33cc40da36477e`의 256개 패치 이름·지문과 빌드 스크립트에서 계산한 준비 ID를 대조했다. 매니페스트 SHA-256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`.

고정 Windows GNU Rust/Cargo 1.93.1과 기존 오프라인 레지스트리 캐시를 사용했다. 소스, Cargo 출력 및 테스트 임시 프로필은 작업트리의 `build/task17/9a797b58` 아래에 분리했다. 명령은 `run.ps1`에 있으며 동시에 두 Cargo 작업을 실행하지 않았다.

~~~powershell
cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
  --manifest-path <snapshot>/apps/editor-native/Cargo.toml --target-dir <scratch>/target --all-targets
~~~

**타입 검사 통과, 종료 0.** 기본 기능 설정의 `--all-targets`를 사용했다. 기존 미사용 항목과 일부 Windows 하니스 반환값 등 컴파일러 경고가 있었다. 원시 로그 `check.log` SHA-256 `64ae16c0ee02f22ebca13207398c6a096ecd2461520a28403cda1eac554b0102`. 이 명령은 실행 파일을 배포하거나 테스트를 실행하지 않는다.

한글 2024 대조, 물리 입력·IME·화면 읽기·프린터, 실계정과 정규 설치에서의 전체 업무 흐름은 이번 검사 범위 밖이다. 제품 소스와 공용 main·진행표는 변경하지 않았다.

## 실행 회귀

같은 스냅샷에서 아래 순서로 실행했다. Cargo 테스트 실행 파일 `jueony_editor_native-061e9998e9c3f909.exe`의 SHA-256은 `8da2baeaa93349d4944d7138222c1e0655bb70a9e3216e4c535290f88589b1d0`이다.

~~~powershell
cargo test --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
  --manifest-path <snapshot>/apps/editor-native/Cargo.toml --target-dir <scratch>/target `
  --lib workspace -- --test-threads=1
& $testExe --exact workspaces::store::tests::work_root_isolated_and_reopened_in_another_process --test-threads=1
~~~

- `workspace` 필터 **32 통과, 1 실패, 0 기본 제외, 162 필터 제외**, Cargo 종료 101. 원시 `tests.log` SHA-256 `71b4b4436977e8cb88c529e8decc4c02b3f8c33d369085da4bf150198e50d1db`.
- 실패 `workspaces::linked_folders::tests::detached_read_denied_root_preserves_acl_and_neighbor_across_restart`. 폐기 폴더에서 `icacls /deny` 호출은 성공 상태였으나, ACL 조회 출력이 전후 동일해 `linked_folder_tests.rs:260`에서 실패했다. 이후 제품의 연결 해제 및 재열기 단언에는 이르지 못했다. ACL 변경이 실제 적용되는 별도 Windows 검수 환경에서 해당 표적을 재현해야 한다. 이번 결과만으로 ACL이 적용되지 않은 원인이나 제품 결함은 특정할 수 없다.
- 업무 루트 단일 표적은 묶음 안에서 통과했고, 동일 실행 파일로 정확히 지정해 다시 **1 통과, 종료 0**이었다. 두 업무의 동명 하위 파일 격리, 새 프로세스 재열기, 중첩 루트 거절, 공유 위반과 이동·같은 경로의 다른 폴더 거절을 검사했다. 원시 `work-root-exact.log` SHA-256 `23cff42e52dec355c10aa06171b9cf7097f83066089217d7d57fecad4fc6d585`.

## ACL 단일 표적 환경 대조

동일 EXE의 지문을 확인하고 새 합성 폴더에서 `icacls /deny` 전후의 조회 출력, SDDL, 폴더 열거를 비교했다. 두 실행은 동일 사용자 SID, NTFS, 관리자 토큰 없음이었다. 기본 샌드박스에서는 명령이 종료 0을 반환했지만 SDDL과 조회 결과가 그대로였고 폴더 열거가 성공했다. 승인된 일반 실행에서는 같은 명령으로 명시적 거부 ACE가 생겼고 폴더 열거는 접근 거부였다. 합성 폴더의 ACE를 제거한 뒤 최초 SDDL로 복원된 것도 확인했다. 실행 환경에 따라 거부 ACE의 반영 여부가 달라졌다. 이를 유발한 샌드박스 내부 구현은 확인하지 않았다.

승인된 일반 실행에서 새 임시 경로를 지정하고 동일 EXE에 `--exact workspaces::linked_folders::tests::detached_read_denied_root_preserves_acl_and_neighbor_across_restart --test-threads=1`을 한 번 실행했다. **1 통과, 종료 0**. 이 실행은 읽기 거부, 연결 해제, 이웃 업무 보존과 별도 프로세스 재열기까지 도달했다. 앞의 기본 샌드박스 묶음 종료 101은 별도 결과로 유지한다. 제품 소스 수정·재빌드 없이 합성 폴더에서만 ACL을 검사했다.

| `build/task17/9a797b58` 로그 | SHA-256 |
| --- | --- |
| acl-sandbox.log | c214e3a220174906fed5d14780f26ff52320edbe4be8211ab1165653355fe129 |
| acl-approved-control.log | 8ceb57568469e0c827597f789e629dcc5d53ccd67e41fff7bdFbef9a74b3aafc |
| acl-approved-test.log | be989069a1c23fcbb4d518845f2b8a922e34bd559226c5beca2e9a7a623b18f4 |

## 승인된 Windows의 업무 묶음 재실행

동일 EXE와 새 합성 TEMP·AppData 경로에서 승인된 일반 Windows 실행으로 workspace --test-threads=1을 실행했다. **33 통과, 0 실패, 0 기본 제외, 162 필터 제외, 종료 0**. ACL 표적도 묶음 안에서 통과했다. 앞의 기본 샌드박스 결과는 해당 환경의 결과로 유지한다. 원시 build/task17/9a797b58/workspace-approved.log SHA-256 398d324f02934c0be26ade1fe7db642eae852ed4bbb369d9d013d672b4c9c557. 재빌드는 없었다.

## 다음 통합 확인점 준비

준비 시점 로컬 main은 2665eb426a6e23828fa98d37c1d9efc74d1a02ba, 트리 6de6648ff6ab3f856c2c394fb8c41ef7cb3dbf31이다. 요청한 5be504219db455b46e6063541726069e2ce79cb1 이후 이 확인점의 변경은 ACL 근거 문서 한 개였고 제품·스크립트·시료는 동일했다. build/task17/2665eb42/source.tar의 커밋 ID와 SHA-256 bac29ecd2c68ce222045147b168a47f3488959a334576dbabcea3774ed62eae7을 대조했다. 256개 패치의 이름·해시, 준비 ID 2d33cc40da36477e와 복사한 엔진 매니페스트를 검증했다.

build/task17/2665eb42/run-checkpoint.ps1의 PowerShell 구문 검사를 통과했다. 작업별 새 로그 디렉터리에 명령·출력·종료 코드·출력 지문을 기록하게 준비했다. release·locked·offline·jobs 1 옵션으로 작업 17의 기존 Cargo 출력 캐시를 순차 재사용한다. 새 기준의 명령은 다음 빌드 순번 확보 전까지 미실행이다.

| -Mode | 검증 범위 |
| --- | --- |
| check | 기본 기능 Cargo check --all-targets |
| workspace | 업무·ACL 라이브러리 묶음. ACL 표적은 승인된 일반 환경에서 수행 |
| edit-policy | native_workspace_edit_policy 통합 테스트 |
| win32-tree | 격리 Win32 트리의 HWP·HWPX 및 오래된 행 단일 표적 |
| linked-file | 연결 파일 변경·교체·업무 전환·해제 뒤 낡은 인용 거절 |
| registered-excel | 등록 XLSX의 셀 주소와 오래된 승인 거절 |
