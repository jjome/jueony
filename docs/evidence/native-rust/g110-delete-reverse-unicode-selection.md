# NR-04 G110 역방향 혼합 문자 선택 삭제

기준 e094c55d57ad6643d74cd9aef25e6e8ef1c220c4. Ctrl+T는 FileCommand::NewTab에 연결돼 있다. 일반 Delete 키는 현재 창의 run_edit_key를 통해 Preview::delete를 호출한다. 기존 라우팅은 바꾸지 않았다.

새 합성 HWND 표적 native_g110_delete_reverse_unicode_selection_preserves_source_and_one_undo는 한 문단에서 한글·보조 평면 이모지·ASCII를 역방향으로 선택하고 Delete를 누른다. 선택 범위만 제거되는지, 캐럿·리비전, 같은 형식의 사본 재열기, 단일 Undo/Redo와 원본 바이트 보존을 HWP/HWPX에서 단언한다.

git diff --check 통과. 기존 8b7a97843 아카이브를 재사용하려 했으나 작업 17의 캐시 경로가 사라져 타입 검사까지 도달하지 못했다. 새 GUI 링크와 Win32 실행은 미실행이다. 이전 G019 브랜치와 제품 코드는 변경하지 않았다.
