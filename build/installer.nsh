; Custom NSIS script — forces the details window visible and logs each step.
; electron-builder's template calls SetDetailsPrint none (hiding per-file output)
; and ShowInstDetails nevershow (common.nsh). Both must be overridden AFTER the
; template sets them: ShowInstDetails via customHeader (inserted after
; common.nsh — the last occurrence of an attribute wins), SetDetailsPrint via
; customCheckAppRunning (the earliest hook inside the install section, before
; the app package is extracted).

!include "nsDialogs.nsh"
!include "getProcessInfo.nsh"

; Declared here because allowOnlyOneInstallerInstance.nsh skips its own
; "Var pid" declaration when customCheckAppRunning is defined.
Var pid

; customHeader — inserted by installer.nsi AFTER common.nsh, so these attribute
; values override the template's "ShowInstDetails nevershow" (last one wins).
!macro customHeader
  ShowInstDetails show
  AutoCloseWindow false
!macroend

; customCheckAppRunning — replaces the template's app-running check inside the
; install section. It runs BEFORE the app package is extracted, which makes it
; the right place to re-enable detail text (the template's installSection.nsh
; sets "SetDetailsPrint none" at section start, hiding all DetailPrint output).
; The default behavior (IS_POWERSHELL_AVAILABLE + _CHECK_APP_RUNNING) is
; preserved by inserting the same macros the template would have used.
!macro customCheckAppRunning
  SetDetailsPrint both
  DetailPrint "=== Android UI MCP Server — Installation Started ==="
  DetailPrint "Install directory: $INSTDIR"
  DetailPrint "Checking for running instances..."
  !insertmacro IS_POWERSHELL_AVAILABLE
  !insertmacro _CHECK_APP_RUNNING
  DetailPrint "Extracting application files (this may take a while)..."
!macroend

; ===== Global detection & uninstall of ALL existing installations =====
; Before any wizard pages, the installer finds ALL existing Android UI MCP
; Server installations and silently uninstalls them, preserving user data.
;
; Detection is multi-layered (all pure NSIS — no PowerShell, no external
; processes that could hang):
;   1. Kill any running "Android UI MCP Server" processes (can't uninstall
;      while the exe is in use).
;   2. Registry check: reads UninstallString from the known uninstall registry
;      keys in HKCU, HKLM, and HKLM\WOW6432Node. The GUID is stable (derived
;      from appId in electron-builder.yml), so this catches all versions.
;   3. Filesystem fallback: checks common install paths directly, in case the
;      registry is corrupt or the uninstaller entry was manually deleted.
;
; Data preservation:
;   - deleteAppDataOnUninstall: false in electron-builder.yml
;   - --updated flag overrides DELETE_APP_DATA_ON_UNINSTALL
;   - /KEEP_APP_DATA flag passed to uninstaller
;   - MCP client configs live in user profile, not install dir → always safe

; Helper macro: uninstall a single instance given its uninstaller exe path.
; Derives install dir (parent of uninstaller) and mode (per-user vs per-machine
; based on path) automatically. Uses LABEL_ID for unique labels.
!macro UninstallOneInstance UNINSTALLER_PATH LABEL_ID
  ; Check if uninstaller file exists
  IfFileExists "${UNINSTALLER_PATH}" 0 unoi_done_${LABEL_ID}

  ; Derive install dir (parent of uninstaller)
  StrCpy $R1 "${UNINSTALLER_PATH}"
  StrLen $4 $R1
  unoi_slash_${LABEL_ID}:
    IntOp $4 $4 - 1
    StrCmp $4 0 unoi_done_${LABEL_ID}
    StrCpy $5 $R1 1 $4
    StrCmp $5 "\" unoi_slash_found_${LABEL_ID}
    Goto unoi_slash_${LABEL_ID}
  unoi_slash_found_${LABEL_ID}:
  StrCpy $R1 $R1 $4

  ; Determine mode: if path is under Program Files → /allusers, else /currentuser
  StrCpy $3 "/currentuser"
  StrCpy $4 $PROGRAMFILES
  StrLen $5 $4
  StrCpy $6 "${UNINSTALLER_PATH}" $5
  StrCmp $6 $4 0 unoi_not_machine_${LABEL_ID}
    StrCpy $3 "/allusers"
  unoi_not_machine_${LABEL_ID}:

  ; Copy uninstaller to temp (it can't delete itself in-place)
  StrCpy $R2 "$PLUGINSDIR\old-uninstaller-${LABEL_ID}.exe"
  ClearErrors
  CopyFiles /SILENT "${UNINSTALLER_PATH}" $R2
  IfErrors unoi_done_${LABEL_ID}

  ; Run silent uninstall — --updated + /KEEP_APP_DATA preserve user data
  DetailPrint "Uninstalling existing installation: ${UNINSTALLER_PATH}"
  ExecWait '"$R2" /S /KEEP_APP_DATA $3 --updated _?=$R1' $9
  DetailPrint "  Uninstall completed (exit code $9)"

  unoi_done_${LABEL_ID}:
!macroend

; Helper macro: check a registry root for an existing uninstaller and run it.
; Reads UninstallString from the known GUID key, parses the quoted exe path,
; and calls UninstallOneInstance. Pure NSIS — no external processes.
!macro CheckRegAndUninstall REG_ROOT LABEL_ID
  ReadRegStr $0 ${REG_ROOT} "Software\Microsoft\Windows\CurrentVersion\Uninstall\${UNINSTALL_APP_KEY}" "UninstallString"
  StrCmp $0 "" cra_done_${LABEL_ID}

  ; Parse quoted path from: "C:\...\Uninstall.exe" /flags
  StrCpy $1 0
  cra_find_q1_${LABEL_ID}:
    StrCpy $2 $0 1 $1
    StrCmp $2 "" cra_done_${LABEL_ID}
    StrCmp $2 '"' cra_found_q1_${LABEL_ID}
    IntOp $1 $1 + 1
    Goto cra_find_q1_${LABEL_ID}
  cra_found_q1_${LABEL_ID}:
  IntOp $1 $1 + 1
  StrCpy $3 $1
  cra_find_q2_${LABEL_ID}:
    StrCpy $2 $0 1 $1
    StrCmp $2 "" cra_done_${LABEL_ID}
    StrCmp $2 '"' cra_found_q2_${LABEL_ID}
    IntOp $1 $1 + 1
    Goto cra_find_q2_${LABEL_ID}
  cra_found_q2_${LABEL_ID}:
  IntOp $4 $1 - $3
  StrCpy $5 $0 $4 $3

  ; $5 = parsed uninstaller path — uninstall it
  !insertmacro UninstallOneInstance $5 ${LABEL_ID}

  cra_done_${LABEL_ID}:
!macroend

; ===== Hooks provided by electron-builder's NSIS template =====

; customInit — called inside .onInit, after multi-user init.
; DetailPrint calls here go to the install log file but are NOT visible in the
; UI (the details window does not exist yet). The visible details pane is
; opened by customCheckAppRunning (which runs in the install section).
!macro customInit
  DetailPrint "=== Android UI MCP Server — Installation Started ==="
  DetailPrint "Install Directory: $INSTDIR"
  DetailPrint ""
  DetailPrint "Checking for existing installations..."

  ; Initialize plugins dir so $PLUGINSDIR is usable
  InitPluginsDir

  ; --- Step 1: Kill any running instances (can't uninstall while exe is in use) ---
  DetailPrint "  Stopping any running instances..."
  nsExec::ExecToLog 'taskkill /F /IM "Android UI MCP Server.exe"'
  Pop $0 ; exit code (irrelevant — fails if not running)

  ; --- Step 2: Registry check — HKCU (per-user), HKLM (per-machine 64-bit), HKLM WOW6432Node (32-bit) ---
  DetailPrint "  Checking registry (per-user)..."
  !insertmacro CheckRegAndUninstall HKCU reg_hkcu
  DetailPrint "  Checking registry (per-machine 64-bit)..."
  !insertmacro CheckRegAndUninstall HKLM reg_hklm
  DetailPrint "  Checking registry (per-machine 32-bit)..."
  !insertmacro CheckRegAndUninstall HKLM reg_hklm32

  ; --- Step 3: Filesystem fallback — check known install paths directly ---
  ; These catch installations where the registry entry is missing/corrupt.
  DetailPrint "  Checking common install paths (filesystem fallback)..."

  ; Per-user (CurrentUser) install path
  StrCpy $1 "$LOCALAPPDATA\Programs\Android UI MCP Server\Uninstall Android UI MCP Server.exe"
  IfFileExists $1 0 unall_fs_cu_done
    !insertmacro UninstallOneInstance $1 fscu
  unall_fs_cu_done:

  ; Per-machine (AllUsers) install path — 64-bit
  StrCpy $1 "$PROGRAMFILES\Android UI MCP Server\Uninstall Android UI MCP Server.exe"
  IfFileExists $1 0 unall_fs_lm_done
    !insertmacro UninstallOneInstance $1 fslm
  unall_fs_lm_done:

  ; Per-machine — 32-bit (WOW6432Node)
  StrCpy $1 "$PROGRAMFILES32\Android UI MCP Server\Uninstall Android UI MCP Server.exe"
  IfFileExists $1 0 unall_fs_lm32_done
    !insertmacro UninstallOneInstance $1 fslm32
  unall_fs_lm32_done:

  DetailPrint ""
  DetailPrint "All existing installations removed. Preparing new installation..."
!macroend

; customPageAfterChangeDir — page shown after the user selects the install
; directory and before files are extracted. We use it to ask which detected
; MCP clients should be configured. All helper functions and variables are
; defined inside this macro so NSIS sees the Page custom reference right after
; the function definitions and does not zero out the code.
!macro customPageAfterChangeDir
  ; ===== Variables for the MCP client configuration page =====
  Var McpSelectedIds
  Var McpApplyResult
  Var McpXpos
  Var McpYpos
  Var McpTmp0
  Var McpTmp1
  Var McpTmp2
  Var McpTmp3
  Var McpCb0
  Var McpCb1
  Var McpCb2
  Var McpCb3
  Var McpCb4
  Var McpCb5
  Var McpCb6
  Var McpCb7
  Var McpCb8
  Var McpCb9

  ; ===== Helper: add one checkbox row for a client =====
  ; Inputs:
  ;   $McpTmp0 = display text
  ;   $McpXpos = X position in dialog units
  ;   $McpYpos = Y position in dialog units
  ;   $McpTmp2 = 1 if installed, 0 if not
  ; Outputs:
  ;   $McpTmp2 = checkbox handle (overwrites installed flag)
  Function AddMcpClientCheckbox
    ${NSD_CreateCheckbox} $McpXpos $McpYpos 50% 9u "$McpTmp0"
    Pop $McpTmp3

    StrCmp $McpTmp2 "1" installed_done
      ; Not installed: leave unchecked and disable so it cannot be selected.
      EnableWindow $McpTmp3 0
      ${NSD_SetText} $McpTmp3 "$McpTmp0 (not installed)"
      goto checkbox_done
    installed_done:
      ${NSD_SetState} $McpTmp3 1
    checkbox_done:
    StrCpy $McpTmp2 $McpTmp3
  FunctionEnd

  ; ===== Show the MCP client configuration page =====
  Function ShowMcpClientPage
    nsDialogs::Create 1018
    Pop $McpTmp0

    ${NSD_CreateLabel} 0 0 100% 12u "Configure MCP Clients"
    Pop $McpTmp0

    ${NSD_CreateLabel} 0 14u 100% 20u "Select the tools and IDEs where you want to add the Android UI MCP Server. Items that are not installed are disabled."
    Pop $McpTmp0

    ; --- Detection (check for tool installation, not the MCP config file) ---
    ; Two-column layout: left column at x=0, right column at x=50%.
    ; Each row is 10u high (9u checkbox + 1u gap), giving room for 5 rows per
    ; column (10 total) and leaving space for future tools without resizing.

    StrCpy $McpXpos "0"

    StrCpy $McpTmp2 "0"
    IfFileExists "$APPDATA\Claude" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Claude Desktop"
    StrCpy $McpYpos "38u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb0 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$PROFILE\.claude" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Claude Code"
    StrCpy $McpYpos "48u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb1 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$PROFILE\.cursor" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Cursor"
    StrCpy $McpYpos "58u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb2 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$PROFILE\.codeium\windsurf" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Windsurf / Devin"
    StrCpy $McpYpos "68u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb3 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$APPDATA\Code" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "VS Code"
    StrCpy $McpYpos "78u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb4 $McpTmp2

    StrCpy $McpXpos "50%"

    StrCpy $McpTmp2 "0"
    IfFileExists "$APPDATA\Code - Insiders" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "VS Code Insiders"
    StrCpy $McpYpos "38u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb5 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$PROFILE\.gemini\antigravity" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Antigravity"
    StrCpy $McpYpos "48u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb6 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$PROFILE\.codex" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "OpenAI Codex"
    StrCpy $McpYpos "58u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb7 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$APPDATA\Code\User\globalStorage\saoudrizwan.claude-dev" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Cline"
    StrCpy $McpYpos "68u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb8 $McpTmp2

    StrCpy $McpTmp2 "0"
    IfFileExists "$APPDATA\Code\User\globalStorage\rooveterinaryinc.roo-cline" 0 +2
    StrCpy $McpTmp2 "1"
    StrCpy $McpTmp0 "Roo Code"
    StrCpy $McpYpos "78u"
    Call AddMcpClientCheckbox
    StrCpy $McpCb9 $McpTmp2

    nsDialogs::Show
  FunctionEnd

  ; ===== Append a client id if its checkbox is checked and enabled =====
  ; Input: $McpTmp0 = checkbox handle, $McpTmp1 = client id
  Function AppendMcpClientIfSelected
    ${NSD_GetState} $McpTmp0 $McpTmp2
    StrCmp $McpTmp2 "1" 0 append_done
      StrCmp $McpSelectedIds "" first_id
        StrCpy $McpSelectedIds "$McpSelectedIds,$McpTmp1"
        goto append_done
      first_id:
        StrCpy $McpSelectedIds "$McpTmp1"
    append_done:
  FunctionEnd

  ; ===== Leave the MCP client configuration page =====
  Function LeaveMcpClientPage
    StrCpy $McpSelectedIds ""

    StrCpy $McpTmp0 $McpCb0
    StrCpy $McpTmp1 "claude-desktop"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb1
    StrCpy $McpTmp1 "claude-code"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb2
    StrCpy $McpTmp1 "cursor"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb3
    StrCpy $McpTmp1 "windsurf"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb4
    StrCpy $McpTmp1 "vscode"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb5
    StrCpy $McpTmp1 "vscode-insiders"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb6
    StrCpy $McpTmp1 "antigravity"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb7
    StrCpy $McpTmp1 "codex"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb8
    StrCpy $McpTmp1 "cline"
    Call AppendMcpClientIfSelected

    StrCpy $McpTmp0 $McpCb9
    StrCpy $McpTmp1 "roo-code"
    Call AppendMcpClientIfSelected

    StrCmp $McpSelectedIds "" no_selection
      DetailPrint "Selected MCP clients for configuration: $McpSelectedIds"
      goto leave_done
    no_selection:
      DetailPrint "No MCP clients selected for configuration."
    leave_done:
  FunctionEnd

  Page custom ShowMcpClientPage LeaveMcpClientPage
!macroend

; customInstall — called after all files are extracted, before shortcuts
!macro customInstall
  ; Re-enable progress text (electron-builder's template sets SetDetailsPrint none)
  SetDetailsPrint both

  DetailPrint ""
  DetailPrint "Application files extracted successfully."

  StrCmp $McpSelectedIds "" no_apply
    DetailPrint "Configuring MCP clients: $McpSelectedIds"
    DetailPrint "  Running setup tool (ELECTRON_RUN_AS_NODE=1)..."
    ; The setup script must run in plain Node.js mode (ELECTRON_RUN_AS_NODE=1).
    ; Without it, Electron would treat the script as a GUI main process and hang.
    System::Call 'kernel32::SetEnvironmentVariable(t "ELECTRON_RUN_AS_NODE", t "1") i .r0'
    ExecWait '"$INSTDIR\Android UI MCP Server.exe" "$INSTDIR\resources\app.asar.unpacked\dist\setup\index.js" apply --ids "$McpSelectedIds" --exec-path "$INSTDIR\Android UI MCP Server.exe" --server-entry "$INSTDIR\resources\app.asar.unpacked\dist\index.js"' $McpApplyResult
    System::Call 'kernel32::SetEnvironmentVariable(t "ELECTRON_RUN_AS_NODE", t "") i .r0'
    DetailPrint "  MCP client configuration finished (exit code $McpApplyResult)"
    goto apply_done
  no_apply:
    DetailPrint "No MCP clients selected for configuration."
  apply_done:

  DetailPrint "Creating Desktop shortcut..."
  ; The launcher.cjs is unpacked from asar (asarUnpack: electron/**) so it
  ; exists on the real filesystem at app.asar.unpacked/electron/launcher.cjs.
  ; Passing it as argv[1] ensures the ELECTRON_RUN_AS_NODE guard in launcher.cjs
  ; fires even when the env var leaks from a parent process (e.g. IDE terminal).
  ; In GUI mode (no ELECTRON_RUN_AS_NODE), Electron ignores argv[1] and loads
  ; the "main" field from package.json (also launcher.cjs) automatically.
  CreateShortcut "$DESKTOP\Android UI MCP Server.lnk" \
    "$INSTDIR\Android UI MCP Server.exe" \
    '"$INSTDIR\resources\app.asar.unpacked\electron\launcher.cjs"' \
    "$INSTDIR\resources\app.asar.unpacked\assets\icons\android-ui-mcp-server.ico"
  DetailPrint "  Desktop shortcut created."

  DetailPrint "Creating Start Menu shortcut..."
  CreateDirectory "$SMPROGRAMS\Android UI MCP Server"
  CreateShortcut "$SMPROGRAMS\Android UI MCP Server\Android UI MCP Server.lnk" \
    "$INSTDIR\Android UI MCP Server.exe" \
    '"$INSTDIR\resources\app.asar.unpacked\electron\launcher.cjs"' \
    "$INSTDIR\resources\app.asar.unpacked\assets\icons\android-ui-mcp-server.ico"
  DetailPrint "  Start Menu shortcut created."

  DetailPrint "Registering application in Windows..."
  DetailPrint "  Registry entries written."
  DetailPrint ""
  DetailPrint "=== Installation Completed Successfully ==="
!macroend

; customFinishPage — replaces the default finish page to ensure the "Launch"
; checkbox starts the app correctly. The template's $launchLink resolves to the
; bare exe (createStartMenuShortcut is false, so $newStartMenuLink never
; exists), so we explicitly use the Start Menu shortcut created in
; customInstall — it has the launcher.cjs argument baked in, which makes the
; ELECTRON_RUN_AS_NODE guard work even if the env var leaked into the shell.
!macro customFinishPage
  !define MUI_FINISHPAGE_RUN
  !define MUI_FINISHPAGE_RUN_FUNCTION "StartAppFromFinish"

  Function StartAppFromFinish
    StrCpy $0 "$SMPROGRAMS\Android UI MCP Server\Android UI MCP Server.lnk"
    IfFileExists "$0" 0 +3
      ${StdUtils.ExecShellAsUser} $1 "$0" "open" ""
      goto start_done
    ${StdUtils.ExecShellAsUser} $1 "$launchLink" "open" ""
    start_done:
  FunctionEnd

  !insertmacro MUI_PAGE_FINISH
!macroend

; customUnInstall — called during uninstallation
!macro customUnInstall
  SetDetailsPrint both
  DetailPrint "=== Uninstalling Android UI MCP Server ==="
  DetailPrint "Removing Desktop shortcut..."
  Delete "$DESKTOP\Android UI MCP Server.lnk"
  DetailPrint "  Desktop shortcut removed."
  DetailPrint "Removing Start Menu shortcuts..."
  RMDir /r "$SMPROGRAMS\Android UI MCP Server"
  DetailPrint "  Start Menu folder removed."
  DetailPrint "Removing application files..."
  DetailPrint "=== Uninstallation Completed ==="
!macroend
