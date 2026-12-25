/** Texts of the interface in English. The Spanish catalog must have the same keys. */
export const en = {
  navigation: {
    label: "Sections",
    menu: "Menu",
    today: "Today",
    jobs: "Jobs",
    find: "Find",
    profile: "Profile",
    settings: "Settings",
  },
  start: {
    paste: "Drop your CV here, or paste its text",
    without: "Start without a CV",
  },
  settings: {
    theme: "Theme",
    themes: { system: "System", light: "Light", dark: "Dark" },
    language: "Language",
    languages: { es: "Español", en: "English" },
    notKept: "The app cannot write to its folder, so nothing is kept after you close it.",
  },
};

export type Texts = typeof en;
