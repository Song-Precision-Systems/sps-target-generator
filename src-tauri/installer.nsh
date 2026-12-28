Var OldFolder

!macro REMOVE_CACHE DIR
  StrCpy $R1 0
  ${Do}
    RMDir /r "${DIR}\data\cache\EBWebView"
    ${IfNot} ${FileExists} "${DIR}\data\cache\EBWebView"
      ${ExitDo}
    ${EndIf}
    Sleep 250
    IntOp $R1 $R1 + 1
  ${LoopUntil} $R1 >= 20
  RMDir "${DIR}\data\cache"
  RMDir "${DIR}\data"
!macroend

!macro REMOVE_SETTINGS DIR
  Delete "${DIR}\data\settings.json"
  Delete "${DIR}\data\settings.json.*"
  RMDir "${DIR}\data"
!macroend

!macro REMOVE_OLD_LAYOUT DIR
  Delete "${DIR}\WebView2Loader.dll"
  Delete "${DIR}\License.txt"
  Delete "${DIR}\Font Licenses.txt"
!macroend

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $OldFolder SHCTX "${MANUPRODUCTKEY}" ""
  ${If} $OldFolder == $INSTDIR
    StrCpy $OldFolder ""
  ${EndIf}
  !insertmacro REMOVE_OLD_LAYOUT "$INSTDIR"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldFolder != ""
  ${AndIf} ${FileExists} "$OldFolder\*"
    !insertmacro CheckIfAppIsRunning "$OldFolder\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    ${If} ${FileExists} "$OldFolder\data\settings.json"
    ${AndIfNot} ${FileExists} "$INSTDIR\data\settings.json"
      ClearErrors
      CreateDirectory "$INSTDIR\data"
      CopyFiles /SILENT "$OldFolder\data\settings.json" "$INSTDIR\data"
      ${IfNot} ${Errors}
        !insertmacro REMOVE_SETTINGS "$OldFolder"
      ${EndIf}
    ${EndIf}
    Delete "$OldFolder\${MAINBINARYNAME}.exe"
    Delete "$OldFolder\uninstall.exe"
    Delete "$OldFolder\licenses\License.txt"
    Delete "$OldFolder\licenses\Fonts.txt"
    RMDir "$OldFolder\licenses"
    !insertmacro REMOVE_OLD_LAYOUT "$OldFolder"
    !insertmacro REMOVE_CACHE "$OldFolder"
    RMDir "$OldFolder"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro REMOVE_CACHE "$INSTDIR"
    ${If} $DeleteAppDataCheckboxState = 1
      !insertmacro REMOVE_SETTINGS "$INSTDIR"
    ${EndIf}
    RMDir "$INSTDIR"
  ${EndIf}
!macroend
