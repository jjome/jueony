# NR-25 선택 Poppler 키트와 루프백 진단

기존 [af6a8b3a 릴리스](nr-25-main-af6a8b3a-kit.md)의 앱 패키지 SHA-256 `bd290891e4530023b023948def4b3c4c577c69b94c93355552be0a9e7826a783`을 유지했다. 기본 키트와 선택 키트를 합성 패키지 회귀에서 구분해 확인했다. 선택 경로는 이미 로컬에 있는 파일, 파일 목록과 매니페스트의 신뢰 SHA-256을 검증한다. 키트에 복사한 뒤 다시 검증하며 기본 앱 패키지의 인벤토리는 유지한다.

## 선택 의존성 설치 진단

기존 Poppler 26.07.0의 `pdftotext.exe`를 SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`로 확인했다. 로컬 런타임의 DLL은 `llvm-objdump -p`의 import 목록을 재귀 대조해 QA 폴더에 복사했다. 운영체제가 제공하는 API 세트는 복사 대상에서 제외했다. 이 로컬 QA 조합의 매니페스트 SHA-256은 `a72771c97bada2fd67e09d27e767ec788bc087665fc02ed8693a19eb84260e9e`다. 실제 배포에는 재배포 권한과 고지 확인을 마친 별도 Poppler 세트가 필요하다.

`New-NativeEditorOfflineKit.ps1`에 `-PopplerDirectory`와 `-ExpectedPopplerManifestSha256`을 넘겨 `build/nr25/poppler-optional/kit-final`을 만들었다. 키트 안의 `Test-NativeEditorPoppler.ps1 -Directory <poppler> -ExpectedManifestSha256 <신뢰 지문> -PdfFixture <합성 PDF>`가 시스템 PATH만으로 첫 페이지 추출에 성공했다. 로그는 `build/nr25/poppler-optional/diagnostic-final.log`에 있다.

동일한 선택 Poppler 바이트를 사용한 설치 GUI에서, PATH만 설정하면 PDF가 숨겨지고 선택 키트의 절대 경로를 `JUEONY_PDFTOTEXT`로 지정하면 인용문을 찾는 것을 확인했다. 공급자 입력 전에 취소했고 PDF 및 합성 업무의 해시는 유지됐다. `build/nr25/poppler-optional/gui.log`에 결과를 남겼다.

## 루프백 연결

별도 PowerShell 자식 프로세스가 IPv4 `127.0.0.1:0`에 바인드하고 `Start()`로 수신을 시작한 뒤 할당 포트를 준비 파일에 썼다. 부모는 준비 파일을 확인한 뒤 TCP와 프록시 없는 WinHTTP로 접속했다. TCP는 권한 오류였고 WinHTTP는 `0x80072EFD`였다. 자식은 요청을 받지 못했다. 별도 검사에서 IPv4 전용 `TcpClient(AddressFamily.InterNetwork)`와 리스너를 같은 프로세스에 둬도 `SocketError=AccessDenied`, 네이티브 오류 `10013`을 확인했다. 서버 프로세스의 시작 순서와 프록시 설정 없이도 오류가 재현됐다. 기존 OpenAI 하니스의 `Transport(12029)`는 이 환경에서 관측한 로컬 접속 거부와 일치한다. 외부 호출이나 루프백 정책 변경은 수행하지 않았다. 자식 검사 로그는 `build/nr25/loopback-boundary/result.log`에 있다.

설치 GUI 업무·보기 저장에는 테스트 프로세스의 Windows Shell이 반환하는 폐기 LocalAppData Known Folder가 필요하다. 그 폴더 안에서 같은 디렉터리에 임시 파일을 쓰고 기존 파일을 원자적으로 교체할 수 있어야 한다. worktree에서는 교체가 성공했고 Codex 격리 Known Folder에서는 거부됐다. [교체 진단과 대체 GUI 하네스 증거](nr-25-main-0d3a8d4a-kit.md)
