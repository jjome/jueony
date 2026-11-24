# NR-11 A015 저장된 문단 번호 적용·해제

## 편집기 명령 계약

- `Jueony::paragraph_numbering(version, paragraph)`는 일반 본문의 번호 참조를 조회한다.
- `Jueony::set_paragraph_numbering(version, paragraph, Some(ParagraphNumbering { definition_id, level }))`는 같은 문서에 이미 저장된 번호 정의를 적용한다. 정의 ID는 1부터, 수준은 0부터 6까지다. `None`은 번호를 해제한다.
- 호출자는 대상 문단과 적용 전 `DocumentVersion`을 전달한다. 성공 시 반환 버전을 반영한다. 현재 값 재적용은 버전과 이력을 유지한다. 실제 변경은 Undo 한 건이다.
- 번호 정의 생성, 글머리표, 개요 번호 및 특수 영역은 이 명령 계약의 후속 범위다. 혼합 글자 서식과 명시적 번호 다시 시작은 고정 엔진의 적용 검증에서 거절될 수 있다.

변경은 엔진의 본문 번호 토큰 검증과 래퍼의 문단·공유 리소스 검증을 통과해야 한다. 래퍼는 번호 적용 뒤 검증에 실패하면 체크포인트를 복원한다.

## Win32 사용자 계약

**편집 → 문단 번호 설정**은 `93e5e0a6` 합류 후보부터 `WM_COMMAND 1524`를 사용한다. 일반 본문 한 문단을 대상으로 하며, 현재 설정과 문서에 저장된 정의 ID의 범위를 보여 준다. 입력 `1:1`은 정의 1의 첫 수준이며 `0`은 해제다. 취소, 범위를 벗어난 값, 같은 값의 재적용은 리비전을 바꾸지 않는다. 확인 시 같은 문단과 리비전인지 다시 확인한다.

`3213d0ff`에 대한 초기 후보는 `1522`였다. `93e5e0a6`에서는 글상자 `1522`와 셀 감사 `1523`을 유지하고 번호에 `1524`를 배정했다. 확인한 01의 책갈피 이름 변경·삭제·추가는 `1554–1556`이다. 글머리표, 개요, 새 정의 생성은 별도 범위다.

## 검사 재현

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/numbering-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/numbering-target --test native_paragraph_numbering
```

준비된 Windows GNU 도구와 고정 엔진 캐시를 사용해 현재 소스를 직접 컴파일했다. `build/rhwp-wrap/numbering-wrapper-tests.exe paragraph_alignment --nocapture`는 6건, `build/rhwp-wrap/numbering-editor-tests.exe --nocapture`는 1건 통과했다. 두 매니페스트의 `cargo metadata --offline --locked`도 통과했다.

래퍼 테스트는 엔진이 의미가 다른 문단 모양을 재사용하는 실패를 주입하고 두 형식의 바이트, 리소스, 레이아웃 복원을 확인했다. 편집기 테스트는 두 형식 재열기, 기존 정렬·간격·스타일·글자 상태, 오래된 버전 거절, 잘못된 번호 및 혼합 서식 거절 뒤 바이트 유지와 Undo/Redo를 확인했다.

고정 Windows GNU 캐시로 현재 래퍼·편집기·GUI 테스트를 직접 빌드한 뒤 `build/rhwp-wrap/paragraph-numbering-win32-tests.exe --nocapture --test-threads=1 native_paragraph_numbering_dialog native_paragraph_tab_dialog win32_menu_ids_match_only_genuine_menu_commands`를 실행했다. **3건 통과, 0건 실패**. 로그는 `build/rhwp-wrap/paragraph-numbering-win32.log`에 있다.

실제 창에서 번호 정의 1을 선택하고, 적용 전후 취소·범위 오류·같은 값 재적용이 이력에 반영되지 않는지 확인했다. 적용과 해제는 각각 한 번의 편집이었다. 적용·해제 및 각각의 Undo 상태를 HWP와 HWPX로 저장해 다시 열고 기존 정렬·문단 모양·스타일 연결·이모지 본문을 대조했다. 적용·해제 시 이모지 선택 범위 `1..3`이 유지됐다.

## 93e5e0a6 합류 검증

고정 Windows GNU 캐시로 병합한 소스를 빌드하고 `build/rhwp-wrap/paragraph-numbering-93-tests.exe --nocapture --test-threads=1 native_paragraph_numbering_dialog body_style font_menu_command win32_menu_ids_match_only_genuine_menu_commands`를 실행했다. **8건 통과, 0건 실패**. 번호 적용·해제 및 Undo의 HWP/HWPX 재열기, 기존 스타일 생성·적용·가져오기, 글꼴 메뉴, 실제 Win32 메뉴 ID 고유성을 확인했다. 책갈피는 01의 메뉴 정의 대조 범위다. 로그는 `build/rhwp-wrap/paragraph-numbering-93-win32.log`에 있다.

## 8a566a23 기능 단독 인계

단일 부모 후보 `4f052722748bf739593416c193a7f24da7cb0429`는 `8a566a23`에 문단 번호 포트, Win32 명령, 표적 검사와 이 증거의 초기 버전만 적용한다. 제품의 공유 `window.rs` 차이는 기존 `WM_COMMAND` 분기에 번호 호출 한 줄이다. 홀짝 배경 후보 `ed2e6a75`의 홀수 배경은 역시 `1524`를 사용한다. 번호의 `1524`를 유지하려면 04/01에서 홀수 배경 ID를 옮겨야 한다. 배경의 명령 분기는 구역 배경 처리 쪽에 있고, 번호는 문단 스타일 처리 옆에 있다.

| 기준과 실행 | 결과 | 로그 |
| --- | --- | --- |
| 8a566a23 번호 전용 후보의 `paragraph-numbering-8a-wrapper-tests.exe numbering_rolls_back --nocapture` | 1건 통과. HWP/HWPX 바이트와 레이아웃 롤백 | `build/rhwp-wrap/paragraph-numbering-8a-wrapper.log` |
| 93e5e0a6 기반 기존 바이너리의 `native_paragraph_numbering_dialog` | 1건 통과. HWP/HWPX 적용·해제·취소·Undo·재열기 | `build/rhwp-wrap/paragraph-numbering-93-formats-only.log` |
| 같은 기존 바이너리의 `body_style font_menu_command` | 6건 통과. 스타일 및 글꼴 | `build/rhwp-wrap/paragraph-numbering-93-style-font-only.log` |

`8a566a23`에서 전체 제품 빌드 및 Win32 재실행은 01의 공용 릴리스 `E0599` 수정 뒤에 진행한다.
