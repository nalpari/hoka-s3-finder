import type { Metadata } from "next";
import { IBM_Plex_Mono, IBM_Plex_Sans_KR } from "next/font/google";
import { THEME_BOOT } from "@/lib/theme";
import "./globals.css";

// 빌드할 때 글꼴을 내려받아 앱에 넣는다(앱이 오프라인이어도 같은 글꼴).
const plexSans = IBM_Plex_Sans_KR({
  variable: "--font-plex-sans",
  weight: ["400", "500", "600"],
  subsets: ["latin"],
});

const plexMono = IBM_Plex_Mono({
  variable: "--font-plex-mono",
  weight: ["400", "500"],
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "HOKA S3 Finder",
  description: "S3 버킷의 파일을 찾고 미리 보고 이름을 바꾸고 지우는 탐색기",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    // 저장된 테마를 첫 그리기 전에 data-theme로 넣으므로 서버 렌더 결과와 달라도 경고하지 않는다.
    <html lang="ko" className={`${plexSans.variable} ${plexMono.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_BOOT }} />
      </head>
      <body>{children}</body>
    </html>
  );
}
