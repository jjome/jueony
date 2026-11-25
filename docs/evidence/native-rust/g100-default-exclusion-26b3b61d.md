# G100 기본 제외 표적 · 26b3b61d

실행 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 근거 기준 `737a20cc`. 기존 기본 스위트의 `jueony_editor_native-463aed2e32cd5052.exe` 하니스를 사용했다. SHA-256은 `935b693234e5b53d1e7f1b8be33b6e002416275f1c2152a06c140e04b081917a`다.

폐기 프로필에서 `note_editing::tests::invalid_footnote_styles_leave_native_undo_and_redo_intact --exact --ignored --nocapture --test-threads=1` 실행 결과 1건 통과, 종료 0, 0.47초. 기존 G100 합성 입력 7종의 HWP 및 HWPX 14개가 잘못된 각주 스타일을 거절하고 Undo/Redo를 보존했다. 입력 전후 SHA-256이 모두 일치했다.

원시 로그, 종료 코드 및 입력 지문은 `build/rhwp-wrap/validation-g100-26b3b61d`에 있다. 새 빌드나 픽스처 수정은 없었다.
