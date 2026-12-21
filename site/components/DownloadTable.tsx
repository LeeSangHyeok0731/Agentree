import { formatBytes } from "../lib/format";
import { KIND_INFO, RELEASES_URL, type LatestRelease } from "../lib/release";

export function DownloadTable({ release }: { release: LatestRelease | null }) {
  if (!release || release.downloads.length === 0) {
    return (
      <p>
        파일 목록을 불러오지 못했습니다. <a href={RELEASES_URL}>GitHub Releases</a>에서 받아 주세요.
      </p>
    );
  }
  return (
    <div className="table-wrap">
      <table className="downloads">
        <thead>
          <tr>
            <th>OS</th>
            <th>종류</th>
            <th>파일</th>
            <th>크기</th>
            <th>설치 방법</th>
          </tr>
        </thead>
        <tbody>
          {release.downloads.map((d) => (
            <tr key={d.kind}>
              <td>{KIND_INFO[d.kind].os}</td>
              <td>{KIND_INFO[d.kind].label}</td>
              <td>
                <a href={d.url}>{d.name}</a>
              </td>
              <td className="num">{formatBytes(d.size)}</td>
              <td>
                <code>{KIND_INFO[d.kind].install(d.name)}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
