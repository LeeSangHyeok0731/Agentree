import type { Metadata } from "next";
import en from "../../messages/en.json";
import { alternates } from "../../lib/alternates";
import "../globals.css";

export const metadata: Metadata = { ...en.meta, alternates: alternates("") };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
