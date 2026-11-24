# NR-15 / B072 글상자 단독 합류

부모는 `9d7a569d`다. 기존 글상자 wrapper·Host API에 본문 직속 사각 글상자의 페이지 좌표와 Win32 메뉴 1520을 연결했다. 기존 수식 렌더러와 공급자 구현은 그대로 사용했다.

Windows GNU 캐시에 연결한 `rustc --test` 빌드에서 `native-isolated-desktop-tests,model-loopback-tests`를 사용했다.

```powershell
& 'build/rhwp-wrap/nr15-9d/harness.exe' --include-ignored --test-threads=1 --nocapture native_openai_rewrite_wire_integration native_claude_rewrite_winhttp_integration native_gemini_rewrite_winhttp_integration native_hyperclova_rewrite_winhttp_integration native_body_footnote_modal native_body_endnote_modal native_business_form_menu native_selected_textbox_modal ink_matches_in_hwp_and_hwpx_hwnds
```

10건 통과, 실패 0건. 실제 HWND 글상자 테스트에서 HWP/HWPX 각각 잘못된 대상의 거절, 취소, 승인, 같은 형식 재열기, 한 번 Undo, 원본 바이트 보존을 확인했다. 각주·미주, 사본 양식 승인, 네 합성 공급자, 양형식 분수·제곱근 픽셀 회귀가 통과했다. 실제 공급자 계정은 미실행이다. 전체 로그는 `build/rhwp-wrap/nr15-9d/verification.txt`에 있다.
