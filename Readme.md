# Kidsnote backup

키즈노트 백업 프로그램
- 알림장, 공지사항, 앨범의 사진과 동영상을 받습니다. 동영상은 화질별로 받지 않고 원본, 고화질, 저화질 순으로 있는 것 하나만 받습니다.
- 동영상(mp4, mov)에도 사진과 같은 XMP 태그를 파일 끝 `uuid` 상자에 넣습니다. 촬영 시각(mvhd 등)이 비어 있으면 원본 파일 이름의 시각, 없으면 글 작성 시각으로 채웁니다. 파일 시각은 글 작성 시각입니다.
- 본문 텍스트는 `.txt`와 이미지로 저장합니다.
- 공지사항과 앨범은 지금 다니는 원, 반 기준으로 조회합니다 (졸업, 퇴소한 원은 API가 주지 않음).
- 공지사항, 앨범 API는 하루 조회(`date=`)만 있어서, 기간을 주면 날짜마다 조회합니다. 기간이 없으면 전체를 조회합니다.
- 투표(설문) 공지는 끝나면 지워지는 글이라 받지 않습니다 (`survey=false`).

## help otpions

```
knbackup login --help

Usage: knbackup login [OPTIONS]

Options:
  -c, --client_id <Client id>          Client ID [env: KNB_CLIENT_ID=]
      --debug                          
  -u, --user <User ID>                 UserID of the Account to greet [env: KNB_USER_ID=]
  -p, --pass <User Password>           Password of the Account to greet [env: KNB_USER_PASS=]
  -r, --refresh-token <REFRESH_TOKEN>  RefreshToken of the Account to greet
      --config <Config File Path>      [default: ~/.knbackup/config.toml]
  -h, --help                           Print help
```

```
knbackup download --help

Usage: knbackup download [OPTIONS]

Options:
  -c, --client_id <Client id>          Client ID [env: KNB_CLIENT_ID=]
      --debug                          
  -u, --user <User ID>                 UserID of the Account to greet [env: KNB_USER_ID=]
  -p, --pass <User Password>           Password of the Account to greet [env: KNB_USER_PASS=]
  -r, --refresh-token <REFRESH_TOKEN>  RefreshToken of the Account to greet
      --config <Config File Path>      [default: ~/.knbackup/config.toml]
      --date-start <Start Date>        Backup start date
      --date-end <End Date>            Backup end date
  -o, --output-path <Output Path>      저장 경로. 설정 파일의 아이별 path가 있으면 그쪽이 우선 (기본 ./output)
  -t, --test                           
      --retag                          이미 받은 사진에도 태그(XMP 키워드, 설명)를 다시 넣는다. 기존 사진 정리용
      --migrate                        폴더 규칙이 바뀐 뒤 기존 파일을 새 위치로 옮긴다 (저장 경로 전체를 훑는다)
      --child <Child Name>             이 이름의 아이만 받는다 (키즈노트에 등록된 이름). 없으면 모든 아이
      --root-dir <Dir Name>            저장 경로 바로 아래 첫 폴더 이름. {child}(아이 이름) 등 변수를 쓸 수 있다 (기본 "키즈노트 {child}")
      --no-root-dir                    첫 폴더를 만들지 않고 저장 경로 바로 아래에 연도 폴더부터 만든다
  -h, --help                           Print help
```

### 사진 태그

- 받은 JPEG 사진에 XMP 태그를 넣는다. Synology Photos 등에서 태그와 설명으로 보인다.
  - 키워드: `키즈노트`, `알림장`, 아이 이름, 반 이름, 원 이름, `<연도>년`
  - 설명: `2026년 12월 4일 알림장 · <반 이름>` (작성자, 교사 이름은 개인정보라 넣지 않는다)
  - 태그 값은 특수문자를 지우고(글자, 숫자, 공백만 남김) `선생님`, `교사` 단어를 뺀다. 예: `(해바라기반)` → `해바라기반`, `0세반 선생님` → `0세반`
- 원본 EXIF(촬영 기종, 촬영 시각, GPS 위치)는 그대로 둔다. 파일에 이미 XMP가 있으면 지우지 않고 우리 블록만 넣는다.
- 받는 중에는 `<파일>.part`에 쓰고 다 받은 뒤 이름을 바꾼다. 최종 파일이 있으면 건너뛴다 (태그를 넣으면 크기가 바뀌므로 크기는 비교하지 않는다).
- 기존 사진 정리: `knbackup download --retag -o <경로>` (기간을 안 주면 전체)

### 저장 위치

```
<저장 경로>/키즈노트 <아이 이름>/<YYYY>/<MM>/<종류>/
  20240301_홍길동_알림장_<알림장id>.txt           알림장 본문
  20240301_홍길동_알림장_<알림장id>.jpg           알림장 본문 이미지
  20240301_홍길동_알림장_<알림장id>_<사진id>.jpg  첨부 사진
```

- 날짜는 한국 시간 기준이다.
- 년/월로 모으고, 월 폴더 안에서 종류(알림장, 공지사항)로 나눈다. 종류는 파일 이름에도 들어간다.
- 평소에는 새 위치만 본다. 파일이 있으면 건너뛰고 없으면 받는다.
- 폴더 규칙(`dir`, 저장 경로)을 바꿨거나 0.0.5 이하에서 올라온 경우 `--migrate`로 한 번 실행한다. 기간을 안 주면 전체.
  - 저장 경로 아래를 파일 이름으로 훑어서, 새 위치에 없는 파일을 옮겨 온다. 0.0.5까지의 이름(UTC 날짜)도 찾는다.
  - 새 위치에 이미 있으면 건너뛴다. 같은 이름이 여러 곳에 있으면 하나를 옮기고 경고를 남긴다.
  - 옮긴 뒤 빈 폴더는 지운다. `@eaDir`, `#recycle`, 숨김 폴더는 보지 않는다.
- `--migrate` 없이 규칙을 바꾸면 기존 파일을 못 찾고 새 위치에 다시 받는다.

### 아이별로 따로 받기

아이마다 다른 경로에 받으려면 `--child`로 아이를 골라 따로 실행한다. 이름이 맞는 아이가 없으면 등록된 이름을 보여 주고 종료한다 (코드 2).

```
knbackup download --child 홍길동 -o /photo/홍길동
knbackup download --child 홍길순 -o /photo/홍길순
```

저장 경로 바로 아래 첫 폴더(기본 `키즈노트 {child}`)는 `--root-dir`로 이름을 바꾸거나 `--no-root-dir`로 만들지 않을 수 있다. 폴더 구조(`dir`)의 첫 단계에 적용된다. `--root-dir`에는 폴더 구조와 같은 변수(`{child}` 등)를 쓸 수 있다. 파일 이름에는 아이 이름이 항상 들어간다.

```
knbackup download --child 홍길동 -o /photo/홍길동                           → /photo/홍길동/키즈노트 홍길동/2026/12/알림장/
knbackup download --child 홍길동 -o /photo/홍길동 --root-dir 키즈노트        → /photo/홍길동/키즈노트/2026/12/알림장/
knbackup download --child 홍길동 -o /photo/홍길동 --root-dir "{child} 사진"  → /photo/홍길동/홍길동 사진/2026/12/알림장/
knbackup download --child 홍길동 -o /photo/홍길동 --no-root-dir             → /photo/홍길동/2026/12/알림장/
```

### 설정 파일

`--config` 경로(기본 `~/.knbackup/config.toml`). 로그인 정보(`[default]`)는 프로그램이 저장하고, 나머지는 직접 적는다. 파일 형식이 틀리면 실행하지 않는다.

```toml
[output]
path = "/data/photo"                       # 저장 경로 (-o가 있으면 -o)
dir = "키즈노트 {child}/{yyyy}/{mm}/{type}"  # 폴더 구조 (기본값)

# 아이별 저장 경로. 키는 키즈노트의 아이 이름
[children."홍길동"]
path = "/data/photo/홍길동"
```

- 저장 경로 우선순위: `[children.<아이>].path` > `-o` > `[output].path` > `./output`
- `dir`에 쓸 수 있는 값: `{child}` `{type}` `{center}` `{class}` `{yyyy}` `{mm}` `{dd}`. 값이 비면 그 단계는 빠진다.
- 받기 전에 설정을 검사하고, 틀리면 받지 않고 종료한다 (종료 코드 2).
  - 저장 경로: 있으면 쓸 수 있는 폴더여야 하고, 없으면 상위 폴더가 있어야 한다 (경로 오타로 엉뚱한 곳에 폴더가 생기지 않게).
  - `dir`: 비었거나, 절대 경로거나, `..`나 모르는 값(예: `{year}`)이 있으면 에러.
  - `[children]`의 이름이 키즈노트 아이 이름과 맞지 않으면 경고를 남긴다.

## 릴리스 파일

| 플랫폼 | 파일 | 요구 사항 |
|---|---|---|
| Linux x86_64 | `knbackup_release_<버전>_linux_x86_64.tar.gz` | glibc 2.39 이상, OpenSSL 3 (Ubuntu 24.04 빌드) |
| Linux x86_64 (glibc 2.36) | `knbackup_release_<버전>_linux_x86_64_glibc2.36.tar.gz` | glibc 2.36 이상, OpenSSL 3 (Debian 12 빌드). glibc가 오래된 시스템용 |
| Windows x86_64 | `knbackup_release_<버전>_windows64.zip` | Windows 64bit |

## Example

### Login

- 최초 로그인하면 로그인 정보를 --config 경로에 저장합니다.
- 기본값은 ~/.knbackup/config.toml 입니다.

password Login 
```
knbackup login -u user_id -p password
```

refresh token login
```
knbackup login -r refresh_token
```

### Download

- login 옵션을 사용하지 않는 경우 --config 의 로그인 정보를 사용합니다.
- 저장 위치는 위의 "저장 위치", "설정 파일"을 본다.

login 되어 있는 경우 (로그인 매개변수 생략 가능)
```
knbackup download
```

password login 후 download
```
knbackup download -u user_id -p password
```

refresh_token login 후 download
```
knbackup download -r refresh_token
```

## Build
```
cargo build --release
```

## 해야할 것들
- 알림장의 텍스트에 댓글 텍스트 추가하기
- 알림장의 첨부 비디오 다운로드 받기
- access_token 만료 되었을 경우 refresh 하기