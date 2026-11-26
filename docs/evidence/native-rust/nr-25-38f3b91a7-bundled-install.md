# NR-25 38f3b91a7 동봉 포터블 설치 검수

제품 38f3b91a765d4b737173472365bdfc110ea7bfc8의 기존 Windows 키트와 신뢰 매니페스트 SHA-256 592debcf6edf1403e4bc5a1930457f36e2c3350ba0839eedef8aea9ed5286bb3을 사용했다. 새 전용 폐기 경로는 build/nr25/install-38f3b91a7-f19ecf49이며, 키트는 build/nr25/release-38f3b91a7/kit다.

동봉 Install-NativeEditorPortable.ps1 SHA-256 cdfd6bda7a9e9c61859f3efd13f8fd525847c06572280061f608c1d3cde68050, 동봉 Package-NativeEditor.ps1 SHA-256 1e5980bc50b62b478bd748f4491ff68a3d7754c355673a7257ebdd8c9bd068c6. 검사 전후 소스와 설치본의 16개 파일(package.json 포함) 이름 및 SHA-256이 모두 일치했다. 같은 설치 대상은 이미 존재한다는 오류로 거절됐으며, 다른 빈 루트의 잘못된 신뢰 지문은 매니페스트 불일치로 거절됐다. 정상 루트에 게시 폴더 하나만 있고 잘못된 지문의 루트는 비어 있었다. 준비 디렉터리는 남지 않았다.

설치본 jueony-doc inspect는 폐기 경로의 합성 HWP·HWPX를 각각 1쪽으로 읽었고 두 합성 원본 해시를 보존했다. 종료 코드 0, PASS. 기존 키트·사용자 설치·프로필·설정은 변경하지 않았다. GUI, 레지스트리·파일 연결, 신규 컴파일 및 이모지 겹침 재실험은 수행하지 않았다.

재현 실행기와 16개 전체 파일 해시는 폐기 경로의 check.ps1 및 run.log다. 실행 명령은 해당 작업트리 루트에서 `& $check -Kit $kit -Digest $trustedDigest -Scratch $freshScratch`다.

실행 로그 SHA-256 3af2d84c2f9fde4c381a5723fb887ff89619991c94a3909efd79d6ce58dbbc79
