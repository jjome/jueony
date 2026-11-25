# NR-23 N040 정규 제품 공문 붙임 확인

제품과 근거 기준은 `c76593013ef699c66c6ce575d895b91187387525`다. 정규 키트의 `offline-kit/package`에서 전달받은 SHA-256 세 개를 검증했다.

| 파일 | SHA-256 |
| --- | --- |
| package.json | `03b68f4f20aa9f48a74120a845793f02d9229d441c485ac31eefba9396d06813` |
| GUI | `410463a636b9eb7073fc3380d85397c68612befa29f3f686134ca9464dd2bd5f` |
| CLI | `bf8c0b68d0444700f2f190f4afb4e23403401677e4b2cddb55f2073e0e5d5730` |

빈 샌드박스 Known Folder에 합성 업무만 구성했다. 실제 MacroLibrary에서 붙임 생략 시 기존 본문을 검토하고 취소했다. 한글·보조 평면 문자를 넣어 같은 검토를 확인한 뒤 취소했다. 두 취소에서 저장 창·새 탭·새 파일이 생기지 않았다. 기존 대상 저장 거절, 승인한 새 HWPX의 별도 탭과 실제 저장 문구, 별도 GUI 프로세스 재열기 및 정상 종료를 확인했다. 원본·기존 대상과 재열기 전후 사본의 지문이 유지됐다. 붙임 생략 대조는 검토·취소까지다.

종료 코드 0. 실행 도구에서 회수한 결과 로그는 아래와 같다.

```text
PASS exact review and cancellation, enclosure [].
PASS exact review and cancellation, enclosure [합성 붙임 📝 𐀀].
PASS existing output rejected.
PASS HWPX approval, new tab, separate process reopen. SHA-256 CA6BF4ACAB4F994FA79CB79C7A2CC3ED269E728A83BD352C27DE89D9FE7AC88B
```

[하니스](nr-23-n040-installed-enclosure.ps1)에 `-SourceRoot`로 기준 저장소, `-InstallDirectory`로 정규 키트의 `offline-kit/package`, `-ScratchDirectory`로 새 폐기 경로, 세 SHA-256 인자에 표의 값을 지정한다. 빈 폐기 프로필에서 재현한다.
