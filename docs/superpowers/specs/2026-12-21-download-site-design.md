# Agentree 소개·다운로드 사이트 설계

- 작성일: 2026-12-21
- 상태: 사용자 승인

## 목표

Agentree를 소개하고, 방문자 OS에 맞는 최신 설치 파일을 바로 받게 하는 한 페이지 사이트를 만든다. 언어는 한국어만 쓴다.

## 구조와 배포

- 저장소의 `site/` 폴더에 둔다. Next.js(App Router) + TypeScript + React, `output: 'export'`로 정적 파일을 만든다.
- 주소는 `https://leesanghyeok0731.github.io/Agentree/`, `basePath`는 `/Agentree`.
- `.github/workflows/site.yml`이 빌드해 GitHub Pages에 배포한다. 실행 조건:
  - main에 push하면서 `site/**` 또는 이 워크플로가 바뀔 때
  - Release가 공개될 때(`release: published`)
  - 수동 실행(`workflow_dispatch`)
- 저장소의 Pages 소스를 GitHub Actions로 설정한다.
- CI(`ci.yml`)에 사이트 테스트와 빌드 job을 더한다.

## 데이터 흐름

1. 빌드할 때 `GET /repos/LeeSangHyeok0731/Agentree/releases/latest`를 한 번 읽는다. CI에서는 `GITHUB_TOKEN`을 쓴다.
2. 자산 목록을 분류한다.
   - Windows 설치 파일: `*_x64-setup.exe`
   - Linux .deb: `*_amd64.deb`
   - Linux AppImage: `*_amd64.AppImage`
   - CLI 압축: `agentree-*-x86_64-windows.zip`, `agentree-*-x86_64-linux.tar.gz`
   - 제외: `.sig`, `latest.json`, 업데이트용 CLI 실행 파일(`agentree-*-x86_64-windows.exe`, `agentree-*-x86_64-linux`)
3. 버전, 공개 날짜, 파일별 이름·크기·주소를 페이지에 넣는다.
4. API를 읽지 못하면 빌드는 계속하고, 모든 다운로드 버튼이 Release 목록 페이지(`/releases/latest`)로 간다.
5. 브라우저에서 OS를 감지해 주 버튼을 정한다. Windows는 설치 파일, Linux는 .deb, 그 밖(macOS 포함)과 감지 실패는 다운로드 표로 안내한다. 감지 전(서버 렌더 결과)에는 표로 가는 버튼을 보인다.

## 페이지 구성

한 페이지, 위에서 아래로:

1. 첫 화면: 이름, 한 줄 소개, OS에 맞는 다운로드 버튼, 버전과 날짜. 아래에 TUI처럼 생긴 트리 데모가 가짜 데이터로 서브에이전트가 생기고 끝나는 모습을 반복한다. 움직임 줄이기 설정이면 멈춘 상태로 보인다.
2. 기능: 실시간 트리, 실제 프로세스 기준 실행 판단, 트리·타임라인·요약 보기, 대화 보기
3. 두 가지 화면: TUI와 데스크톱 앱, 명령 예시
4. 다운로드 표: OS, 파일, 크기, 설치 방법
5. 빠른 시작: 3단계와 키 표
6. 안전: 기록을 읽기만 하고 외부로 보내지 않음, 서명된 자동 업데이트, Anthropic 공식 도구가 아님
7. 푸터: GitHub 저장소, 릴리스 노트

## 디자인

- 앱과 같은 어두운 터미널 톤. 트리 데모가 제품 화면 역할을 한다. 스톡 이미지와 꾸밈용 그래픽은 쓰지 않는다.
- 아이콘은 `crates/desktop/icons/icon.png`를 쓴다.

## 테스트

- 순수 함수(자산 분류, OS 감지, 크기 표시, 데모 프레임 계산)를 Vitest로 테스트한다.
- CI에서 `npm test`와 `npm run build`를 돌린다.

## 범위 밖

- 영어 등 다른 언어, 블로그·문서 페이지, 방문 통계, macOS 빌드
