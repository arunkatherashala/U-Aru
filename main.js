import { app, BrowserWindow } from "electron";
import path from "node:path";
import { fileURLToPath } from "node:url";

const dir = path.dirname(fileURLToPath(import.meta.url));

function open() {
  const win = new BrowserWindow({ width: 520, height: 900, autoHideMenuBar: true, backgroundColor: "#15161a" });
  win.loadFile(path.join(dir, "index.html"));
}

app.whenReady().then(open);
app.on("activate", () => BrowserWindow.getAllWindows().length || open());
app.on("window-all-closed", () => process.platform !== "darwin" && app.quit());
