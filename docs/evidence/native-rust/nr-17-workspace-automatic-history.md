# NR-17 업무 문서 자동 이력

제품 기준은 로컬 `b1a29e31`이다. `DocumentFileSession::with_save_policy`에서 기존 업무 루트 소유자 및 변경 정책을 통과한 일반 저장과 새 파일 저장이 자동 이력을 호출한다. 업무 밖 파일은 종전의 저장 경로를 사용한다. 기록할 데이터는 파일 어댑터의 게시 후 확인을 통과한 바이트다. 외부 변경과 게시 결과 미확정은 이력 콜백에 도달하지 않는다.

## 타임라인 연동 계약

- 현재 탭의 `DocumentVersion`과 실제 소유 업무의 `WorkspaceId`로 `Jueony::workspace_history_document_id`를 호출한다. 반환값 `None`은 현재 확인된 파일에 등록된 영구 ID가 아직 없음을 뜻한다. 조회는 등록이나 Git 저장소 생성을 수행하지 않는다.
- 영구 ID는 `doc-<32자리 소문자 GUID>`이고, 업무별 Git 조회 키에 그대로 전달한다. 경로, 파일명, 활성 업무, 세션의 `DocumentId`는 영구 ID 대신 사용할 수 없다. 형식은 기존 HWP/HWPX 조회 인수로 별도 전달한다.
- 자동 버전 이름은 `auto-<20자리 Unix 밀리초>-<32자리 소문자 GUID>`다. 동시각 저장도 GUID로 구분한다. 표시 날짜는 Git 버전 메타데이터를 사용하며 버전 선택에는 조회 API의 버전 ID를 사용한다.
- 업무 프로필의 `history-binding-v1-<업무 ID>-<stamp>`가 영구 ID를 저장한다. Stamp는 볼륨 일련번호, Windows 파일 ID, 확인된 내용 SHA-256의 결합 지문이다. 앱의 원자 저장은 매번 새 파일 ID를 만들므로, 직전 stamp의 등록을 확인한 뒤 새 stamp를 같은 영구 ID로 등록한다. 외부에서 교체한 동일 바이트나 현재 등록의 바이트와 다른 외부 편집은 별도 계보로 처리한다.
- 성공적으로 저장한 새 사본은 별도 문서로 등록한다. 새 stamp 등록을 마친 뒤 Git 버전을 기록하므로 Git 기록만 실패해도 다음 저장은 같은 영구 ID를 사용한다. 등록 자체가 실패하는 경우에는 이력 미기록을 알리고 다음 저장 때 계보가 새로 시작될 수 있다.
- 디스크 영수증과 이력 결과는 별도다. 이력 오류 시 편집기는 정상 저장 상태를 적용하고 “문서를 저장했지만 업무 문서 이력을 기록하지 못했습니다.”를 상태 안내에 표시한다.

이 단계는 기존 수동 이름 기록을 마이그레이션하거나 과거 stamp를 정리하지 않는다. 설치판, HWND 메뉴 클릭, 재패키징, 전체 앱 링크는 이번 표적에 포함하지 않는다.

## 재현

기존 Windows GNU 오프라인 Cargo 캐시와 준비 엔진을 사용한다.

```powershell
cargo check --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib automatic_history::tests::native_workspace_automatic_history -- --exact --test-threads=1
```

Windows GNU 제품 바이너리 타입 검사가 통과했다. 라이브러리 표적은 각 형식에서 새 파일의 이력 백엔드 실패, 디스크 성공 영수증, 편집기 재생성 후 같은 영구 ID, 자동 이벤트 두 건의 원시 바이트, 동일 바이트 외부 교체의 거절 및 재열기 후 별도 ID, 업무 밖 일반 저장을 확인했다.

같은 테스트 바이너리를 빈 PATH와 격리 TMP에서 직접 실행해 정확 이름 `automatic_history::tests::native_workspace_automatic_history`, `document_history::tests::native_workspace_history`, `file_storage::history_boundary_tests::unverified_disk_commit_never_notifies_history`가 각각 통과했다.

| 로컬 산출물 | SHA-256 |
| --- | --- |
| `build/nr17-history-autosave/product-check.log` | `7a084acab76af90737bb25ff5b0b7dc491cd91f42065d54b852909731ce7a6ea` |
| `build/nr17-history-autosave/automatic-history.log` | `c0f76f53d352644ed71001dbfb46382676a6038be5d167d4c330d353959124c6` |
| `build/nr17-history-autosave/blank-path.log` | `2f937015fe627e6f244768913076fdcdbbc1978973c479885c125cc4d0aead5c` |
| `build/nr17-history-integration/target/x86_64-pc-windows-gnu/debug/deps/jueony_editor_native-f092f2552c0bcad1.exe` | `4ae97a56af8abeef23263448753ad3807623518d72ffc7fd76f5942565ab6c42` |
