package kr.urinote.app

import android.app.Activity
import android.app.AlarmManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.provider.Settings
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Device services for friend sharing, reminders and backup files (registered from lib.rs as
 * "device"; called from Rust, not from the webview).
 */
@InvokeArg
class SaveFileArgs {
  lateinit var fileName: String
  lateinit var contents: String
}

/** Larger files are not read (same limit as the desktop's backup.rs) */
private const val MAX_BACKUP_BYTES = 200L * 1024 * 1024

@TauriPlugin
class DevicePlugin(private val activity: Activity) : Plugin(activity) {
  private var multicastLock: WifiManager.MulticastLock? = null

  /** The name the user gave the phone ("Galaxy S24"), else the model name */
  @Command
  fun deviceName(invoke: Invoke) {
    val name =
      Settings.Global.getString(activity.contentResolver, Settings.Global.DEVICE_NAME)
        ?.takeIf { it.isNotBlank() } ?: Build.MODEL
    val result = JSObject()
    result.put("name", name)
    invoke.resolve(result)
  }

  /**
   * Android drops incoming multicast packets unless an app holds a multicast lock, so mDNS would
   * never see other devices. Held until the process ends (sharing runs as long as the app does).
   */
  @Command
  fun holdMulticast(invoke: Invoke) {
    if (multicastLock == null) {
      val wifi = activity.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
      multicastLock =
        wifi.createMulticastLock("urinote-mdns").apply {
          setReferenceCounted(false)
          acquire()
        }
    }
    invoke.resolve()
  }

  /**
   * Whether reminders can ring at the exact minute. Android 14+ denies SCHEDULE_EXACT_ALARM to new
   * installs until the user allows it; without it the notification plugin falls back to an
   * inexact alarm that Android may deliver late.
   */
  @Command
  fun exactAlarms(invoke: Invoke) {
    val allowed =
      Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
        activity.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()
    val result = JSObject()
    result.put("allowed", allowed)
    invoke.resolve(result)
  }

  /** Opens this app's "Alarms & reminders" switch in system settings */
  @Command
  fun openExactAlarmSettings(invoke: Invoke) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      activity.startActivity(
        Intent(
          Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
          Uri.parse("package:" + activity.packageName),
        )
      )
    }
    invoke.resolve()
  }

  /**
   * Backup export: the system "save to" screen (Downloads, Google Drive, ...), then writes the file.
   * Resolves { saved: false } when the user backs out.
   */
  @Command
  fun saveFile(invoke: Invoke) {
    val args = invoke.parseArgs(SaveFileArgs::class.java)
    val intent =
      Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "application/json"
        putExtra(Intent.EXTRA_TITLE, args.fileName)
      }
    startActivityForResult(invoke, intent, "saveFileResult")
  }

  @ActivityCallback
  fun saveFileResult(invoke: Invoke, result: ActivityResult) {
    val uri = result.data?.data
    val saved = result.resultCode == Activity.RESULT_OK && uri != null
    try {
      if (saved) {
        val contents = invoke.parseArgs(SaveFileArgs::class.java).contents
        // "wt": truncate when the user picks an existing file
        activity.contentResolver.openOutputStream(uri!!, "wt")!!.use {
          it.write(contents.toByteArray(Charsets.UTF_8))
        }
      }
      val res = JSObject()
      res.put("saved", saved)
      invoke.resolve(res)
    } catch (e: Exception) {
      invoke.reject(e.message ?: "could not write the file")
    }
  }

  /**
   * Backup import: the system file picker, then reads the file as text.
   * Resolves { contents } without contents when the user backs out.
   */
  @Command
  fun openFile(invoke: Invoke) {
    val intent =
      Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        // any file: file managers label .json inconsistently, and the app validates the contents
        type = "*/*"
      }
    startActivityForResult(invoke, intent, "openFileResult")
  }

  @ActivityCallback
  fun openFileResult(invoke: Invoke, result: ActivityResult) {
    val uri = result.data?.data
    val res = JSObject()
    try {
      if (result.resultCode == Activity.RESULT_OK && uri != null) {
        activity.contentResolver.openInputStream(uri)!!.use { input ->
          val bytes = input.readNBytesCompat(MAX_BACKUP_BYTES + 1)
          if (bytes.size > MAX_BACKUP_BYTES) throw IllegalArgumentException("file too large")
          res.put("contents", String(bytes, Charsets.UTF_8))
        }
      }
      invoke.resolve(res)
    } catch (e: Exception) {
      invoke.reject(e.message ?: "could not read the file")
    }
  }

  /** Reads up to `limit` bytes (InputStream.readNBytes needs API 33) */
  private fun java.io.InputStream.readNBytesCompat(limit: Long): ByteArray {
    val out = java.io.ByteArrayOutputStream()
    val buf = ByteArray(64 * 1024)
    while (out.size() < limit) {
      val n = read(buf, 0, minOf(buf.size.toLong(), limit - out.size()).toInt())
      if (n < 0) break
      out.write(buf, 0, n)
    }
    return out.toByteArray()
  }
}
