# NR-11 A013 기본 문단 번호 복제 내부 승인

기준 `80f171fc785d5f391187e696208f956fd495cf9d`, 공식 256패치 캐시 `2d33cc40da36477e`. 수동 1598과 같은 `Jueony::clone_basic_numbering`을 호출한다. 제안에서 업무 범위, 편집기·문서·리비전, 구역·문단, 사용자 선택 원본 정의 ID와 수준을 고정한다. 승인 토큰 소비 전에는 편집이 없다. 승인자가 같은 범위에서 토큰을 소비하면 먼저 같은 형식의 사본에서 신규 정의 한 건, 대상 참조 및 저장·재열기를 검사하고, 현재 문서에는 기존 단일 편집을 적용한다. 복합 정의나 목록이 있는 대상의 거절은 기존 읽기 검사를 재사용한다.

원본 번호 정의 필드의 보존과 복제본의 상속은 래퍼의 기존 `basic_numbering_clone_preserves_original_definition_in_both_formats`에서 재열기한 번호 레코드 다이제스트를 대조한다. 수동 1598의 기존 재현은 [번호 모양 복제 근거](nr-11-a013-numbering-clone.md)에 있다. 번호 정의 이름 지정은 별도 확장이며 이 포트는 ID와 수준을 사용한다. 공용 창·메뉴와 외부 모델 연결은 이후 범위다.

## Windows 재현

아래 명령은 기존 의존성과 고정 엔진 캐시를 읽고 현재 wrapper, 앱 라이브러리 및 Win32 시험 진입점을 링크한 좁은 rustc 하니스를 실행한다. Cargo 전체 빌드는 실행하지 않는다.

```powershell
& ./build/a013-approval/build-targeted.ps1
$p = (New-Item -ItemType Directory -Force build/a013-approval/profile).FullName
$env:TEMP = $p
$env:TMP = $p
$env:APPDATA = $p
$env:LOCALAPPDATA = $p
& ./build/a013-approval/harness.exe synthetic_a013_numbering_clone_approval_roundtrips_and_undoes --nocapture --test-threads=1
& ./build/a013-approval/harness.exe native_basic_numbering_clone_keeps_source_and_has_one_undo_in_both_formats --include-ignored --nocapture --test-threads=1
```

위 기준의 새 표적 하니스에서 내부 승인 1건(1.21초)과 실제 Win32 1598 수동 회귀 1건(2.06초)이 통과했다. 내부 표적은 각 형식에서 승인 전 폐기, 카탈로그 밖의 저장 정의, 이미 목록이 적용된 문단, 다른 업무·문단, 오래된 리비전을 거절하고 같은 형식 재열기·단일 Undo·원본 바이트·인접 참조·스타일 연결을 확인했다. 래퍼의 레코드 다이제스트 시험은 기존 근거로 인용했다.

`build/a013-approval/`의 `build.log`, `approval.log`, `manual.log`, `memory.log`에 각각 링크, 두 시험 및 링크 전 여유 메모리 5322644 KiB를 기록했다. 실제 한글·외부 연결·전체 Cargo 시험은 미실행이다.
