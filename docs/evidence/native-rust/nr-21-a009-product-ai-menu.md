# NR-21 A009 제품 AI 메뉴

기준 `19c809bdc76e0396182d10ac86b4c2ee29db8c09`, 고정 엔진 `14adbbf83c779371`(255패치). Win32 명령 `1641`은 일반 본문 현재 스타일과 사용자가 입력한 한 줄 새 이름을 앱에 고정한다. 사본 저장·재열기 검사가 끝난 뒤 기존 N045 정책·전송 동의 경로로 고정 안내 문구만 전송한다. OpenAI Responses 지정 모델의 도구 응답은 슬롯 0 한 건으로 제한한다. 이름, 스타일 ID, 파일 경로, 참조 범위는 로컬 승인에 사용한다.

응답 후 별도 편집 확인을 받는다. 기존 승인 큐의 소비와 A009 내부 객체에서 탭·문서 리비전·스타일 참조·디스크 원본을 확인한 뒤 한 번 적용한다.

```powershell
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --bin jueony-editor-native
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a009_release_menu native_openai_a009_style_rename_winhttp --ignored --nocapture --test-threads=1
```

로그는 `build/rhwp-wrap/a009-release-check.log`와 `build/rhwp-wrap/a009-release-win32.log`다. 외부 계정이나 실제 OpenAI 엔드포인트는 사용하지 않는다.

최종 ID 1641 기준 일반 바이너리 검사와 표적 4건이 통과했다. HWP·HWPX 실제 메뉴에서 전송 취소, 별도 편집 취소, 탭 전환, 승인 메시지 재생 거절, 사본 저장·재열기와 단일 Undo를 대조했다. 같은 바이너리에서 `win32_menu_ids_match native_paragraph_style_rename --nocapture --test-threads=1`를 실행한 로그는 `build/rhwp-wrap/a009-release-regression.log`다. 기존 G086·A043·A049 ID를 유지했으며 기준 메뉴·WM_COMMAND 및 검수 스크립트에서 1641은 미사용이었다.

## 618855bc 통합 후보

기준은 `618855bc452616c4fe9d2a16326cc863344f6d2e`이고 원본 A009 후보는 `118aebd3d4fbd01881cccc9836a377401fe22230`이다. A044(1640), A045(1643), A049와 N006 기준 변경을 유지하고 A009에 1641만 추가했다. A033의 1642는 이번 변경 범위 밖이다. 준비 매니페스트의 패치 255개 해시가 기준 패치와 일치했다.

위 명령의 타깃 디렉터리를 `build/rhwp-wrap/a009-target`으로 지정하고 `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`으로 동일 GNU 캐시를 재사용했다. 통합 표적은 `native_openai_a009_release_menu native_openai_a009_style_rename_winhttp native_openai_a045_master_line_menu win32_menu_ids_match native_paragraph_style_rename --include-ignored --nocapture --test-threads=1`이다. 로그는 `build/rhwp-wrap/a009-rebase-check.log`와 `build/rhwp-wrap/a009-rebase-win32.log`다.

통합 후보에서 일반 바이너리 검사와 Win32 표적 7건이 통과했다. A009 양형식 제품 메뉴와 슬롯 검증, 수동 이름 바꾸기, ID 왕복, A045 및 동일 실행 파일의 A044·A049 회귀를 검사했다. A044·A049 로그는 `build/rhwp-wrap/a009-rebase-shared-regression.log`다. 전역 명시 레지스트리 ID 121개는 모두 고유했다.

## acc51bb7 통합 후보

기준은 `acc51bb75cf8642527be88f2d8263fc783ff2320`, 이식 원본은 `9f24dbac7552c5646269cb2617c33047be4c3d0b`다. 메뉴와 Window 충돌은 기존 A033 1642, A044 1640, A045 1643, A046 1644, A049 1798, G086 1702 및 수동 문단 스타일 이름 변경 1582를 유지하고 A009 1641만 추가했다. N006 변경과 기존 검수 소스는 보존했다. 기존 분기에서 삭제된 줄은 합쳐진 분기로 교체됐으며, 동의·후속 검사에서 A033의 셀 검증과 A046의 삭제 구분을 유지했다.

같은 `a009-target` 캐시에서 일반 바이너리와 표적 `native_openai_a009_release_menu native_openai_a009_style_rename_winhttp native_paragraph_style_rename win32_menu_ids_match --include-ignored --nocapture --test-threads=1`를 검증했다. 로그는 `build/rhwp-wrap/a009-acc51bb7-check.log`, `build/rhwp-wrap/a009-acc51bb7-memory.log`, `build/rhwp-wrap/a009-acc51bb7-win32.log`다.

정확한 이식 소스에서 일반 오프라인 --bin 검사와 양형식 Win32 표적 4건이 통과했다. 링크 검사는 가용 물리 메모리 4,640,520 KiB에서 시작했다.
