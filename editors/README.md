# Pawift Editor Support (`editors/`)

VS Code, TextMate(및 호환 에디터), Geany에서 `.sw` 파일의 구문 강조 및 원클릭 빌드/실행을 지원합니다.

---

## 1. Visual Studio Code (`editors/vscode/`)

### 설치
미리 패키징된 `.vsix` 파일을 설치합니다:
```bash
code --install-extension editors/vscode/pawift-0.1.0.vsix
```
(또는 VS Code 좌측 Extensions 패널 → `...` → **Install from VSIX...** 선택)

### 제공 기능
- `.sw` 구문 강조 (`@realtime`/`@cold`/`@pas { ... }`/`@opaque`/`@shared` 등), 괄호 자동 닫기, 주석 토글, 코드 스니펫 (`main`, `rtfunc`, `struct`, `matchres`, `pas`, `opaque`, `assert`)
- **LSP 통합** (`pawift lsp` 자동 실행): 저장/편집 시 실제 멀티유닛 타입체커 기반 진단, hover(문서·시그니처), 자동완성, go-to-definition(교차 유닛 포함), 문서 개요(document symbol), 문서 포맷팅
- 에디터 우측 상단 **실행 버튼(`▶`)** 및 단축키 **`Ctrl+Alt+N`** (macOS: `Cmd+Alt+N`)으로 현재 파일 즉시 실행 (`pawift run`)
- 명령 팔레트 / 우클릭 메뉴: `Pawift: Run Current File`, `Build Current File (Debug/Release)`, `Check Current File`, `Format Document`, `Restart Language Server`
- `pawift.executablePath` 설정으로 컴파일러 경로 커스터마이징 가능 (기본값: `pawift`)
- `pawift.lsp.enable` 설정으로 LSP 활성/비활성화 (기본값: `true`). 서버 로그는 Output 패널의 `Pawift Language Server` 채널에 표시됩니다.

### VSIX 재패키징
```bash
make vsix
# 또는: python3 editors/vscode/build-vsix.py
```
`make vsix`는 TextMate 번들 문법도 함께 갱신합니다.

---

## 2. TextMate Bundle (`editors/textmate/Pawift.tmbundle/`)

### 설치
- **TextMate (macOS)**: `editors/textmate/Pawift.tmbundle` 폴더를 더블클릭하거나 `~/Library/Application Support/TextMate/Bundles/`로 복사
- **Sublime Text / 기타 TextMate 호환 에디터**: `Syntaxes/Pawift.tmLanguage` 파일을 Packages 폴더에 복사

### 제공 기능
- 구문 강조 (`Syntaxes/Pawift.tmLanguage`)
- 주석 토글 (`Preferences/Comments.tmPreferences`)
- `⌘R` 실행 명령 (`Commands/Run Pawift File.tmCommand` → `pawift run`)

---

## 3. Geany (`editors/geany/`)

### 설치 (자동 스크립트)
```bash
chmod +x editors/geany/install-geany.sh
./editors/geany/install-geany.sh
```
설치 후 Geany를 재시작하면 `.sw` 파일이 자동으로 Pawift로 인식됩니다.

### 수동 설치
1. `editors/geany/filetypes.Pawift.conf`를 `~/.config/geany/filedefs/`로 복사
2. `~/.config/geany/filetype_extensions.conf`의 `[Extensions]` 섹션에 아래 줄 추가:
   ```ini
   Pawift=*.sw;
   ```

### 제공 기능
- Pawift 키워드·타입·빌트인·속성 구문 강조 및 들여쓰기
- 빌드 메뉴 단축키: **Check** (`pawift check`), **Build Debug** (`pawift build`), **Build Release** (`pawift build --release`), **Execute / F5** (`pawift run`)
