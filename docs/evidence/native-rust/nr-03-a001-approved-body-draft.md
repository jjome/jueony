# NR-03 A001 새 본문 초안의 내부 승인

기준 커밋은 `7d98fa29c0f08b3ab84a44a967a1620e014ad1c9`이다. 공식 256패치 준비 엔진 `2d33cc40da36477e`와 작업 04의 읽기 전용 링크 캐시를 재사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`, 엔진 RLIB SHA-256은 `4e551c6ae8ba8805064a74eab8f8f3729eb3e00d999d15b7e5d794857b2cf406`이다. 기준 소스의 OCR 모듈에 필요한 Windows 바인딩은 같은 작업 04 캐시를 사용한 작업 17의 기존 바인딩을 재사용했다.

`WindowState::review_new_body_draft`는 제목 없는 새 탭을 열기 전에 한 문단의 초안 전체를 표시한다. 빈 문단, 제어 문자, 1,024자를 넘긴 초안은 거절한다. 취소가 기본 버튼이다. 승인에 묶인 업무·채팅·저장소 세대를 탭을 열기 직전에 다시 읽는다. 엔진은 새 본문을 별도 미리보기에 준비하고 기존 새 탭 게시 경로를 사용한다. 미완료 입력은 강제로 확정하지 않는다. 이 단계의 진입점은 내부 호출이다.

## Windows 표적

실행한 명령은 작업 트리의 `build/rhwp-wrap/n045-app/a001-body-draft/build-target.ps1`에서 로컬 Rust 1.93.1과 기존 GNU 도구로 표적 하니스를 링크한 뒤 같은 경로의 `run.ps1`에서 아래 필터를 실행하는 방식이다. 결과는 그 경로의 `build.log`, `windows-test.log`, `windows-test.stderr.log`에 있다. 이 로컬 캐시 없이 재현하는 경우 동일 준비 엔진을 사용하는 Windows 도구 환경에서 동일한 Cargo 표적 필터를 쓸 수 있다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features model-loopback-tests,native-isolated-desktop-tests a001_approved_body_draft_opens_only_a_new_tab_in_both_formats -- --ignored --nocapture --test-threads=1
```

격리된 Win32 데스크톱과 폐기 프로필에서 실제 모달로 1건 통과했다. 두 형식에서 잘못된 초안 거절, 승인 창에 표시된 Unicode 및 공백 보존, 취소, 창이 열린 동안 업무 전환 후 승인 거절, 승인 후 새 탭 한 개만 생성, 기존 탭의 본문과 리비전 및 원본 파일 바이트 보존을 확인했다. 새 탭은 파일 경로 없이 열렸고, 합성 경로를 명시적으로 선택한 저장 API 호출로 HWP와 HWPX 파일을 만들고 재열어 본문을 정확히 대조했다. Windows 파일 선택 모달은 실행하지 않았다. 모델 작업과 결과 검토가 생성되지 않았고 외부 호출은 없었다.

`git diff --check`도 통과했다. 일반 메뉴, 외부 모델 연결 및 전체 애플리케이션 회귀는 이 단계에서 실행하지 않았다.
