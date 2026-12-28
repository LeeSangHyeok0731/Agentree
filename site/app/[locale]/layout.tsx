import type { Metadata } from "next";
import { NextIntlClientProvider, type Messages } from "next-intl";
import { getMessages, getTranslations, setRequestLocale } from "next-intl/server";
import { routing } from "../../i18n/routing";
import { alternates } from "../../lib/alternates";
import type { Locale } from "../../lib/locale";
import "../globals.css";

type Props = { children: React.ReactNode; params: Promise<{ locale: string }> };

// 여기서 만드는 언어 말고는 페이지가 없다
export const dynamicParams = false;
export const generateStaticParams = () => routing.locales.map((locale) => ({ locale }));

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const locale = (await params).locale as Locale;
  const t = await getTranslations({ locale, namespace: "meta" });
  return { title: t("title"), description: t("description"), alternates: alternates(`${locale}/`) };
}

/** 브라우저에서 움직이는 부분에 필요한 문구만 보낸다. 본문은 이미 HTML에 들어 있다. */
function clientMessages({ cta, demo, download, language, play, sample, talk, term }: Messages) {
  return { cta, demo, download, language, play, sample, talk, term };
}

export default async function LocaleLayout({ children, params }: Props) {
  const locale = (await params).locale as Locale;
  setRequestLocale(locale);
  return (
    <html lang={locale}>
      <body>
        <NextIntlClientProvider messages={clientMessages(await getMessages())}>{children}</NextIntlClientProvider>
      </body>
    </html>
  );
}
