# NR-06 G093·G102 Windows 저장 readback

기준은 `fc9a53c961cb44a4e708198859fe7202978411d4`다. [G093과 G102의 기존 기록](../../features/05-files-storage-recovery.md#g093)을 기준으로 네이티브 편집기에서 사용하는 공용 Rust 파일 저장소를 검수했다. 준비 엔진은 `51a97fdb577378f1`이며 고정 원본과 패치 254개를 대조했다.

저장은 같은 폴더에 임시 파일을 만들고 쓰기, `sync_all`, 임시 파일의 길이와 바이트 검증을 거친다. 새 이름은 기존 대상을 덮어쓰지 않는 publish를 사용한다. 일반 저장은 열린 원본의 파일 ID와 SHA-256을 임시 파일 작성 전후에 검사하고 교체한다. 게시 뒤 최종 경로의 실제 바이트와 게시된 파일의 ID가 일치해야 연결 지문, 저장 영수증, 미저장 상태를 갱신한다.

Windows 기본 읽기 핸들은 쓰기와 삭제 공유를 허용한다. 게시된 파일과 바이트가 일치하더라도 별도 쓰기 핸들이 열려 있으면 읽는 동안 바이트나 이름이 안정적이라고 확인할 수 없다. 최종 readback에서만 읽기 공유를 허용하는 핸들로 변경했다. 일반 원본 조회는 기존 공유 모드를 사용한다. 최종 핸들을 열 수 없거나 바이트 또는 파일 ID가 다르면 기존 `OutcomeUnknown`으로 전달되며 이전 연결 지문이 유지된다. 게시 후 실패가 이미 교체된 파일을 되돌린다는 보장은 없다.

같은 형식의 일반 저장과 새 이름 저장은 HWP·HWPX에 대해 파일 포트와 메뉴로 검증한다. HWP를 HWPX 확장자로 열면 `FormatMismatch`이며 HWT·DOCX·PDF·TXT는 문서 저장 포트에서 `InvalidTarget`으로 거절돼 대상 파일이나 저장 연결을 만들지 않는다. 별도 템플릿 사본, 가져오기 및 PDF 출력 계약은 각각의 경로가 소유한다. 공개 문서, 실제 업무 문서, 운영 프로필은 열지 않았다. 외부 수정과 교체는 격리 Windows 로컬 파일에서 재현한다. 실제 SMB·클라우드 동기화와 물리 디스크 장애 및 정전은 별도 환경을 요한다. 원본 마지막 확인과 교체 사이의 임의 외부 프로세스에 대한 파일 시스템 차원의 원자적 비교·교체는 이 검수로 보장하지 않는다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$common = @('test','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/g070/target')
cargo @common --lib native_storage::tests -- --nocapture
cargo @common --test native_file_flow --test native_windows_file_permissions --test native_recovery_flow -- --nocapture
cargo @common --features native-isolated-desktop-tests --bin jueony-editor-native native_current_file_session_preserves_failed_saves_and_rebinds_both_formats -- --nocapture
cargo @common --test native_pdf_flow -- --nocapture
```

`TMP`와 `TEMP`는 worktree 내 `build/save-readback/profiles`로 격리했다.

| 실행 범위 | 결과 | 로그 |
| --- | --- | --- |
| 저장소 | 16건 통과. 부분 쓰기·동일 길이 오염·경합 후 원본/기준 유지, 게시 후 실제 공유 쓰기 핸들 Win32 32 및 동일 바이트 다른 파일 ID 거절 | `storage.log` |
| 네이티브 파일·복구 | 파일 4건, 복구 3건 통과. 양형식 저장·재열기·외부 덮어쓰기와 파일 ID 교체, 실패 뒤 새 이름 저장 | `file-flow-final.log`, `domain.log` |
| Windows 권한 | 읽기 전용·독점 공유 잠금·합성 NTFS ACL 2건 통과 | `permissions-host.log` |
| 격리 Win32 저장 메뉴 | 1건 통과. 양형식 새 이름 저장 취소·성공과 바인딩 전환, 일반 저장 성공 뒤 clean 및 실제 재열기 | `menu-host.log` |
| 생성 PDF 게시 | 1건 통과 | `output.log` |

로그는 모두 `build/save-readback`에 있다. 샌드박스의 첫 ACL 검사에서 제품 코드보다 앞선 `fs::read`가 기대한 Win32 5를 반환하지 않았다. 격리 메뉴 첫 실행은 `CreateDesktopW`에서 접근 거부됐다. 동일 바이너리를 호스트에서 합성 경로와 별도 데스크톱으로 재실행해 두 검사를 통과했다. Tauri 전체 빌드와 독립 한글 앱은 실행하지 않았다.
