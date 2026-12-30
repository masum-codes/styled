# Makes settings.dll out of settings.cpp. Needed only after a change there: the library is part of the source tree.
# The compiler is the one Windhawk brings along (LLVM for MinGW with the headers of C++/WinRT and WinUI 2).
param(
    [string]$Compiler = "$env:ProgramFiles\Windhawk\Compiler\bin\clang++.exe",
    [string]$Out = "$PSScriptRoot\settings.dll",
    # With this it writes what it does to %TEMP%\styled-settings.log.
    [switch]$Log
)
$flags = '-std=c++23', '-O2', '-shared', '--target=x86_64-w64-mingw32', '-DUNICODE', '-D_UNICODE',
    '-DWINVER=0x0A00', '-D_WIN32_WINNT=0x0A00', '-D_WIN32_IE=0x0A00', '-DNTDDI_VERSION=0x0A000008', "-DWH_MOD_ID=L\`"settings\`"",
    '-ffunction-sections', '-fdata-sections', '-Wl,--gc-sections', '-static', '-s', '-Wall', '-Wno-unused-function',
    # Where it was made is nobody's business.
    "-ffile-prefix-map=$PSScriptRoot\=", "-ffile-prefix-map=$(Split-Path (Split-Path $Compiler))="
if ($Log) { $flags += '-DSTYLED_LOG' } else { $flags += '-Wno-unused-variable' }
& $Compiler @flags "$PSScriptRoot\settings.cpp" -o $Out -lcomctl32 -lole32 -loleaut32 -lruntimeobject -lshlwapi -luuid -luser32 -ladvapi32 -ld2d1 -ldwmapi -lgdi32 -lmsimg32 -luxtheme -ldwrite -lpropsys -lshell32
exit $LASTEXITCODE
