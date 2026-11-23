# NR-02~NR-06 첫 네이티브 문서 경로

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드 · 엔진 `1bf746d86ab660f6`와 패치 253개

24개 테스트가 통과했다. 로컬 로그 `build/rhwp-wrap/test-editor-frozen.log`의 SHA-256은 `c58f58e800d423575d939c6727fd968a9a6efad4ad9a936e891c7ab6b3ab7b86`이다. 검증한 앱 Cargo.lock SHA-256은 `d2b822afb0a455056e4c114800cdb06ce9395a304c556e9522a29ddb2e346e76`이다.

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Component Editor -Action Test -Offline -IncludeIgnored
```

| 경로 | 확인한 동작 |
| --- | --- |
| Win32 창 | 문서 엔진의 빈 A4를 실제 HWND에 Direct2D로 표시했다. 창 크기를 바꿔 다시 그리고, UI Automation의 독립 호출에서 창 이름과 HWND를 확인했다. |
| 화면과 입력 | 첫 문단의 확정 한글·서러게이트 쌍을 받아 실제 본문을 바꾸고 다시 그렸다. Backspace가 보조 평면 문자를 하나의 문자로 지웠다. 첫 쪽의 텍스트 런과 표 윤곽은 엔진 배치에서 가져온다. |
| 문서 편집 서비스 | 오래된 버전·잘못된 UTF-8 경계·엔진 실패에서 원문과 버전을 보존했다. Jueony 공개 파사드에서 새 문서 생성, 본문 교체, 쪽 배치, HWP/HWPX 인코딩과 재열기를 실행했다. |
| 실제 파일 저장 | 두 형식 모두 새 경로에 저장하고 다시 열었다. 기존 바인딩 업데이트, 외부 변경 거절, 기존 대상에 새 이름 저장 거절, 확장자와 실제 형식 불일치 거절과 임시 파일 정리를 확인했다. |

현재 첫 쪽 미리보기와 첫 본문 문단의 끝에 확정 문자를 입력하는 경로다. TSF 조합, 편집기 선택·캐럿, 실행 취소, 파일 대화상자, 편집 영역 접근성, 다중 모니터 DPI 실측은 별도 작업이다. [앱 호출 테스트](../../../apps/editor-native/tests/native_document_flow.rs) · [파일 테스트](../../../apps/editor-native/tests/native_file_flow.rs) · [작업표](../../native-rust-progress.md)

## 렌더 대상 재생성

격리 Windows 데스크톱의 실제 편집기 HWND와 Direct2D 렌더 대상에서 115% 확대와 합성 DPI 144를 사용했다. 정상 `EndDraw` 뒤 `D2DERR_RECREATE_TARGET`를 테스트에서 한 번 주입해 새 대상과 PNG 비트맵의 재생성, 본문·그림·캐럿 픽셀과 캐럿 좌표 일치를 확인했다. 일반 `E_FAIL`은 재시도 없이 전달했다. 물리 장치 분리는 시행하지 않았다. Windows 렌더 테스트 8개가 통과했으며 `build/rhwp-wrap/test-editor-d2d-target-loss-windows.log` SHA-256은 `ac5dd96ad95251871e8a6364db4cfc3ee5d8af57a4bf1a97f8de3454e902180d`다. [Direct2D 렌더링 계약](../../../apps/editor-native/.dosa/render.md)
