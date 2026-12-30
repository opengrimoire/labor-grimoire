import { expect, test } from "vitest";
import manifest from "../public/manifest.json" with { type: "json" };

test("the extension can only do what its two actions need", () => {
  expect(manifest.permissions).toEqual(["activeTab", "nativeMessaging", "scripting"]);
  // A new key can give a new power, such as a script that runs by itself.
  expect(Object.keys(manifest)).toEqual([
    "manifest_version",
    "name",
    "description",
    "version",
    "default_locale",
    "minimum_chrome_version",
    "icons",
    "action",
    "background",
    "permissions",
    "optional_host_permissions",
    "content_security_policy",
  ]);
  for (const host of manifest.optional_host_permissions) {
    expect(host).toMatch(
      /^https:\/\/[a-z.-]+\.(?:greenhouse\.io|lever\.co|ashbyhq\.com|workable\.com)\/\*$/u,
    );
  }
});
