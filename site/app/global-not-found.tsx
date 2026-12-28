import type { Metadata } from "next";
import Link from "next/link";
import "./globals.css";

export const metadata: Metadata = { title: "404 · Agentree" };

/** 없는 주소. 언어를 알 수 없어 영어로 쓴다. */
export default function NotFound() {
  return (
    <html lang="en">
      <body>
        <main className="block">
          <h1>404</h1>
          <p>
            This page could not be found. <Link href="/">Agentree</Link>
          </p>
        </main>
      </body>
    </html>
  );
}
