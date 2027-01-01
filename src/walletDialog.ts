import { invoke } from "@tauri-apps/api/core";

// A native file picker or payment confirmation takes focus from the WebView.
// Keep its caller mounted while the wallet is covered.
let pending = 0;
export const walletDialogOpen = () => pending > 0;

export async function walletDialog<T>(
  command: "choose_backup" | "export_backup" | "confirm_transfer",
  args?: Record<string, unknown>,
): Promise<T> {
  pending++;
  try {
    return await invoke<T>(command, args);
  } finally {
    pending--;
  }
}
