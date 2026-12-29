; Установщик JoyDock: приветствие, описание, папка, установка, поздравление
Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include LogicLib.nsh
!include nsDialogs.nsh
!include WinMessages.nsh
!include FileFunc.nsh
!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\JoyDock"
!define WV "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define BG 0x0B0B10
!define FG 0xFAFAFA
!define DIM 0xA9A9B4

Name "JoyDock"
Caption "Установка JoyDock"
OutFile "${OUT}"
Icon "${SRC}\icon.ico"
UninstallIcon "${SRC}\icon.ico"
InstallDir "$LOCALAPPDATA\Programs\JoyDock"
InstallDirRegKey HKCU "Software\JoyDock" "InstallDir"
BrandingText " "
XPStyle on
ShowInstDetails nevershow
InstProgressFlags smooth
AutoCloseWindow true
SetOverwrite on
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Russian.nlf"
MiscButtonText "Назад" "Далее" "Отмена" "Закрыть"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1049 "ProductName" "JoyDock"
VIAddVersionKey /LANG=1049 "FileDescription" "Установка JoyDock"
VIAddVersionKey /LANG=1049 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1049 "LegalCopyright" "JoyDock"

Var Dpi
Var Side
Var Pic
Var FBig
Var FMid
Var FText
Var FSmall
Var Page
Var Dir
Var Space
Var CDesk
Var CAuto
Var CRun
Var Desk
Var Auto
Var Bar

Page custom pWelcome
Page custom pAbout
Page custom pFolder lFolder
Page instfiles "" sInstall
Page custom pFinish lFinish
UninstPage uninstConfirm
UninstPage instfiles

; пиксели макета -> пиксели экрана
!macro px OUTV V
  IntOp ${OUTV} ${V} * $Dpi
  IntOp ${OUTV} ${OUTV} / 96
!macroend
!macro place HWND X Y W H
  !insertmacro px $R1 ${X}
  !insertmacro px $R2 ${Y}
  !insertmacro px $R3 ${W}
  !insertmacro px $R4 ${H}
  System::Call 'user32::MoveWindow(p ${HWND}, i R1, i R2, i R3, i R4, i 1)'
!macroend
; тёмные системные кнопки (Windows 10 1809 и новее)
!macro dark HWND
  System::Call 'uxtheme::SetWindowTheme(p ${HWND}, w "DarkMode_Explorer", p 0)'
!macroend
!macro label X Y W H FONT COLOR TEXT
  nsDialogs::CreateControl STATIC ${WS_VISIBLE}|${WS_CHILD}|0x80 0 0 0 10 10 `${TEXT}`
  Pop $0
  !insertmacro place $0 ${X} ${Y} ${W} ${H}
  SendMessage $0 ${WM_SETFONT} ${FONT} 1
  SetCtlColors $0 ${COLOR} ${BG}
!macroend
!macro check VAR Y TEXT STATE
  nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP}|${BS_AUTOCHECKBOX} 0 0 0 10 10 `${TEXT}`
  Pop ${VAR}
  !insertmacro place ${VAR} 40 ${Y} 440 26
  SendMessage ${VAR} ${WM_SETFONT} $FText 1
  System::Call 'uxtheme::SetWindowTheme(p ${VAR}, w " ", w " ")'
  SetCtlColors ${VAR} ${FG} ${BG}
  SendMessage ${VAR} ${BM_SETCHECK} ${STATE} 0
!macroend
!macro step N
  ${If} $Pic <> 0
    System::Call 'gdi32::DeleteObject(p $Pic)'
  ${EndIf}
  !insertmacro px $R3 260
  !insertmacro px $R4 500
  StrCpy $R5 200
  ${If} $Dpi <= 96
    StrCpy $R5 100
  ${ElseIf} $Dpi <= 144
    StrCpy $R5 150
  ${EndIf}
  System::Call 'user32::LoadImage(p 0, t "$PLUGINSDIR\s${N}-$R5.bmp", i 0, i R3, i R4, i 0x10) p.s'
  Pop $Pic
  SendMessage $Side 0x172 0 $Pic
!macroend
!macro begin N
  !insertmacro step ${N}
  nsDialogs::Create 1018
  Pop $Page
  ${If} $Page == error
    Abort
  ${EndIf}
  SetCtlColors $Page "" ${BG}
!macroend
!macro button ID TEXT
  GetDlgItem $0 $HWNDPARENT ${ID}
  SendMessage $0 ${WM_SETTEXT} 0 "STR:${TEXT}"
!macroend

Function .onInit
  InitPluginsDir
  StrCpy $Pic 0
  StrCpy $Desk 1
  StrCpy $Auto 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    ; обновление: ждём, пока прежняя копия закроется
    StrCpy $2 0
    ${DoWhile} $2 < 60
      Call locked
      Pop $3
      ${If} $3 == 0
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $2 $2 + 1
    ${Loop}
    StrCpy $Desk 2 ; ярлыки не трогаем
    StrCpy $Auto 2
  ${EndIf}
  ${IfNot} ${Silent}
    SetOutPath $PLUGINSDIR
    File "art\*.bmp"
    System::Call 'uxtheme::#135(i 2)'
  ${EndIf}
FunctionEnd

; кладёт в стек 1, если JoyDock.exe занят
Function locked
  StrCpy $R9 0
  ${If} ${FileExists} "$INSTDIR\JoyDock.exe"
    ClearErrors
    FileOpen $R8 "$INSTDIR\JoyDock.exe" a
    ${If} ${Errors}
      StrCpy $R9 1
    ${Else}
      FileClose $R8
    ${EndIf}
  ${EndIf}
  Push $R9
FunctionEnd

Function .onGUIInit
  System::Call 'user32::GetDC(p 0) p.r0'
  System::Call 'gdi32::GetDeviceCaps(p r0, i 88) i.r1'
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  StrCpy $Dpi $1
  CreateFont $FBig "Segoe UI Semibold" 21 600
  CreateFont $FMid "Segoe UI Semibold" 11 600
  CreateFont $FText "Segoe UI" 11 400
  CreateFont $FSmall "Segoe UI" 9 400
  System::Call '*(i 1) p.r2'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, p r2, i 4)'
  System::Free $2
  SetCtlColors $HWNDPARENT "" ${BG}
  ; окно 780 x 500 по центру
  !insertmacro px $3 780
  !insertmacro px $4 500
  System::Call '*(i 0, i 0, i r3, i r4) p.r5'
  System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -16) i.r6'
  System::Call 'user32::AdjustWindowRect(p r5, i r6, i 0)'
  System::Call '*$5(i .r3, i .r4, i .r6, i .r7)'
  System::Free $5
  IntOp $6 $6 - $3
  IntOp $7 $7 - $4
  System::Call 'user32::GetSystemMetrics(i 0) i.r3'
  System::Call 'user32::GetSystemMetrics(i 1) i.r4'
  IntOp $3 $3 - $6
  IntOp $3 $3 / 2
  IntOp $4 $4 - $7
  IntOp $4 $4 / 2
  System::Call 'user32::MoveWindow(p $HWNDPARENT, i r3, i r4, i r6, i r7, i 0)'
  ; лишнее из стандартного окна убираем
  StrCpy $8 1028
  ${DoWhile} $8 <= 1046
    GetDlgItem $0 $HWNDPARENT $8
    ShowWindow $0 ${SW_HIDE}
    IntOp $8 $8 + 1
  ${Loop}
  GetDlgItem $0 $HWNDPARENT 1256
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 1018
  !insertmacro place $0 260 0 520 426
  GetDlgItem $0 $HWNDPARENT 2
  !insertmacro place $0 300 442 110 36
  SendMessage $0 ${WM_SETFONT} $FText 1
  !insertmacro dark $0
  GetDlgItem $0 $HWNDPARENT 3
  !insertmacro place $0 470 442 110 36
  SendMessage $0 ${WM_SETFONT} $FText 1
  !insertmacro dark $0
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Назад"
  GetDlgItem $0 $HWNDPARENT 1
  !insertmacro place $0 590 442 150 36
  SendMessage $0 ${WM_SETFONT} $FMid 1
  !insertmacro dark $0
  !insertmacro px $3 260
  !insertmacro px $4 500
  System::Call 'user32::CreateWindowEx(i 0, t "STATIC", t "", i 0x5000000E, i 0, i 0, i r3, i r4, p $HWNDPARENT, p 1999, p 0, p 0) p.r0'
  StrCpy $Side $0
FunctionEnd

Function pWelcome
  !insertmacro begin 1
  !insertmacro label 40 84 450 44 $FBig ${FG} "Добро пожаловать в JoyDock"
  !insertmacro label 40 140 440 80 $FText ${DIM} "Компьютер, которым можно управлять с дивана. Игры, программы, видео и сам рабочий стол, всё с одного геймпада."
  !insertmacro label 40 236 440 60 $FText ${DIM} "Установка займёт меньше минуты. Права администратора не нужны."
  !insertmacro label 40 392 440 20 $FSmall ${DIM} "Версия ${VERSION}"
  !insertmacro button 1 "Начать"
  !insertmacro button 2 "Отмена"
  nsDialogs::Show
FunctionEnd

Function pAbout
  !insertmacro begin 2
  !insertmacro label 40 40 450 44 $FBig ${FG} "Что умеет JoyDock"
  !insertmacro label 40 100 440 22 $FMid ${FG} "Одна библиотека"
  !insertmacro label 40 123 440 42 $FSmall ${DIM} "Установленные игры из Steam, Epic Games и GOG вместе, а рядом все программы из меню «Пуск»."
  !insertmacro label 40 170 440 22 $FMid ${FG} "Управление Windows с геймпада"
  !insertmacro label 40 193 440 42 $FSmall ${DIM} "Курсор на левом стике, прокрутка на правом, клавиатура на кнопке X."
  !insertmacro label 40 240 440 22 $FMid ${FG} "Всё под рукой"
  !insertmacro label 40 263 440 42 $FSmall ${DIM} "Громкость каждой программы, заряд геймпада и наушников, вибрация, гироскоп, темы и обои."
  !insertmacro label 40 310 440 22 $FMid ${FG} "Не мешает играть"
  !insertmacro label 40 333 440 42 $FSmall ${DIM} "Во время игры интерфейс закрывается и освобождает память. Центральная кнопка вернёт его обратно."
  !insertmacro button 1 "Далее"
  nsDialogs::Show
FunctionEnd

Function space
  ${DriveSpace} "$INSTDIR\" "/D=F /S=M" $1
  ${If} $1 == ""
    StrCpy $1 "Нужно около 20 МБ"
  ${ElseIf} $1 > 2048
    IntOp $1 $1 / 1024
    StrCpy $1 "Нужно около 20 МБ, на диске свободно $1 ГБ"
  ${Else}
    StrCpy $1 "Нужно около 20 МБ, на диске свободно $1 МБ"
  ${EndIf}
  ${NSD_SetText} $Space $1
FunctionEnd
Function onDir
  Pop $0
  ${NSD_GetText} $Dir $INSTDIR
  Call space
FunctionEnd
Function onBrowse
  Pop $0
  nsDialogs::SelectFolderDialog "Куда установить JoyDock?" "$INSTDIR"
  Pop $0
  ${If} $0 != error
    ; всегда отдельная папка, чтобы файлы не смешались с чужими
    StrLen $1 $0
    StrCpy $2 $0 1 -1
    ${If} $2 == "\"
      IntOp $1 $1 - 1
      StrCpy $0 $0 $1
    ${EndIf}
    StrCpy $2 $0 8 -8
    ${If} $2 != "\JoyDock"
      StrCpy $0 "$0\JoyDock"
    ${EndIf}
    ${NSD_SetText} $Dir $0
  ${EndIf}
FunctionEnd

Function pFolder
  !insertmacro begin 3
  !insertmacro label 40 40 450 44 $FBig ${FG} "Куда установить?"
  !insertmacro label 40 96 440 46 $FText ${DIM} "Можно оставить как есть. Эта папка доступна без прав администратора."
  nsDialogs::CreateControl EDIT ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP}|${ES_AUTOHSCROLL}|${WS_BORDER} 0 0 0 10 10 "$INSTDIR"
  Pop $Dir
  !insertmacro place $Dir 40 160 330 30
  SendMessage $Dir ${WM_SETFONT} $FText 1
  SetCtlColors $Dir ${FG} 0x1F1F23
  nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP} 0 0 0 10 10 "Обзор…"
  Pop $0
  !insertmacro place $0 380 159 100 32
  SendMessage $0 ${WM_SETFONT} $FText 1
  !insertmacro dark $0
  GetFunctionAddress $1 onBrowse
  nsDialogs::OnClick $0 $1
  !insertmacro label 40 200 440 22 $FSmall ${DIM} ""
  StrCpy $Space $0
  GetFunctionAddress $1 onDir
  nsDialogs::OnChange $Dir $1
  Call space
  !insertmacro check $CDesk 262 "Ярлык на рабочем столе" $Desk
  !insertmacro check $CAuto 298 "Запускать вместе с Windows" $Auto
  !insertmacro button 1 "Установить"
  nsDialogs::Show
FunctionEnd

Function lFolder
  ${NSD_GetText} $Dir $INSTDIR
  ${NSD_GetState} $CDesk $Desk
  ${NSD_GetState} $CAuto $Auto
  StrCpy $0 $INSTDIR 2 1
  ${If} $0 != ":\"
    MessageBox MB_OK|MB_ICONEXCLAMATION "Укажите полный путь, например C:\Games\JoyDock."
    Abort
  ${EndIf}
  ClearErrors
  CreateDirectory "$INSTDIR"
  FileOpen $1 "$INSTDIR\.joydock-test" w
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "В эту папку нельзя записывать без прав администратора. Выберите другую."
    Abort
  ${EndIf}
  FileClose $1
  Delete "$INSTDIR\.joydock-test"
  Call locked
  Pop $0
  ${If} $0 == 1
    MessageBox MB_OKCANCEL|MB_ICONINFORMATION "JoyDock сейчас открыт. Закрыть его и продолжить?" IDOK +2
    Abort
    nsExec::Exec 'taskkill /IM JoyDock.exe /F'
    Pop $0
    Sleep 800
  ${EndIf}
FunctionEnd

Function sInstall
  !insertmacro step 4
  FindWindow $Page "#32770" "" $HWNDPARENT
  SetCtlColors $Page "" ${BG}
  !insertmacro place $Page 260 0 520 426
  GetDlgItem $0 $Page 1016
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Page 1027
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $Page 1030
  ShowWindow $0 ${SW_HIDE}
  ; стандартный значок страницы
  GetDlgItem $1 $Page 1006
  StrCpy $0 0
  ${Do}
    FindWindow $0 "Static" "" $Page $0
    ${If} $0 = 0
      ${ExitDo}
    ${EndIf}
    ${If} $0 <> $1
      ShowWindow $0 ${SW_HIDE}
    ${EndIf}
  ${Loop}
  GetDlgItem $0 $Page 1006
  !insertmacro place $0 40 236 440 22
  SendMessage $0 ${WM_SETFONT} $FSmall 1
  SetCtlColors $0 ${DIM} ${BG}
  GetDlgItem $Bar $Page 1004
  !insertmacro place $Bar 40 204 440 14
  System::Call 'uxtheme::SetWindowTheme(p $Bar, w " ", w " ")'
  SendMessage $Bar 0x409 0 0xEB6325
  SendMessage $Bar 0x2001 0 0x2A2727
  System::Call 'user32::CreateWindowEx(i 0, t "STATIC", t "Устанавливаю JoyDock", i 0x50000080, i 0, i 0, i 10, i 10, p $Page, p 0, p 0, p 0) p.r0'
  !insertmacro place $0 40 84 450 44
  SendMessage $0 ${WM_SETFONT} $FBig 1
  SetCtlColors $0 ${FG} ${BG}
  System::Call 'user32::CreateWindowEx(i 0, t "STATIC", t "Пока можно взять геймпад и сесть поудобнее.", i 0x50000080, i 0, i 0, i 10, i 10, p $Page, p 0, p 0, p 0) p.r0'
  !insertmacro place $0 40 140 440 40
  SendMessage $0 ${WM_SETFONT} $FText 1
  SetCtlColors $0 ${DIM} ${BG}
FunctionEnd

Section "JoyDock"
  SetDetailsPrint none
  SetOutPath "$INSTDIR"
  SetDetailsPrint textonly
  DetailPrint "Копирую программу"
  SetDetailsPrint none
  ClearErrors
  File "${SRC}\JoyDock.exe"
  File "${SRC}\WebView2Loader.dll"
  File "${SRC}\Лицензии.txt"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "Не удалось записать файлы. Закройте JoyDock и попробуйте ещё раз." /SD IDOK
    Abort
  ${EndIf}
  WriteUninstaller "$INSTDIR\Удалить JoyDock.exe"
  ${IfNot} ${Silent}
    Sleep 500
  ${EndIf}
  SetDetailsPrint textonly
  DetailPrint "Создаю ярлыки"
  SetDetailsPrint none
  ${If} $Desk != 2
    CreateShortCut "$SMPROGRAMS\JoyDock.lnk" "$INSTDIR\JoyDock.exe"
    ${If} $Desk == 1
      CreateShortCut "$DESKTOP\JoyDock.lnk" "$INSTDIR\JoyDock.exe"
    ${EndIf}
  ${EndIf}
  WriteRegStr HKCU "Software\JoyDock" "InstallDir" "$INSTDIR"
  ${If} $Auto == 1
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "JoyDock" '"$INSTDIR\JoyDock.exe"'
  ${EndIf}
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "JoyDock"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "JoyDock"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\JoyDock.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Удалить JoyDock.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNKEY}" "EstimatedSize" 18500
  ${IfNot} ${Silent}
    SetDetailsPrint textonly
    DetailPrint "Почти готово"
    Sleep 700
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ${If} ${Silent}
    Exec '"$INSTDIR\JoyDock.exe"'
  ${EndIf}
FunctionEnd

Function onWeb
  Pop $0
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
FunctionEnd

Function pFinish
  !insertmacro begin 5
  !insertmacro label 40 84 450 44 $FBig ${FG} "Поздравляем, всё готово!"
  !insertmacro label 40 140 440 70 $FText ${DIM} "JoyDock установлен. Подключите геймпад, устройтесь поудобнее и нажмите A."
  ReadRegStr $1 HKLM "SOFTWARE\WOW6432Node\${WV}" "pv"
  ${If} $1 == ""
    ReadRegStr $1 HKCU "Software\${WV}" "pv"
  ${EndIf}
  ${If} $1 == ""
    !insertmacro label 40 226 440 64 $FSmall 0xFDBA74 "В этой системе не найден компонент Microsoft WebView2. Без него окно JoyDock не откроется. Установите его с сайта Microsoft (пункт Evergreen Bootstrapper)."
    nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP} 0 0 0 10 10 "Открыть страницу загрузки"
    Pop $0
    !insertmacro place $0 40 296 230 34
    SendMessage $0 ${WM_SETFONT} $FText 1
    !insertmacro dark $0
    GetFunctionAddress $1 onWeb
    nsDialogs::OnClick $0 $1
    !insertmacro check $CRun 356 "Запустить JoyDock" 0
  ${Else}
    !insertmacro check $CRun 236 "Запустить JoyDock" 1
  ${EndIf}
  !insertmacro button 1 "Готово"
  GetDlgItem $0 $HWNDPARENT 2
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 3
  ShowWindow $0 ${SW_HIDE}
  nsDialogs::Show
FunctionEnd
Function lFinish
  ${NSD_GetState} $CRun $0
  ${If} $0 == 1
    SetOutPath "$INSTDIR"
    Exec '"$INSTDIR\JoyDock.exe"'
  ${EndIf}
FunctionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM JoyDock.exe /F'
  Pop $0
  Sleep 800
  Delete "$INSTDIR\JoyDock.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Лицензии.txt"
  Delete "$INSTDIR\Удалить JoyDock.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\JoyDock.lnk"
  Delete "$DESKTOP\JoyDock.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "JoyDock"
  DeleteRegKey HKCU "${UNKEY}"
  DeleteRegKey HKCU "Software\JoyDock"
  MessageBox MB_YESNO|MB_ICONQUESTION "Удалить и настройки JoyDock?" /SD IDNO IDNO keep
    Delete "$APPDATA\JoyDock\settings.json"
    RMDir "$APPDATA\JoyDock"
    RMDir /r "$LOCALAPPDATA\JoyDock"
    RMDir /r "$LOCALAPPDATA\app.joydock.desktop"
  keep:
SectionEnd
