# WPMAGIC — خلفية سطح المكتب بالفيديو / Video Desktop Wallpaper

برنامج ويندوز (Rust) يشغّل فيديو كخلفية لسطح المكتب **وراء الأيقونات**، ويخزّن
الفيديو داخل ملف `exe` نفسه (مضاف في نهاية الملف) بدون ملفات خارجية.

A Windows desktop video wallpaper written in Rust. The video is embedded at the
end of the produced `.exe`, so the final file is fully self-contained.

---

## Build

```powershell
cargo build --release
```

النواتج / Outputs:

| File | Purpose |
| --- | --- |
| `target\release\wpmagic.exe` | لوحة التحكم بالخلفيات المتحركة / Video wallpaper control panel |
| `target\release\builder.exe` | أداة سطر أوامر لبناء خلفية بدون واجهة / CLI packager |

## Create a portable wallpaper / إنشاء خلفية قابلة للإرسال

On a Windows development PC with Rust installed, run:

```powershell
.\build-wallpaper.ps1 .\my-video.mp4 "$env:USERPROFILE\Desktop\MyWallpaper.exe"
```

The output `.exe` contains both the player and the video. Send that one file to
another 64-bit Windows PC and run it; the project, Rust, and builder are not
needed on the receiving PC. The target PC still needs Windows Media Foundation
and a codec that supports the video. Use an MP4 encoded with H.264 for broad
compatibility. CLI-built wallpapers are muted. The wallpaper is shown on the
primary display.

The executable is unsigned, so Windows may show an unknown-publisher warning.

## لوحة التحكم / Control panel

Run `wpmagic.exe`:

- **Select Video...** — اختر أي فيديو (mp4 / avi / mkv / mov / wmv / webm / m4v / mpg).
- **Set Icon...** *(optional)* — اختر ملف `.ico` لتغيير أيقونة الـ exe الناتج.
- **Mute audio (video only)** — افتراضياً مفعّل؛ يخزّن خيار كتم الصوت داخل الـ exe.
- **Play** — معاينة فورية للفيديو كخلفية.
- **Create Background** — يبني `wpmagic_background.exe` next to the panel and
  يشغّله مباشرة.

## CLI

```powershell
builder.exe <video> <output.exe> [mute|sound]
```

مثال:

```powershell
builder.exe sample.mp4 wpmagic_background.exe
```

The output path argument is used exactly as provided. Run the builder next to
`wpmagic.exe`; it uses that executable as the player stub. The final, muted
wallpaper executable is self-contained and can be copied by itself.

## كيف يعمل / How it works

1. يقرأ اللاعب نفسه (`current_exe`) ويتحقق من توقيع `WPMAGIC!` في آخر الملف.
2. إذا وُجد فيديو مدمج → يشتغل مباشرة كخلفية (بدون لوحة).
3. إذا لم يوجد → يفتح لوحة التحكم.
4. الفيديو يُفكّك عبر Media Foundation (NV12) ويُرفع إلى نسيج D3D11 ثم يُعرض
   بالـ Video Processor على الـ swapchain الخاص بنافذة ملتصقة بـ `WorkerW`
   (الطبقة الواقعة بين الخلفية والأيقونات) — أي **وراء الأيقونات**.
5. عند نهاية الفيديو يُعاد إنشاء القارئ ليعمل بلوب (تكرار) تلقائي.
6. يتم الإيقاف المؤقت تلقائياً عند تشغيل تطبيق ملء الشاشة
   (`SHQueryUserNotificationState`).

### صيغة النهاية / Footer format (17 bytes)

```text
[ ...PE image... ][ video bytes ][ u64 LE size ][ flags ][ "WPMAGIC!" ]
```

`flags` bit 0 = mute audio. يتم تحديث الأيقونة **قبل** إضافة الفيديو لأن
`BeginUpdateResourceW` يعيد كتابة موارد الـ PE ويقص أي بيانات مضافة بعده.

## Notes

- السجل التشخيصي: `%TEMP%\wpmagic.log`
- استهلاك الذاكرة للفيديو 640×360 حوالي 58MB (مع فك الترميز وD3D11).
- الخلفية تعمل على الشاشة الأساسية فقط.
- للتجربة السريعة يوجد `wpmagic_background.exe` مبني من `sample.mp4`.
