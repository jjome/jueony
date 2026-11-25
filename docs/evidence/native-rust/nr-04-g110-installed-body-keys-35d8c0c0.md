# NR-04 / NR-10 G110 설치본 본문 줄 경계와 굵게

지정한 `35d8c0c0268be05586946bdc22305e680172037d` 오프라인 키트에서 실행했다. 엔진은 `2d33cc40da36477e`와 패치 256개, 매니페스트 SHA-256은 `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb`이다. 검증된 정규 설치 스크립트를 빈 격리 Known Folder와 폐기용 설치 폴더에서 사용했다.

설치 편집기에 기존 검수기의 `WM_CHAR` 방식으로 반복 합성 문자열 179 UTF-16 단위를 일반 문단 하나로 입력했다. 설치 CLI로 HWP도 만들었다. 두 입력 모두 저장된 둘째 줄 시작이 UTF-16 오프셋 61였다. 실제 테스트 소유 전경 HWND에 Right 60회를 전달한 뒤 `Shift+Right` 두 번과 `Ctrl+B`를 보냈다. 예상 선택 범위는 반개방 `[60, 62)`이다. 같은 Shift 입력 뒤 굵게 메뉴를 실행하는 대조도 했다. 공유 클립보드, 물리 IME, 전역 키 설정은 사용하지 않았다.

두 형식 모두 편집 및 저장된 사본 재열기 프로세스가 정상 종료했다. 본문은 유지됐지만 단축키와 메뉴 대조 모두 저장 사본의 굵게가 반영되지 않았고, 기대 범위의 첫 글자인 오프셋 60의 단언에서 실패했다. `Ctrl+B` 전달, 줄을 넘는 실제 선택 형성, 서식 적용 중 어느 곳의 문제인지 이 증거만으로 판정할 수 없다. Undo를 한 번 호출해 별도 사본을 만들었으나 성공한 굵게 편집이 없어 서식 Undo 검증은 미완료다. 저장·Undo 사본의 본문 run은 모두 비굵게였다.

```powershell
& ./scripts/native-verification/Test-InstalledG110BodyKeys.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch
& ./scripts/native-verification/Test-InstalledG110BodyKeys.ps1 -Kit $verifiedKit -ScratchDirectory $separateScratch -MenuBold
```

검사 하니스와 근거만 추가했다. 제품 코드와 설치 키트는 변경하지 않았다. 실제 HWND 및 실행 결과는 `build/g110-installed/final.log`, 메뉴 대조는 `build/g110-installed/menu.log`에 있다.

최종 HWND는 HWPX 0x538052E, HWP 0x2430600이었다. 입력 원본 SHA-256은 각각 170054fbcd218b10fda3a70d8af9a9fb8cc0b65a779e80e522c38dae79bc9f27, ff10c9e8887a2b97ce42e9ed71c0095170f3fd11ab814c6548f134055f779353이며, 두 지문을 서식 단언 전에 다시 확인했다.

## 포인터로 선택한 뒤 굵게 메뉴 검증

동일 설치 키트에서 본문을 58% 쪽 맞춤으로 연 화면으로 좌표를 확인했다. HWPX `0x69404FC`와 HWP `0x4A6062C`의 클라이언트 좌표 `(675,132)`에서 첫 화면 줄 끝의 `하` 앞을 눌러, `(359,145)`의 둘째 화면 줄 첫 `가` 뒤까지 드래그했다. 해당 HWND에만 포인터 메시지를 보냈다. 저장 파일의 줄 캐시 `61`은 이 화면상의 경계와 다르므로 포인터 단언에는 사용하지 않는다. 캡처에서는 두 줄과 입력 위치를 확인했으나 선택 강조 띠 자체를 명확하게 판독할 수 없었다.

일반 `굵게` 메뉴를 사용한 결과 두 형식 모두 UTF-16 `[43, 46)`의 `하 가`만 굵게 저장됐다. 다른 문자와 글자 모양·원본 SHA-256을 대조했다. 편집 사본을 새 프로세스에서 재열고 Undo 한 번의 별도 사본과 원본의 글자 모양이 일치함을 확인했다. 저장·재열기 프로세스는 정규 종료했다. 실제 `Shift+방향키` 및 `Ctrl+B`는 기존 미확인 범위다.

```powershell
& ./scripts/native-verification/Test-InstalledG110BodyKeys.ps1 -Kit $verifiedKit -ScratchDirectory $newScratch -Pointer 675,132,359,145
```

화면 크기나 배율이 다른 환경에서는 `-CapturePointerLayout`으로 좌표를 다시 확인한다. 결과 JSON과 전후 화면은 `build/g110-pointer/screen`에 있다.
