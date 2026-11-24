# A050 병합 대표 셀의 지정 문단 승인

기준 87c71f8a. 기존 ReplacePrimaryTarget/ApprovedReplacePrimaryReview 계약에서 대표 셀 선택의 소유 좌표, 지정 문단, UTF-8 바이트 범위를 별도로 확인했다. 합성 HWP/HWPX의 가로 병합 대표 셀에 첫 문단 주 셀과 두 번째 문단 둘째를 두었다. 승인 검토에는 둘째 문단과 선택한 글자 째 → 레가 표시되며 적용한 사본에서 둘레만 바뀌었다. 첫 문단 및 이웃 셀, Undo 후 인코딩 바이트가 유지됐다. 숨겨진 종속 주소, 없는 문단, 글자 중간 바이트, 캡처와 다른 선택 문단으로의 적용 및 병합 해제 후 오래된 승인을 거절했다. 기존 서비스 및 공용 창·AI 레지스트리는 변경하지 않았다.

공식 255패치 준비 엔진 14adbbf83c779371의 캐시와 Windows GNU Rust 1.93.1로 build/rhwp-wrap/g098/build-a050-paragraph.ps1을 실행했다. 폐기 프로필에서 a050-paragraph.exe a050_review_binds_second_merged_paragraph --test-threads=1 --nocapture 1건 통과(a050-paragraph-final.log). 기존 사전 저장 검사와 인코딩 재열기를 사용했다. 실제 외부 모델 및 모달, 복합/세로 병합은 이번 범위 밖이다.
