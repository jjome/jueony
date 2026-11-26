# NR-23/G088 고정 구역 단 전환 기록

기준은 `d6cb0531356ba82a34b738c0ac6fb227182653dc`다. 기존 G088 완료 범위는 [업무 기능 계획](../../features/04-macros-and-business.md)에 있다. [구역 단](nr-13-columns.md)과 [A040](nr-13-a040-agent-columns.md)의 증거를 바탕으로 기존 래퍼의 일반 가로쓰기 구역 검증과 같은 setter를 재사용했다.

MacroLibrary의 별도 대화상자에서 기존 구역 단 ID 1511·1514를 사용한다. 기록은 현재 1단·간격 0에서 2단·간격 1200 HWPUNIT으로, 또는 그 반대로 전환한다. 실행은 스키마 23에 기록된 방향·구역·형식과 현재 상태가 일치할 때만 검토를 제시한다. 검토 전에 동일 형식의 폐기용 사본을 저장해 다시 열고 대상이 한 쪽에 머무는지, 전체 쪽 수와 이웃 쪽 조판이 같은지 확인한다. 승인 뒤 편집기·본문 캐럿·리비전·원본 파일 신원·형식·업무/정의·기록과 TSF 상태를 다시 확인한다. 기록 게이트 안에서 승인한 이전 상태를 대조하며, 새 등록이나 동일 레시피 유지가 실패하면 기존 트랜잭션이 편집을 원복한다.

## 실행 결과

공식 캐시를 읽어 Windows GNU rustc 1.93.1로 래퍼와 앱 라이브러리를 컴파일했다. 격리 Win32 테스트 하니스는 단일 스레드 링커로 생성했다. 하니스 SHA256은 `6cc5562dfb2cffa2d81a95cb553f0186768e9fe6a060a589ff5f4bf80b49ea05`다. 각 표적은 `editor-tests.exe <이름> --include-ignored --test-threads=1 --nocapture`로 실행했으며 로그는 worktree의 `build/rhwp-wrap/nr23-g088-columns/<이름>.log`에 있다.

- `fixed_columns_macro_replays_both_directions_and_formats` 통과. HWP·HWPX 각각 양방향, 매크로 목록과 실제 검토 모달, 취소, 같은 바이트 원본 교체, 업무 전환, 기록 게이트 잠금, 무변경 Undo, 정상 승인·재생, 단일 Undo, 같은 형식 재열기, 이웃 쪽 조판·원문·용지 설정·원본 바이트 보존을 확인했다. 기존 본문 치환 레시피도 함께 읽었다.
- `hidden_win32_equal_columns_menu_round_trips_both_formats`, `native_openai_a040_section_columns`, `section_page_setup_recording_keeps_edit_and_publication_atomic`, `section_default_tabs_macro_records_replays_and_rolls_back`, `section_line_numbers_macro_records_replays_and_rolls_back` 각각 통과했다.

합성 자료와 폐기 프로필을 사용했다. 새 구역 단 매크로의 AI 전송, 정규 설치 키트, 전체 테스트 및 여러 쪽·복합 구역은 이번 검증 범위 밖이다.

## 조판 비교 메모리 보완

기준 후보는 `65a9d7d786512dc96ccde54d87df1093ce1cd422`다. 빈 범위로 전체 쪽 수만 읽는다. 대상 앞과 뒤의 모든 비대상 쪽은 문서별 최대 네 쪽씩 읽어 같은 범위의 전체 쪽 조판을 대조한다. 전체 쪽 수에 별도의 제한을 두지 않는다. 이 변경은 비교 중 보유하는 조판 결과를 제한하며, 엔진의 문서 및 인코딩 사본은 기존과 같이 보유한다.

기존 Win32 표적의 합성 문서를 확대했다. 대상 첫 구역 한 쪽 뒤에 두 번째 구역의 여섯 쪽을 둬 두 개 비교 범위를 지나게 하고, 같은 형식으로 다시 열어 여섯 쪽 모두의 조판을 대조한다.

가용 메모리 4,624,284 KiB 및 경쟁 컴파일·링크 0개 확인 후 하니스를 링크했다. 하니스 SHA256은 `4c6833169c3991a7a308fac9e24dcd9368c3aec72129ad260424eeacdb918d43`이다. `editor-batched-tests.exe --exact window::window_form_copy_test::fixed_columns_macro_replays_both_directions_and_formats --include-ignored --test-threads=1 --nocapture` 실행 결과 1 passed, 0 failed (10.71s). 로그는 `build/rhwp-wrap/nr23-g088-columns/batched-fixed_columns_macro_replays_both_directions_and_formats.log`에 있다.
