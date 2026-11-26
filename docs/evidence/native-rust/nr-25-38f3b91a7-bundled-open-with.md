# NR-25 38f3b91a7 동봉 Open With 파일 검수

제품 38f3b91a765d4b737173472365bdfc110ea7bfc8. 기존 키트 build/nr25/release-38f3b91a7/kit 및 신뢰 매니페스트 SHA-256 592debcf6edf1403e4bc5a1930457f36e2c3350ba0839eedef8aea9ed5286bb3을 사용했다.

새 폐기 루트 build/nr25/association-38f3b91a7-c5dd5de8의 '한글 설치 폴더' 아래에 동봉 설치기로 복사했다. 동봉 연결 생성기로 같은 루트의 '연결 파일 검토'에 등록·제거 파일을 생성했다. 파일 전체를 UTF-16LE BOM, CRLF 및 기대 줄 목록과 비교했다. 등록 명령은 실제 한글·공백 설치 경로와 "%1"을 각각 인용한다. 대상 확장자는 .hwp/.hwpx이며 OpenWithProgids에 Jueony.NativeEditor.Document.1만 추가한다. 제거 파일은 두 확장자의 해당 값과 자체 ProgID 키만 제거한다. UserChoice 및 다른 키에 대한 항목은 없다.

출력 경로 재사용과 잘못된 신뢰 지문을 각각 거절했다. 정상 산출물 해시와 키트 및 설치 사본의 전체 페이로드 해시를 보존했고, 잘못된 지문 출력과 임시 생성 경로는 남지 않았다. 종료 코드 0, PASS. 레지스트리 조회·가져오기·실행, 실제 파일 연결 변경, 컴파일은 수행하지 않았다.

| 파일 | SHA-256 |
| --- | --- |
| Install-NativeEditorPortable.ps1 | cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050 |
| New-NativeEditorAssociation.ps1 | 861726acd372600d524cc69401fb4a818de44e3416cc15fa65221d4cfd7803b7 |
| register-jueony-open-with.reg | cc5591848e2b2824f4b9baccc7b30c722bc737fd0079bb2aebd1c54996e96e8c |
| remove-jueony-open-with.reg | 5bdb78ef4469b89bda2c18904bf632b455d9febfe713a06973731c5a80a7f18b |

폐기 루트의 check.ps1을 작업트리 루트에서 -Kit <기존 38f3b91a7 키트> -Scratch <새 폐기 루트>로 재실행할 수 있다. 실행 로그는 해당 루트의 run.log다.
