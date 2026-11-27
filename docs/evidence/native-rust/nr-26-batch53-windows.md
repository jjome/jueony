# NR-26 53차 Windows 실행 근거

최종 B079·N011 후보 `c64e7e1bda80494b9f9ed2a588e49d6b44fb2c5b`는 일반 전체 타입 종료 0, 격리 타입 종료 101이었다. 최초 E0282는 `window_footnote_test.rs:1057`의 G099 시험 클로저 `initial` 타입 추론이다. 최초 로그 `build/nr26/batch53-b079/type-isolated.log` SHA-256 `3ACBF90991C9DBEDDF5F9F15EB8C5FF6B259755A8F9705932AB4F151B600EA96`. 시험 인수에 기존 호출과 같은 `Option<(usize, usize)>`만 명시했다.

실행 소스 `33ec7629acb37578e5093483dfadf85582c51539`, 트리 `9166781ddd73f7fc26e9e46f311764c8adf523ba`, 아카이브 SHA-256 `95033B178376DC5CF791590CAB4F8576543A8E6B671E1D319483FC6F17CB8E39`. 공식 257 준비 엔진 `ccf528d99a449241`, Windows GNU `--release --locked --offline --jobs 1`. 일반·격리 전체 타입, 공식 래퍼 링크·생성기, 격리 앱 단일 링크와 exact, 공식 래퍼 exact 순으로 실행했다. 다른 컴파일러가 감지된 경우 종료를 기다렸다. 일반·격리 타입 및 앱 링크 종료 0.

| 실행 범위 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 16 | 2 |
| 공식 래퍼 | 10 | 1 |
| G038 시료 생성기 | 1 | 0 |

G038 두 리프와 한 리프의 HWP/HWPX 앱 및 래퍼, G099 실제 혼합 각주 역선택과 대체 파일 거절, G091 선택 윤곽선·복구, 일반 Ctrl+Enter·표 메뉴 및 B079 기존 캡션 메뉴, N013/N015/N023 대조는 통과했다.

- G091 앱 `window_table_caption_test.rs:2685`에서 `textbox.story_runs`가 없어 종료 101. F2·글자 입력·다시 그리기·보호·재열기·Undo에 도달하지 않았다. 공식 래퍼 `cell_search_geometry.rs:320`도 원본 Rectangle 런 후보가 있었으나 `story_runs`가 없어 종료 101이었다. 최초 입력은 HWP다.
- G113 HWP 메뉴는 보호 및 팝업 중 잠금·정상 적용·재열기·Undo를 통과했다. 이후 셀 대조가 52차 지문 실패 단계를 통과했으나 `window_body_font.rs:782`에서 HWND 입력 뒤 `cell_view_active()`가 거짓으로 종료 101했다. 셀 내 메뉴 거절 단언 전이다. 기존 HWPX·양형식 대표 글꼴 앱과 공식 래퍼 두 대조는 통과했다.

N011 exact는 HWPX 스타일을 합성 HWP에 사본 가져오기 후 재열었다. 원시 진단에서 문단·글자 테두리 일치, 탭 0, 7개 글꼴 슬롯 일치, 문단/글자 리소스 `Ok((1, 0))`, 대상 DocInfo 재구축 가능을 확인했다. 기존 정규 GUI 스타일 사본 실패는 이 표적 범위 밖이다. B079 폐기용 단계 모델 시험은 `--exact --ignored` 한 건을 실행해 두 번째 저장 캡션 줄 보존을 확인했다. N009 합성 HWP raw는 `--exact --include-ignored`에서 동일 폭 저장값 3→9, 원시 명령 밖 필드 바이트·이웃·재열기·checkpoint를 확인했다. 두 증명은 일반 제품 지원 판정과 분리한다.

G038 생성기는 정상·보호 각 파일을 새 별도 폴더에 읽기 전용으로 생성했다. 앱 전후 지문이 일치했다.

| 새 시료 | SHA-256 |
| --- | --- |
| two-nested-leaves-order.hwp | `BB90413CF5B4EAFECB67FC50BD2C277A14A3A259769174FACC199820D04FBF37` |
| two-nested-leaves-order-protected.hwp | `409986C4DFD83A93AF33FCF2172E2220E8D3188D58C03B7C710EE066EE66AB37` |
| two-nested-leaves-order.hwpx | `B481C11DB0A4FD8FDD9940BE22E2911E0AEF0FE06BFA73862E56235D592C8021` |
| two-nested-leaves-order-protected.hwpx | `81B99334E52BA8B5B9B178F1A28930F3F9B45988F9DB63EA9AA91152A7E505F5` |

원시 실행 경로 `build/nr26/batch53-test-type`. 명령, 등록명, 종료 코드, 로그 지문은 `*-command.json`, `app-results.json`, `non-app-results.json`에 있다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | `43E293D0115A1FF6DE35C4BE5FCED9455F979402968D116F6401C90B87CEC6B8` |
| optional-wrapper.exe | `0362EC4E7473C4C2231EE6CC79989C767790DCF64D3647CBCCD8A808DF7BF55F` |
| nested-export-wrapper.exe | `FC881D6687E8E33C2BD64E679979753F7390F3BAA70442056798ED1D8CC725F8` |
| app-results.json | `2E27EA13CBB18F0D48917DAB9CDDE5F2C6A9EBEE5DDC3E45B9D88BEFBCB5DAA9` |
| non-app-results.json | `FBD9481730BF934E57D05236F82B4C1EA9EFE76C85BF5BD4DCBE9766EDE684DB` |
| N011 exact 원시 로그 | `A16DB27AF31EE66D54B308556280319BC7A4380C1CE6AEE02D69DD29C6119CB4` |
| B079 exact 원시 로그 | `03A2C2E2D82A64DA151E36B9CECEC89F26DD535D995F7F2A8F18190476F21A59` |

e6d ZIP `277E29EB4531B781F6BC075FF54A1690F5F4E6EC9618302F7CAB71AC65EF04EA`, 영수증 `3043459F6722E138CE9066CFEA45A9FA1FC08249AAD525A7A51FBE3BC93C3DDF`, a43/e2 ZIP 및 이전 원시 로그를 포함한 4,086개 경로와 기존 시료 경로 56개의 전후 지문이 일치했다. 운영 데이터·설치, 외부 계정 및 물리 장치는 사용하지 않았다.
