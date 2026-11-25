# NR-14 A021 c7659301 설치 검증

제품 `c76593013ef699c66c6ce575d895b91187387525`의 오프라인 키트를 전용 설치 경로와 빈 폐기 Known Folder에서 검증했다.

| 파일 | SHA-256 |
| --- | --- |
| package.json | `03b68f4f20aa9f48a74120a845793f02d9229d441c485ac31eefba9396d06813` |
| jueony-editor-native.exe | `410463a636b9eb7073fc3380d85397c68612befa29f3f686134ca9464dd2bd5f` |
| jueony-doc.exe | `bf8c0b68d0444700f2f190f4afb4e23403401677e4b2cddb55f2073e0e5d5730` |

두 쪽·두 구역 합성 본문의 둘째 쪽으로 이동해 본문 캐럿을 두었다. 메뉴 1669·1670은 각각 둘째 구역의 전체 쪽 빈 머리말·꼬리말 선언을 확인창에 표시했다. 기본 취소 단추를 선택한 뒤 기존 바이트가 보존됐고 같은 메뉴를 다시 열 수 있었다. 승인한 작업 사본을 저장하고 설치 CLI로 같은 형식을 재열었다. 둘째 구역에만 빈 직속 선언이 생겼으며 다른 구역과 본문은 보존됐다. 기존 Undo 메뉴 한 번으로 선언이 사라진 사본을 다시 열었다. HWP/HWPX의 네 조합이 모두 통과했다.

새 이름 저장 대화상자를 통한 자동 게시 시도는 실패했다. 최종 시험은 원본을 복제한 별도 작업 사본에 기존 저장 메뉴를 사용했고 승인·Undo 결과마다 별도 사본을 만들어 재열었다. 초기에 재사용한 탭 간격 자료는 생성 포트가 거절해, 최종 검증은 단순 두 구역 자료로 다시 수행했다.

```powershell
& scripts/native-verification/Test-InstalledA021StoryCreation.ps1 -Kit <c7659301-offline-kit> -ScratchDirectory <new-isolated-path> -Fixture apps/editor-native/tests/fixtures/a021-two-section.hwpx
```

원본 HWPX SHA-256은 `adb94a907ebcda434cba403a87600b68f9c5427d4caa43bce635d5c4b3dbe944`, 원본 HWP는 `4c816eb0e1acdde0eebbd96de7f12beb54c792a458f156f068e2a698027fb9f8`이다. 모든 검증 후 동일했다. 원시 로그 `build/rhwp-wrap/a021-installed-simple.log`의 SHA-256은 `c8a071c413150de7d7b1022194bc95876e7ba1dd5f839a9f58741593e04e95d7`이다. 이 제품에서는 A021만 실행했다. 실제 공급자와 대형 Rust 링크는 사용하지 않았다.
