Remove-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\deliver2.ps1" -ErrorAction SilentlyContinue
Remove-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\grep_sig.ps1" -ErrorAction SilentlyContinue
Remove-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\final_check.ps1" -ErrorAction SilentlyContinue
Remove-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\cleanup_check.ps1" -ErrorAction SilentlyContinue
Remove-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\check_shortcut.ps1" -ErrorAction SilentlyContinue

$builder = "C:\Users\Abood\Desktop\WPMAGIC\target\release\builder.exe"
$in = "C:\Users\Abood\Desktop\WPMAGIC\test_user.mp4"
& $builder $in "C:\Users\Abood\Desktop\WPMAGIC\unused.exe"
"builder_exit=$LASTEXITCODE"
Copy-Item -Force -Path "C:\Users\Abood\Desktop\WPMAGIC\test_user_wallpaper.exe" -Destination "C:\Users\Abood\Desktop\WPMAGIC\test_user_wallpaper.exe"

$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut("$env:USERPROFILE\Desktop\WPMAGIC.lnk")
$sc.TargetPath = "C:\Users\Abood\Desktop\WPMAGIC\test_user_wallpaper.exe"
$sc.WorkingDirectory = "C:\Users\Abood\Desktop\WPMAGIC"
$sc.Save()
"shortcut updated"

$exe = "C:\Users\Abood\Desktop\WPMAGIC\test_user_wallpaper.exe"
Remove-Item -Force -Path "$env:TEMP\wpmagic.log" -ErrorAction SilentlyContinue
$p = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 8
"alive=$([bool](Get-Process -Id $p.Id -ErrorAction SilentlyContinue))"
Get-Content "$env:TEMP\wpmagic.log"
Get-Process -Id $p.Id -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
