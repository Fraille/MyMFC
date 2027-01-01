export const updateOptionsKey = "update-options";

export function readUpdateOptions(
  installed: string,
  storage?: Pick<Storage, "getItem" | "setItem">,
  persistMigration = false,
) {
  const stable = /^[1-9]\d*\.\d+\.\d+$/.test(installed);
  const defaults = {
    automatic: true,
    preview: !stable,
    download: false,
    notify: true,
    stableChannelMigrated: stable,
  };
  try {
    const store = storage ?? localStorage;
    const raw = JSON.parse(store.getItem(updateOptionsKey) || "null");
    const legacy = store.getItem("check-github-at-start");
    const migrated = raw?.stableChannelMigrated === true;
    const migrate = stable && !migrated;
    const options = {
      automatic:
        typeof raw?.automatic === "boolean"
          ? raw.automatic
          : legacy === null
            ? defaults.automatic
            : legacy === "1",
      preview:
        !migrate && typeof raw?.preview === "boolean"
          ? raw.preview
          : defaults.preview,
      download: raw?.download === true,
      notify: typeof raw?.notify === "boolean" ? raw.notify : defaults.notify,
      stableChannelMigrated: migrated || stable,
    };
    if (persistMigration && migrate) {
      try {
        store.setItem(updateOptionsKey, JSON.stringify(options));
      } catch {
        // Keep opt-outs in memory and retry migration on the next launch.
      }
    }
    return options;
  } catch {
    return defaults;
  }
}
