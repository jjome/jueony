# NR-12 N004 직접 글자 모양이 다른 병합 형제 문단

기준 `b223cf92fa115441069b32af46faae567b9b2312`. 기존 근거는 누름틀 경계 뒤와 두 누름틀 사이의 같은 길이 평문, 그리고 여러 평문 문단의 중복 문구에서 문단 번호와 정확한 범위를 검증했다. 이번 표적은 두 문단이 각각 단일 글자 모양이면서 직접 굵기와 문자 모양 ID가 서로 다른 경우다.

병합 전 오른쪽 셀의 ‘둘 셀’에 정규 굵기 포트를 적용한 뒤 왼쪽 ‘주 셀’과 가로 병합한다. HWP·HWPX에서 병합 주 셀 둘째 문단의 ‘셀’만 ‘칸’으로 승인한다. 첫 문단과 둘째 문단의 서식 ID가 다르고 렌더에서 둘째 문단만 굵게 표시되는지 먼저 확인한다. 승인 폐기와 덮인 열 주소를 통한 적용 거절 후 원본 바이트와 빈 Undo 이력을 대조한다. 정상 승인 뒤에는 재열기에서 두 문단의 원문·서식 ID, 굵은 글자, 병합 및 이웃 셀 격자, 이웃 원문을 대조한다. Undo 한 번으로 원본을 복구하고 Redo 한 번으로 저장 바이트를 복구한다.

기존 제품의 정확한 소유·단일 서식 요구를 재사용한다. 한 문단 내부의 혼합 런, 숨은 병합 좌표, 복합 표 또는 필드 방식의 범위는 이 시험으로 확대하지 않는다. 제품 소스와 승인 조건은 유지했다.

`git diff --check`와 Windows Rust 구문 검사가 통과했다. #17과 경합을 피하기 위해 타입 컴파일, 링크, 새 Win32 실행은 하지 않았다.

```powershell
& $guiTests --exact agent_review::agent_split_primary::tests::n004_duplicate_text_in_bold_merged_sibling_keeps_its_direct_style --test-threads=1 --nocapture
& $guiTests --exact agent_review::agent_split_primary::tests::n004_duplicate_text_in_plain_merged_sibling_keeps_its_paragraph --test-threads=1 --nocapture
```

두 표적은 기본 앱 바이너리 시험(--bin jueony-editor-native)에 한 번씩 등록되며, native-isolated-desktop-tests 구성에서도 같은 이름이다. 별도 HWND 격리나 --ignored 옵션이 필요 없다. 두 표적 모두 내부에서 HWP·HWPX를 순회한다. 57차 stage3에서는 소스 등록과 git diff --check만 확인했다.
