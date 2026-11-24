# NR-17 N001 겹침 표와 캡션의 같은 형식 저장

기준은 로컬 main `d7d7deb924feb9f8cce30c34ee01d4c56969a975`이다. Windows GNU 오프라인 도구와 준비 엔진 `14adbbf83c779371`을 사용했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`과 준비 매니페스트의 패치 255개를 대조했다.

합성 입력의 출발점은 G105의 `engine/rhwp-wrap/tests/fixtures/g105-g106-caption-positive.hwp`이다. SHA-256은 `26eaf40bc2880304211af21fe66bb491885beb59b47c7c61952137d9f0cdcc88`이다. 뒤쪽 표의 캡션 방향을 바꿔 두 형식의 입력을 생성하고, 같은 형식으로 저장하기 전에 앞 본문의 한 글자를 바꾼다. 캡션 소유자와 두 표의 위치, 후속 본문의 텍스트 및 줄 시작, 페이지 안에서의 위치를 재열기 전후에 비교한다. 렌더 좌표는 1/100 DIP, HWP의 원시 수직 좌표는 HWPUNIT으로 비교한다.

## 재현

준비 엔진을 `build/rhwp-wrap/pinned-rhwp`에 놓고 GNU Windows 링커 및 로컬 Cargo 캐시를 설정한다. `TEMP`와 `TMP`를 작업 트리의 `build/n001/profiles`로 지정한다. `N001_MATRIX_DIR`에 절대 경로 `build/n001/matrix`를 지정하고 빈 디렉터리를 준비한다.

```powershell
$check = @('test', '--locked', '--offline', '--target', 'x86_64-pc-windows-gnu', '--target-dir', 'build/n001/target')
cargo @check --manifest-path engine/rhwp-wrap/Cargo.toml --test overlap_tail_storage -- --nocapture
$app = 'build/n001/menu-validation/apps/editor-native/Cargo.toml'
cargo @check --manifest-path $app --test native_overlap_caption_storage
cargo @check --manifest-path $app --test native_overlap_caption_storage n001_caption_direction_matrix -- --ignored --nocapture
cargo @check --manifest-path $app --test native_multipage_storage overlap_with_metadata_loss -- --nocapture
```

앱 경계는 `Jueony::save_new_file`의 실제 파일 쓰기와 새 도메인 인스턴스의 경로 재열기를 사용한다. Win32 Shell 대화상자와 한글 2024는 이 검사 범위 밖이다. 이전 G105 Shell 검사 내역은 [G105](nr-17-g105-win32-caption-save.md)에 있다.

## Windows 빌드 기준

고정 기준의 Win32 메뉴에 `UserStyleShortcuts`와 `ReadSelection`의 ID `1637`이 중복된다. 별도 `build/n001/menu-validation` 스냅샷에는 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`의 `document_menu.rs` blob `e288987df598c79a31cd8062dc3c2971895ce184`를 그대로 적용했다. 재현할 때는 고정 기준의 `apps/editor-native`, `engine/rhwp-wrap`, `fixtures`를 해당 디렉터리에 풀고, 준비 엔진을 동일한 상대 경로에 연결한 다음 이 변경의 앱 검사를 복사한다. 기능 브랜치의 메뉴 파일은 고정 기준을 유지한다.

## 실행 상태

- `build/n001/engine.log`에서 준비 엔진 ID, 기준 커밋 및 패치 255개를 확인했다. `build/n001/menu-validation.log`에서 별도 스냅샷의 메뉴 blob을 확인했다. `git diff --check`를 통과했다.
- `build/n001/wrapper.log`의 오프라인 빌드는 `rhwp` 컴파일까지 진행했다. 시스템 가용 메모리가 약 60MiB로 내려갔으며, 릴리스와의 자원 경합을 줄이기 위해 이 작업에서 시작한 빌드와 대기 중인 실행만 중단했다. `build/n001/corrected-build.log`에는 아티팩트 잠금 대기가 기록됐다.
- 위·아래·오른쪽 캡션의 실제 파일 생성과 여섯 조합의 저장·재열기, 기존 G105 양·음 위치 회귀, `ContentLoss` 및 기존 파일 보존은 테스트 실행 전 상태다. 기존 `page_crossing_overlap_with_metadata_loss_keeps_the_source_and_existing_target`의 계약은 소스로 확인했다. 고정 엔진과 일치하는 Windows 아티팩트 또는 충분한 단독 빌드 메모리가 확보되면 래퍼, Save As, 변환 거절 순으로 실행한다.
