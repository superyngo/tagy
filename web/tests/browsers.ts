// The installed browsers, for the tests and the speed test.

import puppeteer, { type Browser } from "puppeteer-core";

export const BROWSERS = {
  chrome: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  firefox: "/Applications/Firefox.app/Contents/MacOS/firefox",
};
export type Name = keyof typeof BROWSERS;

/** `downloads`: the folder for them. `languages`: as in the browser's settings, whatever those of this computer are. */
export async function launch(name: Name, downloads: string, languages = "en-US"): Promise<Browser> {
  return await puppeteer.launch({
    browser: name,
    executablePath: BROWSERS[name],
    headless: true,
    defaultViewport: { width: 1000, height: 600 },
    extraPrefsFirefox: {
      "intl.accept_languages": languages,
      "browser.download.dir": downloads,
      // It would take the next key.
      "browser.download.alwaysOpenPanel": false,
      "browser.download.folderList": 2,
      "browser.download.useDownloadDir": true,
    },
    ...(name === "chrome"
      ? { args: [`--accept-lang=${languages}`], downloadBehavior: { policy: "allow", downloadPath: downloads } }
      : {}),
  });
}
