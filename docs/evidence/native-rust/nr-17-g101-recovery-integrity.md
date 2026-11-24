# G101 네이티브 복구 레코드 무결성

기준은 `8b06b04652f4c22429a1571f452077825a5a148b`이다. [기존 G101 기록](../../106-recovery-integrity.md)은 웹 복구 레코드의 문서·업무·이름·dirty·시각 및 문서 바이트를 검증한다. 네이티브 스키마 1은 복구 키와 문서 ID·개정·형식·길이·문서 바이트, 스키마 2는 여기에 글상자 선택을 포함했다.

신규 네이티브 기록은 스키마 3이다. 고정 리틀엔디언 헤더, 문서 페이로드, 선택적 글상자 선택, 선택적 메타데이터를 그 순서대로 SHA-256에 넣는다. 해시 필드 자체만 계산에서 제외한다. 메타데이터는 업무 ID 8바이트, dirty 1바이트, Unix 밀리초 8바이트, 이름 길이 2바이트, UTF-8 표시 이름 순이다. 업무 ID 0은 업무 미지정을 나타낸다. 이름은 최대 4096바이트이며 예상 길이, UTF-8, 플래그, trailing byte를 검증한다. 편집기 자동 복구는 파일명 또는 제목 없는 문서 이름과 dirty·시각을 캡처하고, 복구 디렉터리에 고정된 업무 ID를 게시 시 넣는다.

스키마 1·2는 이전 규칙으로 검증하고 기존 레코드의 동일 개정 재시도는 허용한다. 다음 개정의 정상 게시가 스키마 3을 사용한다. 변조와 미지원 버전은 각각 손상과 미지원으로 반환한다. 손상 또는 미지원 기록은 해당 ID의 복원·재게시에서 제외하며 검사 자체가 파일을 이동하거나 삭제하지 않는다. 기존 명시적 폐기로 선택한 해당 ID만 지울 수 있다. 폐기된 ID는 재게시할 수 없고 복원한 문서는 기존 원본에 연결되지 않는다. SHA-256 지문은 손상을 검출하며 서명이나 업무 접근 제어는 제공하지 않는다. 업무별 디렉터리 범위와 파일 수정 시각을 사용하는 목록 정렬은 기존 정책을 따른다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$common = @('test','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/g101/target')
cargo @common --lib recovery_store::tests -- --nocapture
cargo @common --test native_recovery_flow -- --nocapture
cargo @common --bin jueony-editor-native auto_recovery::tests -- --nocapture
cargo @common --bin jueony-editor-native recovery_prompt::tests -- --nocapture
```

준비 엔진 `51a97fdb577378f1`의 고정 원본 `1a76570e833917d15817415a53c09ad61ab3203f`과 패치 254개를 대조했다. 준비 엔진 및 검증 기록은 `build/g101`에 모았다. `TEMP`와 `TMP`는 worktree 내부 합성 경로만 가리킨다. 실제 업무 파일이나 운영 프로필은 사용하지 않았다.

Windows GNU 오프라인 검사 17건이 통과했다. 저장소 8건은 두 이전 스키마와 필드별 변조, 다른 정상 초안 격리, 명시적 폐기, 독립 저장소 프로세스와 중단된 임시 파일을 포함한다. 도메인 3건은 실제 HWP·HWPX 복원·사본 저장과 원본 및 손상 기록 보존을 다룬다. 자동 복구 2건은 현재 업무 전환 뒤에도 게시 대상의 최초 업무 ID를 검증한다. 시작 선택 4건은 검증 실패 제외와 복원 취소·연기 시 파일 보존을 다룬다. 로그는 각각 `store.log`, `domain.log`, `auto.log`, `prompt.log`다. Win32 편집기 강제 종료 검사는 별도 배정 범위다.
