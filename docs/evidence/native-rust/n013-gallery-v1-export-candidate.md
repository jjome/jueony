# NR-11 N013 검토된 스타일마당 v1 내보내기 후보

기준 `005ee8fe0`. 기존 파서는 v1 프로필과 패키지 필수 필드, 기본 리소스, 다음 스타일 인덱스, 번호 형식과 중복을 확인하고 원본 SHA-256을 표시한다. 번호가 현재 문서의 스타일에 대응한다는 표시는 진단이다. 내보내기에 한해 각 번호가 프로필 내부의 유일한 문단 스타일에 연결되어야 한다.

읽기 전용 미리보기의 원본 내보내기 버튼은 새 JSON 위치를 선택하며, 선택 창이 돌아온 뒤 현재 문서·탭·업무 범위를 다시 검사한다. 파일 포트는 확인한 업무 프로필 디렉터리 ID와 세대를 확인하고 작업 잠금을 잡는다. 기존 읽기 공유 모드로 원본 핸들을 유지하며 원본 ID와 SHA-256을 다시 비교한다. JSON 재직렬화를 거치지 않고 기존 앱 JSON 게시와 같은 인접 임시 파일·동기화·no-clobber 방식을 사용한다. 문서와 보기 설정의 쓰기 포트는 호출하지 않는다. 기관 스타일의 HWP/HWPX 정의 변환은 별도 범위다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --test n013_style_gallery_preview n013_style_gallery_exports_only_approved_original_bytes_to_a_new_path -- --exact --test-threads=1
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::window_body_style::tests::n013_native_gallery_preview_is_read_only -- --exact --test-threads=1
```

파일 표적은 원래 바이트, 동일 바이트의 다른 원본, 변경된 원본, 잘못된 번호 참조, 기존 대상·설정, 다른 업무와 양형식 자료를 대조한다. HWND 표적은 읽기 전용 상태에서 저장 선택 취소와 승인, 양형식 문서 및 프로필/번호 설정 보존을 다룬다. 승인 중 탭 전환은 제품이 기존 스코프 비교를 사용하나 이 후보의 새 HWND 사례에는 직접 주입하지 않았다. 공유 슬롯으로 Cargo와 HWND는 실행하지 않았다.

## 대상 업무의 사본 정책

`f2c4132c`의 no-clobber 게시만으로는 업무 루트 잠금을 검사하지 않았다. 후속은 기존 새 문서 저장처럼 검사된 부모의 정규 경로를 기준으로 모든 연결 루트에서 소유 업무를 찾는다. 소유 업무가 있으면 `prepare_copy`와 `publish_copy`로 넘긴다. `publish_copy`는 보호 및 대상 존재 여부를 재검사하는 `commit_copy`에서 표준 no-clobber 게시를 호출한다. 업무 밖 경로도 동일한 게시 포트를 사용한다. 검토 업무 세대 잠금과 원본 읽기 핸들은 게시까지 유지한다.

표적은 검토 업무와 다른 소유 업무의 루트 보호·하위 폴더 보호·검토 후 대상 선점 거절, 업무 밖과 허용된 업무 안 경로의 정확한 바이트 게시, 원본과 업무 스냅샷 보존을 검사한다. 양형식 자료와 설정 원본 검사는 위의 별도 기존 표적에 있다. 새 Cargo 빌드나 실행은 하지 않았다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --test n013_style_gallery_preview n013_style_gallery_export_obeys_destination_workspace_copy_policy -- --exact --test-threads=1
```
