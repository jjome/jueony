# NR-11 A015 저장 문자 글머리표

`rhwp_wrap::Document::body_paragraph_bullet(paragraph)`는 기본 문자 글머리표의 문서 내부 ID를 돌려준다. `set_body_paragraph_bullet(paragraph, Some(id))`는 1부터 시작하는 기존 정의를 적용하고, `None`은 해제한다. 지원 범위는 목록이 없거나 기본 문자 글머리표가 적용된 일반 본문 한 문단이다. 번호가 적용된 문단, 개요, 그림·체크 글머리표, 명시적 번호 다시 시작은 기존 엔진 및 래퍼 제한을 따른다. 새 정의 추가는 별도 범위다.

고정 Windows GNU 캐시로 래퍼 테스트를 직접 빌드했다. `build/rhwp-wrap/paragraph-bullet-wrapper-tests.exe paragraph_alignment --nocapture`에서 **10건 통과, 0건 실패**. 문자 글머리표의 적용·조회·해제, 같은 값 재적용, 없는 ID 거절, HWP와 HWPX 각각의 저장·재열기, 체크포인트 복원을 확인했다. 두 형식에서 기존 스타일 연결·가운데 정렬·이모지 본문이 유지됐다. 로그는 `build/rhwp-wrap/paragraph-bullet-wrapper.log`다.

## b1bc968d 편집기 및 Win32

`Jueony::paragraph_bullet_declarations(version)`은 적용할 수 있는 정의 ID와 표식 문자를 제공한다. `paragraph_bullet`과 `set_paragraph_bullet`은 현재 버전과 일반 본문 문단을 받는다. 적용과 해제는 각각 Undo 한 건이며, 동일 값은 이력을 추가하지 않는다. 편집 중인 대상 문단이나 리비전이 팝업 도중 바뀌면 적용을 거절한다.

**편집 → 문단 글머리표**(`1529`)에서 기존 표식 문자를 선택하거나 **글머리표 해제**를 선택한다. 팝업 취소는 리비전을 유지한다. 기존 번호 `1524`와 홀짝 배경 `1525–1526`은 유지된다.

고정 Windows GNU 캐시로 `b1bc968d` 기준을 빌드하고 `build/rhwp-wrap/paragraph-bullet-b1-tests.exe --nocapture --test-threads=1 native_character_bullet_popup native_paragraph_numbering_dialog body_style win32_menu_ids_match_only_genuine_menu_commands`를 실행했다. **7건 통과, 0건 실패**. 로그는 `build/rhwp-wrap/paragraph-bullet-b1-win32.log`다.

실제 창에서 HWP와 HWPX 원본을 각각 열었다. 팝업 취소, 적용, 같은 값 재선택, 해제와 두 번의 Undo를 확인했다. 각 단계의 저장본을 같은 형식으로 다시 열어 옆 문단의 번호와 양쪽 스타일 연결, 원래 정렬과 본문을 확인했다. 보조 평면 문자 선택 범위 `1..3`과 원본 파일 바이트도 비교했다. 이미 번호가 붙은 문단을 글머리표 편집 포트로 해제하는 호출은 거절됐다.
