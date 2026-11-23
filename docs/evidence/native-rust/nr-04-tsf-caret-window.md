# NR-04 화면 캐럿과 TSF 좌표 검증

2026-11-23 · Windows x64 GNU · 개발 빌드

잠긴 Windows 앱 빌드 검사에서 22개 라이브러리 검사, 19개 앱 검사와 실제 Win32 렌더링·UI Automation, 10개 공개 통합 경로가 통과했다. `build/rhwp-wrap/test-editor-tsf-caret.log`의 SHA-256은 `70530ec47ae565c5e05572ef9a6ceb3daf863dc6e08e15ea3cd47eece09f8f1c`다.

실제 Korean IME 프로필 `0x0412`, 배율 100%, DPI 96에서 조합 중의 글자 위치를 읽었다. 검사 뷰포트의 화면 좌표는 `(34,57)–(1068,808)`이고, 조합 문자열 ACP 0의 캐럿은 `(268,213)–(269,227)`, ACP 1의 캐럿은 `(278,213)–(279,227)`였다. 조합 중 본문은 빈 상태였고 확정 뒤 `한 `이 됐다. `build/rhwp-wrap/korean-ime-scaled-desktop.log`의 SHA-256은 `f6ac3f5a8962a86332f102545b511102a336f35f3c08ad62f6fd52a2f7f4ab7a`다.

음수 모니터 원점과 150% 좌표 변환은 단위 검사에서 확인했다. 실제 다중 모니터 이동과 문단 중간·여러 줄 조합은 다음 검증 범위다. [렌더링 계약](../../../apps/editor-native/.dosa/render.md) · [TSF 계약](../../../apps/editor-native/.dosa/tsf.md)

TSF 어댑터는 본문과 전체 표 셀 주소, 문서 ID와 버전의 일치를 요구한다. 주소가 다른 셀로 옮기거나 같은 문자로 새 버전을 여는 경우 이전 캐럿 좌표를 지운다. Windows TSF와 TextStore 대상 테스트 9개가 통과했다. `build/rhwp-wrap/test-editor-tsf-locations-focused.log` SHA-256은 `f60d2b5c2de1e99a08e536ca46ca8649f4e81dbdcd15fc3641cd52a42ae4ff35`다.
