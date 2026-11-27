# NR-26 69차 Windows 실행 근거

승인 main `212e694ba9f5c4052591ee544cd1bb8be590375d`, 최초 동결 `992efb9e546f57ed0c4920cbba62ce162e6a53e6`. 최초 격리 타입 exit 101, `preview_table_cell_size.rs:218`에서 존재하지 않는 crate module을 통한 `CellCoordinate` 해석 E0433. 원시 `build/nr26/batch69/type-isolated.log` SHA-256 `A8D196EE1AED4DD790BB37EEE40E50486839F686AF66F3FF6C9D9875C989E150`. 일반 타입과 링크는 최초 소스에서 실행하지 않았다.

승인 보정 `33afc1171046f37e46b6fcc62662b83c8ea5a09a`는 기존 import를 사용하는 한 줄만 다르다. 트리 `70cc2b889f4884b0d993c3c33a5e3d09cd778bad`, 아카이브 SHA-256 `0885A73B662BDB4A609C544360872B0FF97925E65665D6FE4179260E3DD482D1`. 공식 257 `ccf528d99a449241`, Windows GNU release locked offline jobs 1. 격리 전체 타입, 일반 전체 타입, 공식 래퍼, 격리 앱 단일 링크, 일반 앱 bin을 순차 실행했다. 타입과 링크 exit 0, 격리 driver의 한 시험 실패로 상위 runner exit 1.

| 실제 exact 부모 | 통과 | 실패 |
| --- | ---: | ---: |
| 격리 앱 | 9 | 1 |
| 공식 래퍼 | 2 | 0 |
| 일반 앱 | 1 | 0 |
| 합계 | 12 | 1 |

- N007 합성 HWP A036의 실제 동의·취소·재실행은 `native-isolated-desktop-tests,model-loopback-tests`의 부모·자식 각각 1건 통과했다. 기존 평면 A036과 수동 HWND, 숨은 주석 꼬리와 좁은 삽입·역삭제 래퍼, 일반 bin의 빈 꼬리 엄격 진단도 통과했다. 일반 빌드는 실험 feature 없이 검사했다. 실제 제공자는 사용하지 않았다.
- N029 용지 크기·위 여백 조합, 이전 방향·네 여백 및 단일 위 여백 대조가 통과했다. N015 기존 v12 양형식 재시작·첫 프레임 교체 거절이 통과했다. N011은 보류했다.
- N015 `n015_three_direct_owners_have_ordered_hits_with_one_frame_in_both_formats` 한 건은 exit 101. `window_table_caption_test.rs:866` 첫 HWP 프레임 픽셀 단언에서 Win32 `GetPixel` 관측 `[255, 16711680]`과 기대 `[255, 0]`이 달랐다. 합성 시료는 빨강·파랑 PNG이며 관측값은 해당 COLORREF와 일치한다. 이 단언 이후의 같은 프레임 소유·클릭 순서와 HWPX는 미도달이다. 최초 stderr SHA-256 `780B51ABFC75F8F5E47F2543019FD2B55B5F5E85C91CBEBA6778F6A9E9034BAC`.

원시 `build/nr26/batch69-coordinate-fix`. FQN·명령·종료·원시 지문의 `results.json` SHA-256 `F0329635A1DF7BD36DF761C25F65582261094AFBF4AE34704D2E91D02EA304FE`. 격리 EXE `E9ACC8ABAAFDE8E102EE2F3F7F5661284F8C91F8270342A0C15DAD117981BA78`, 격리 타입 `8549CAAB3773908C9923DF6D0387884A12AA5EC4337D08F1ADC8F61727D58ACE`, 일반 타입 `8467F78EDD6AF42FCDB0B0A5A0D530870C5AE5B8DBFDD0F5B678DEA3F22B60CF`. 폐기 시료 26개 및 최초 실패를 포함한 보존 목록 2,696개의 지문이 전후 일치했다. 사용자 파일, 운영 설치, 원격은 사용하지 않았다.
