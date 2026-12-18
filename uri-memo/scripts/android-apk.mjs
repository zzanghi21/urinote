// Builds Android packages, also on Windows without Developer Mode.
//
// `tauri android build` links the Rust library into the Gradle project with a symlink, which
// Windows only allows with Developer Mode (or admin). If that step fails, this copies the
// libraries instead and finishes with Gradle, skipping Gradle's own Rust step.
//
//   npm run android:apk                 # debug APK, x86_64 (emulator)
//   npm run android:apk -- aarch64      # debug APK for phones
//   npm run android:release             # release AAB (Google Play) + APK, all phone ABIs,
//                                       # signed with gen/android/keystore.properties (docs/RELEASE.md)
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const release = process.argv.includes("--release");
const ABI = { x86_64: "x86_64", aarch64: "arm64-v8a", armv7: "armeabi-v7a", i686: "x86" };
const TRIPLE = {
  x86_64: "x86_64-linux-android",
  aarch64: "aarch64-linux-android",
  armv7: "armv7-linux-androideabi",
  i686: "i686-linux-android",
};
const named = process.argv.slice(2).filter((a) => !a.startsWith("--"));
// release: 64-bit and 32-bit ARM phones plus x86_64 (Chromebooks, emulators)
const targets = named.length > 0 ? named : release ? ["aarch64", "armv7", "x86_64"] : ["x86_64"];
for (const t of targets) {
  if (!ABI[t]) throw new Error(`unknown target ${t} (x86_64, aarch64, armv7, i686)`);
}
if (!release && targets.length > 1) throw new Error("debug builds take one target");

const sdk = process.env.ANDROID_HOME ?? join(homedir(), "AppData", "Local", "Android", "Sdk");
const env = { ...process.env, ANDROID_HOME: sdk };
const run = (cmd, args, cwd) =>
  spawnSync(cmd, args, { cwd, env, stdio: "inherit", shell: process.platform === "win32" }).status;

const android = join(app, "src-tauri", "gen", "android");
const profile = release ? "release" : "debug";
if (release && !existsSync(join(android, "keystore.properties"))) {
  console.warn("\nNo gen/android/keystore.properties: the release build will be unsigned.\n");
}

const started = Date.now();
const tauriArgs =["tauri", "android", "build", ...(release ? ["--aab", "--apk"] : ["--debug", "--apk"])];
const status = run("npx", [...tauriArgs, "--target", ...targets], app);

// Gradle flavor: one ABI, or "universal" for a multi-ABI release
const flavor =
  targets.length > 1
    ? "Universal"
    : targets[0] === "x86_64"
      ? "X86_64"
      : targets[0][0].toUpperCase() + targets[0].slice(1);
const profileCap = release ? "Release" : "Debug";

if (status !== 0) {
  const libs = targets.map((t) => join(app, "src-tauri", "target", TRIPLE[t], profile, "liburinote_lib.so"));
  // built by this run (a library left from an earlier build must not be packaged)
  const fresh = (lib) => existsSync(lib) && statSync(lib).mtimeMs >= started;
  // tauri stops at the first target's symlink: build the remaining targets one by one (each
  // compiles, then fails at the same step)
  targets.forEach((t, i) => {
    if (!fresh(libs[i])) run("npx", [...tauriArgs, "--target", t], app);
  });
  if (!libs.every(fresh)) process.exit(status ?? 1);
  console.log("\nSymlink step failed (Windows without Developer Mode?) — copying the libraries instead");
  const jniRoot = join(android, "app", "src", "main", "jniLibs");
  // only the libraries of this build: a leftover debug or other-ABI library would be packaged too
  if (existsSync(jniRoot)) {
    for (const dir of readdirSync(jniRoot)) rmSync(join(jniRoot, dir), { recursive: true, force: true });
  }
  targets.forEach((t, i) => {
    const jni = join(jniRoot, ABI[t]);
    mkdirSync(jni, { recursive: true });
    copyFileSync(libs[i], join(jni, "liburinote_lib.so"));
  });
  const gradle = join(android, process.platform === "win32" ? "gradlew.bat" : "gradlew");
  const tasks = release
    ? [`bundle${flavor}Release`, `assemble${flavor}Release`]
    : [`assemble${flavor}Debug`];
  const code = run(gradle, [...tasks, "-x", `rustBuild${flavor}${profileCap}`], android);
  if (code !== 0) process.exit(code ?? 1);
}

const outputs = join(android, "app", "build", "outputs");
const dir = flavor === "Universal" ? "universal" : flavor === "X86_64" ? "x86_64" : targets[0];
console.log(`\nAPK: ${join(outputs, "apk", dir, profile)}`);
if (release) console.log(`AAB: ${join(outputs, "bundle", `${dir}Release`)}`);
