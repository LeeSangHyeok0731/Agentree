/** 언어별 주소로 보내는 첫 페이지. 스크립트가 꺼져 있으면 영어로 간다. */
export default function Root() {
  return (
    <noscript>
      <meta httpEquiv="refresh" content="0; url=en/" />
      <a href="en/">Agentree (English)</a>
    </noscript>
  );
}
