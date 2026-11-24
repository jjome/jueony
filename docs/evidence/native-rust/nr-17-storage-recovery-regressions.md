# NR-17 원본 저장 충돌과 복구 사본 회귀

2026-11-24 · Windows x64 GNU · 작업 08 · 기준 `514ffa844fbbd5320f2db1056ce302f1ef319978`

## G101 · G102 · N043 · N044

HWP와 HWPX에서 복구본을 게시한 뒤 원본의 교체를 거부하는 Windows 공유 잠금을 연다. 저장 실패 뒤 원본 바이트가 동일한지 확인한다. 잠금을 푼 다음 다른 편집기가 원본을 저장한다. 먼저 열었던 편집기의 저장은 외부 변경 오류를 반환한다. 저장소를 다시 열면 미저장 편집을 별도의 초안으로 복원할 수 있고, 디스크에는 외부 편집기의 파일이 남는다.

데스크톱 회귀는 같은 순서를 별도 프로세스로 실행한다. 자식 편집기가 실제 창 타이머로 복구본을 게시하고 잠금 상태에서 저장을 시도한다. 부모가 새 원본을 저장하면 자식이 충돌을 확인한다. 부모는 그 자식만 강제 종료한다. 재실행한 자식의 드라이버가 같은 프로세스 소유 시작 모달을 찾아 확인 명령을 전달한다. HWP·HWPX 모두 통과했다.

테스트 전용 비표시 데스크톱에서 창을 만들고, 작성 자식에는 직접 `WM_CHAR`를 보내며 복구 자식에는 자기 모달의 `WM_COMMAND`를 게시한다. 기본 샌드박스에서는 `CreateDesktopW`가 `0x80070005`를 반환했다. 창 스테이션 권한이 있는 실행에서 사용자 입력과 포커스 전환 없이 검증했다. 통과 로그는 `build/nr-17/isolated-recovery-window-station.log`에 있다.

실제 사용자 창 포커스와 한글 IME 조합 검사는 별도 대화형 검증 항목이다. [NR-04 실제 IME 검사](nr-04-tsf-caret-window.md)

## G093 · G094 · N002

2×2 표와 인라인 PNG가 있는 합성 문서를 각각 HWP와 HWPX로 저장한다. 원본을 다시 열고 표 셀을 편집한 후 복구본으로 게시한다. 복원한 초안은 같은 형식과 반대 형식에 각각 새 이름으로 저장한다. 변환한 문서에서 일반 저장을 한 다음 두 결과를 새 편집기에서 열어 표와 셀 수, 한글과 이모지가 포함된 셀, 인접한 빈 셀, PNG 바이트와 그림 크기를 비교한다. 원본 바이트도 다시 비교한다.

## N001 · N002 합성 병합 표와 변환 손실

세 HWPX는 저장소의 합성 `narrow-table.hwpx`에서 만들었다. `Contents/section0.xml`의 2×2 부동 표에 겹침 허용을 설정하고 첫 행 두 셀을 병합했다. 첫 셀의 폭은 두 셀 폭의 합으로 설정했다. `Contents/header.xml`에서 문단 속성 0에 `textDir`을 추가했다. LTR·AUTO 사례는 원본의 번호 매기기 정의를 제거하고, 번호 매기기 사례는 LTR과 기존 확장 번호 정의를 함께 둔다.

| 사례 | HWPX 저장·복구 | HWP 직렬화 보고 |
| --- | --- | --- |
| 명시 LTR | 손실 없음 | 손실 없음 |
| 명시 AUTO | 손실 없음 | `MetadataReduced` · `docInfo/paraShape/0/textDir` |
| 확장 번호 매기기 8~10단계 | 손실 없음 | `MetadataReduced` · `docInfo/numbering/0/extendedLevels8To10` |

회귀는 `rhwp-wrap`에서 `ContentLoss`를 확인한다. 편집기 API는 인코딩·복구본 캡처에서 `DocumentError::ContentLoss`, 다른 이름으로 저장에서 `FileError::Document(DocumentError::ContentLoss)`를 반환한다. 직렬화 자체가 실패하면 `EngineFailure`를 반환한다. 회귀는 새 출력 파일 부재, 원본 바이트 일치, 기존 HWPX 저장 경로 유지, 이미 존재하는 대상의 `TargetExists`와 대상 바이트 보존도 확인한다. 현재 앱 라이브러리 소스를 Windows GNU 캐시 의존성과 빌드해 세 사례가 모두 통과했다. 실행 로그는 `build/nr-17/native_conversion_loss.log`, 세부 직렬화 보고는 `build/nr-17/serializer-report.log`에 있다. 여러 겹침 개체의 페이지 간 배치와 독립 한글 검수는 별도 범위다.

## G093 · G094 · G101 다쪽 문서 구조 지문

두 페이지에 서로 다른 PNG와 2×2 표를 하나씩 배치한 합성 문서를 사용한다. 저장 전 구조 지문 SHA-256은 `09462f3323aa3c6651916240577f927fefcbc33b38697399dc30a7bf49893b7c`다. 페이지 순서·크기·텍스트, 표와 셀의 페이지 소유 및 위치·크기, 셀 주소·내용, 그림 위치·크기 및 PNG SHA-256을 포함한다. 좌표는 1/16 DIP 단위로 정규화한다.

HWP와 HWPX 각각 최초 파일 재열기, 복구본 게시 후 복원, 원래 형식과 반대 형식의 새 이름 저장, 각 사본의 일반 저장 후 재열기에서 구조 전체를 대조한다. 각 원본 바이트도 대조한다. 로그는 `build/nr-17/native_multipage_storage.log`에 있다.

## N001 · N002 다쪽 중첩 표

두 페이지의 표·그림 합성 문서를 HWPX로 내보낸 후 첫 페이지 2×2 표의 왼쪽 아래 셀에 두 번째 문단을 추가하고, 그 안에 한글과 이모지가 있는 1×1 표를 삽입했다. HWPX XML에서 표 3개 중 1개가 실제로 다른 표의 셀 안에 있다. 두 번째 시료는 문단 속성 0에 `textDir="AUTO"`만 추가했다. 두 시료는 저장소의 `apps/editor-native/tests/fixtures/nr17-multipage-*.hwpx`에 있다.

일반 시료의 구조 SHA-256은 `3286a72ab5a64a52be064c443adbdb77b5775e156d1ffa22a4a68512a453aa0b`다. 중첩 표의 사각형이 첫 페이지 부모 셀 안에 있고 중첩 셀의 문자가 첫 페이지에서 렌더링되는지 확인한다. HWP와 HWPX의 원본 재열기, 복구본 재열기, 같은 형식 사본과 반대 형식 사본에서 페이지별 구조를 대조한다. 사본을 잠근 동안 일반 저장이 실패하면 대상 바이트가 유지되고, 잠금을 해제한 뒤 재저장한 사본은 같은 구조로 다시 열린다. 각 원본의 바이트도 대조한다.

AUTO 시료는 HWP 변환의 `docInfo/paraShape/0/textDir` 손실을 보고한다. 앱은 변환에서 `FileError::Document(DocumentError::ContentLoss)`, HWP 복구본 캡처에서 `DocumentError::ContentLoss`를 반환한다. 새 출력은 생성되지 않고, 기존 대상은 `TargetExists`와 함께 바이트가 보존된다. 실패 뒤 원본 바이트를 대조하고 HWPX 복구본 복원, 원본 바인딩으로 일반 저장, 저장 파일 재열기를 확인한다. 실행 로그는 `build/nr-17/native_multipage_storage.log`, 원본 XML 구조와 직렬화 보고는 `build/nr-17/nested-serializer-report.log`에 있다.

## N001 · N002 페이지 경계를 넘는 겹침 표

다쪽 합성 문서를 HWPX로 내보낸 뒤 첫 쪽의 부동 표를 복제했다. 두 표를 같은 문단에 두고 `allowOverlap="1"`, `textWrap="IN_FRONT_OF_TEXT"`와 페이지 기준 위치를 지정했다. 세로 오프셋은 70,000 HWPUNIT이다. 가로 오프셋은 6,500 및 8,500 HWPUNIT이며 각각 높이 8,000 HWPUNIT인 두 행을 사용했다. 두 프레임은 첫 쪽에서 실제로 겹치며 페이지 하단을 넘는다. 두 번째 쪽에는 별도의 표가 있으며 첫 쪽 표 텍스트가 중복되지 않는다.

기본 시료의 구조 지문 SHA-256은 `03ea6061e0bc8f0c215c7f109e4e04bfb347c4ba8d3b700b9b450dd322951c61`이다. HWP와 HWPX 각각 원본 재열기, 복구본 복원, 같은 형식 사본과 반대 형식 사본의 일반 저장·재열기에서 페이지 소유, 프레임·셀·그림 위치, 텍스트 지문을 대조한다. 원본 바이트를 보존한다.

두 번째 시료는 같은 HWPX 패키지에 명시적 `textDir="AUTO"`만 더했다. HWP 변환과 HWP 복구본 캡처는 `ContentLoss`로 거절된다. HWPX 복구와 재저장은 구조를 보존한다. 거절된 대상의 부재, 기존 대상의 `TargetExists`, 원본 바인딩, 원본과 기존 대상의 SHA-256도 확인한다. 직렬화 보고에서 기본 시료의 두 형식은 빈 목록이며, AUTO 시료의 HWP 보고는 `docInfo/paraShape/0/textDir` 손실 한 건이다. 이 시료는 첫 쪽 하단을 넘는 부동 프레임의 소유와 위치를 검증한다. 표 행이 다음 쪽으로 분할되는 조판과 독립 한글 검수는 후속 범위다.

시료는 `apps/editor-native/tests/fixtures/nr17-page-overlap*.hwpx`에 있다. 테스트와 직렬화 보고 로그는 `build/nr-17/overlap-corpus/cargo-overlap-final.log`와 `build/nr-17/overlap-corpus/serializer-report.log`다.

## N001 행 단위 페이지 분할

합성 HWPX의 첫 표에 `pageBreak="CELL"`과 본문 흐름을 지정하고, 39,000 HWPUNIT 행 두 개와 짧은 후속 문단을 넣었다. 기존 단락 글줄 지표를 제거해 엔진이 이 크기로 조판하도록 했다. 첫 행은 첫 쪽에, 둘째 행과 후속 본문은 다음 쪽에 표시된다. 다음 쪽 표 프레임의 원점과 크기를 첫 쪽 프레임과 대조해 분할 원점이 밀리는 경우를 검출한다. 시료는 `apps/editor-native/tests/fixtures/nr17-page-split-table.hwpx`에 있다.

HWP와 HWPX 모두 원본 파일 재열기, 복구본 게시와 복원, 같은 형식과 반대 형식의 사본 저장·일반 저장·재열기를 검사한다. 두 쪽의 표·셀 구조와 페이지별 텍스트 순서를 비교한다. 이미 채워진 대상의 `TargetExists`와 원본·기존 대상 바이트 보존도 확인한다. 준비 엔진의 직렬화 손실 보고는 두 형식 모두 비어 있다.

고정 기준은 `6f4eed9a41ea7ab6de0c52b6d09370e91e3f21ac`이다. 구조 SHA-256은 `3c1ed9f08cfe412d5b968a4a7451dd0fb0ab00c6b106feee61555166abd41429`이다. Windows GNU 오프라인 `native_multipage_storage`에서 분할 사례와 기존 다쪽 회귀를 함께 검증했다. 실행 및 손실 보고 로그는 `build/nr-17/split-table`에 있다.

## Windows 읽기 전용·공유 잠금·접근 거절

기준 `99561837e62327a7ec3cf5919ed6f786397c01dd`에서 Windows 전용 통합 테스트 2개를 실행했다. 두 테스트는 각각 임시 합성 HWP와 HWPX를 생성한다.

| 조건 | 관측 결과 |
| --- | --- |
| 읽기 전용 속성 | 열기 성공, 저장 `PermissionDenied`. 속성과 원본 바이트가 유지된다. |
| 배타적 공유 잠금 | 열기 `ReadFailed`, 저장 `WriteFailed`. 임시 출력이 남지 않고 잠금 해제 직후 원본 바이트가 일치한다. 이후 정상 저장과 재열기가 된다. |
| 원본·게시된 복구본 읽기 DACL 거절 | 직접 읽기 Win32 오류 5. 원본 열기와 저장은 `PermissionDenied`, 복구본 읽기와 같은 ID 게시는 누락과 구별되는 오류를 반환한다. 임시 게시 파일이 남지 않는다. DACL 복원 후 두 파일의 바이트가 일치하며 같은 ID 게시, 원본 연결 없는 복구, 사본 저장·재열기가 성공한다. |

`cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_windows_file_permissions -- --nocapture`로 테스트를 빌드했다. Codex 샌드박스 안에서 실행하면 이 환경의 DACL이 읽기를 거절하지 않아 ACL 사례가 실패했다. 동일 바이너리를 Windows 호스트에서 `TEMP`와 `TMP`를 worktree의 `build/nr-17/windows-permissions/profiles` 절대 경로로 둔 뒤 `--nocapture`로 실행해 2개 모두 통과했다. 로그는 `build/nr-17/windows-permissions/host-permissions.log`에 있다.

## G104 복구본 폐기 실패와 열린 탭

HWP와 HWPX마다 별도의 비표시 Windows 데스크톱에서 두 개의 합성 문서 탭을 열었다. 합성 복구본의 `DELETE`와 부모 디렉터리의 `FILE_DELETE_CHILD`를 DACL로 거절하고 직접 삭제가 Win32 오류 5를 반환하는 것을 확인했다. 실제 복구 관리 모달의 목록에서 초안을 선택하고 실제 확인 상자에서 폐기를 승인했다. 실패 안내와 목록 행 유지, 초안 ID와 바이트 보존을 검증했다.

모달을 닫은 뒤 활성 탭의 파일 경로·형식·본문·선택·수정 표시가 유지됐다. 인접 탭은 원래 경로와 본문을 유지했고 수정 표시가 생기지 않았다. 활성 탭으로 돌아와 실행 취소하자 편집 전 본문으로 복원됐다. 두 원본의 디스크 바이트도 유지됐다. 합성 디렉터리만 복구 관리 모달에 전달했다.

기준은 `c92d6f5a4a4c6a4df3e2dcf216ad5cbf09e9139b`이다. 아래 명령을 NTFS 경로의 `TEMP`와 `TMP`를 사용하고 비표시 데스크톱을 생성할 수 있는 Windows 호스트에서 실행한다. 이 실행에서는 오프라인 Cargo로 바이너리를 빌드한 뒤 동일 바이너리를 호스트에서 필터 인수로 실행했다. 두 형식이 포함된 테스트 1건이 통과했다. 로그는 `build/nr-17/g104-discard/cargo-build-final-acl.log`와 `build/nr-17/g104-discard/modal-discard-final-acl.log`에 있다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native -- window::recovery_process_test::failed_discard_keeps_both_open_tabs_and_undo_history --exact --nocapture
```

## 복합 문서 읽기 전용 원본과 앱 재열기

격리된 비표시 Windows 데스크톱에서 `nr17-multipage-nested.hwpx` 원본과 같은 시료를 HWP로 직렬화한 원본을 각각 열었다. 시료에는 두 쪽, 중첩 표, 쪽당 PNG 그림 하나, 본문 글꼴 정보가 있다. 읽기 전용 원본에서 일반 저장은 `PermissionDenied`이며, 같은 형식으로 이름을 지정해 저장하면 쓰기 가능한 사본이 생겼다. 원본의 바이트와 읽기 전용 속성은 유지됐다. 사본에 일반 저장을 한 뒤 사본을 읽기 전용으로 설정하고 다시 열었다. 같은 형식 원본과 사본의 두 쪽 글꼴 이름·크기·굵기, 표와 그림의 사각형, PNG SHA-256이 일치했다. 읽기 전용 사본의 재저장 거절 후 사본 바이트와 읽기 전용 속성도 유지됐다.

동일 시료를 아래 격리 MCP 승인 사본 검사의 입력으로 재사용했다. HWP는 앱 테스트가 시작할 때 같은 시료로 생성한다.

Windows GNU 오프라인 Cargo에서 `--features native-isolated-desktop-tests --bin jueony-editor-native --no-run`으로 빌드했다. Windows 호스트에서 테스트 바이너리에 `window::recovery_process_test:: --nocapture --test-threads=1 --include-ignored`를 전달했다. 복합 시료 재열기, G104 폐기 실패, 공유 잠금·외부 변경·강제 종료 복구, 변환 거절 안내 테스트 4건이 통과했다. 로그는 `build/nr-17/complex-readonly/cargo-build.log`와 `build/nr-17/complex-readonly/modal-regressions.log`에 있다.

## 837175fd 가져오기·승인 사본 교차 검증

기준 `837175fd8ee0c9d0930acd983ae54bdb776379d3`에 읽기 전용 앱 회귀 `0d1b3bdbdb72dcf3959703b6063efe2bf797700f`를 적용했다. 비표시 Win32 앱 테스트 4건을 재실행해 두 형식의 복합 문서 재열기, 폐기 실패, 강제 종료 복구·잠금·외부 변경, 손실 안내를 확인했다.

CLI 표적 11건이 통과했다. DOCX·PDF에서 잘못된 승인값은 출력을 만들지 않았고, 검토값으로 만든 HWPX는 다시 열렸다. 같은 경로로 재시도하면 `TargetExists`가 반환됐으며 기존 사본과 입력 바이트, 입력의 읽기 전용 속성이 유지됐다. PDF는 재사용한 합성 `hwpx-1-2.pdf`와 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`의 기존 `pdftotext.exe`를 사용했다. MCP 로컬 승인 콜백에서 선점한 대상은 `TargetExists`로 거절됐다. 정상 승인 사본은 교체 문단, 두 쪽의 표 위치와 PNG 그림을 보존했고 읽기 전용 원본의 바이트와 속성이 그대로였다. 외부 AI 서비스와 사용자 계정은 사용하지 않았다.

Windows GNU Cargo에서 `test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --features native-isolated-desktop-tests --bin jueony-editor-native --bin jueony-doc --no-run`으로 빌드했다. 호스트에서 앱 바이너리는 `window::recovery_process_test:: --nocapture --test-threads=1 --include-ignored`, 최종 CLI 바이너리는 `--nocapture --include-ignored --skip native_formats_keep_their_bytes_through_inspect_audit_and_pdf`로 실행했다. CLI 실행에 `JUEONY_PDFTOTEXT`와 합성 PDF의 절대 경로 `JUEONY_IMPORT_TEST_PDF`를 지정했다. 앱 결과는 `build/nr-17/import-mcp/app.log`, 최종 CLI 결과는 같은 폴더의 `cli-final.log`에 있다.

## 395cc334 최종 표적 회귀

고정 기준 `395cc334ab9f2d84295ac3d4d56a1f52195ed580`에 복합 원본, 가져오기, MCP 보호 커밋을 적용했다. 첫 실행에서 폐기 실패 이후 테스트가 주입한 Ctrl+Tab으로 이웃 탭에 전환하지 못했다. 폐기 전후 활성 탭 ID를 직접 대조하고 앱의 탭 전환 메서드로 두 탭과 실행 취소를 확인하도록 테스트를 수정했다.

Windows 호스트에서 앱 4건, CLI 11건, 다쪽 구조 6건, 파일 권한 2건이 통과했다. 복구 폐기·강제 종료, 잠금·외부 변경, 읽기 전용 복합 재열기, 중첩·겹침·행 분할, 변환 손실·가져오기, 로컬 MCP 승인 경합을 포함한다. 전체 Cargo와 외부 AI 세션은 실행하지 않았다.

직전 섹션의 오프라인 빌드 명령에 `--test native_multipage_storage --test native_windows_file_permissions`를 추가한다. 같은 합성 PDF와 Poppler 설정으로 두 통합 테스트 바이너리에 `--nocapture`를 전달하고, 앱·CLI에는 직전 섹션의 필터를 적용한다. 로그는 `build/nr-17/final-files/cargo-build.log`, `cargo-app-rebuild.log`, `app-final.log`, `non-ui.log`에 있다.

## NR-17 기본 자동 검증 마감 기준

- 검증할 고정 main에서 HWP·HWPX 이름 지정 저장, 재열기, 잠금·외부 변경·기존 대상 거절, 원본 바이트 보존을 통과한다. Windows 권한 회귀는 DACL이 적용되는 호스트에서 재실행한다.
- 비표시 Windows 데스크톱에서 두 형식의 강제 종료 후 시작 모달, 원본 연결 없는 복구, 새 사본 저장·재열기를 확인한다. 게시 실패 후 기존 초안 유지와 같은 ID 재시도 회귀는 `580915e7`에서 확인했으며 마감 후보에 포함해 재실행한다.
- 중첩·겹침·행 단위 분할의 합성 시료에서 허용된 사본은 구조 지문을 유지하고, 알려진 손실은 typed 오류와 사용자 안내로 거절하며 원본과 기존 대상을 보호한다.

G104의 폐기 실패 시 열린 탭 보존과 G129의 합성 DOCX·PDF 텍스트 가져오기는 위 회귀에서 확인했다. NR-17 전체 완료에는 독립 한글에서 실제 복합 문서의 페이지 분할·중첩 표·겹침 개체·글꼴을 대조하는 검사와, 별도 Windows 사용자 또는 공유 계정의 실제 ACL·공유 조합에서 원본·대상·복구본에 대한 거절과 재시도를 확인하는 검사가 남아 있다.

## 재현

준비된 엔진은 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 소스 ID `1bf746d86ab660f6`이다. 시작 전에 준비 매니페스트의 기준과 패치 253개 해시를 확인했다. 기존 Windows GNU 도구 환경에서 Cargo 출력과 임시 프로필 경로를 이 worktree의 `build/nr-17` 아래로 설정한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_recovery_flow
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --bin jueony-editor-native -- window::recovery_process_test::forced_editor_exit_restores_both_native_formats --exact --ignored --nocapture
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_conversion_loss
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr-17/target --test native_multipage_storage -- --nocapture
```

두 번째 명령은 비표시 데스크톱을 생성할 수 있는 Windows 창 스테이션이 필요하다. `TEMP`와 `TMP`를 이 worktree의 `build/nr-17/test-profiles`의 절대 경로로 설정한다.

캐시된 네이티브 편집기 라이브러리 `libjueony_editor_native-89f280583d51f834.rlib`에 이 worktree의 통합 테스트 소스를 링크한 실행에서 3개가 통과했다. 실행 로그는 `build/nr-17/cached-recovery-flow.log`, Windows 테스트 소스의 타입 검사 로그는 `build/nr-17/process-typecheck.log`에 있다.
