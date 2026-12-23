import "i18next";

import type en from "./locales/en.json";

// Types `t("...")`: an unknown key or a missing `{{value}}` is a compile error.
declare module "i18next" {
  interface CustomTypeOptions {
    defaultNS: "translation";
    resources: { translation: typeof en };
  }
}
