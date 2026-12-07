@echo off
rem Writes the sample PDFs (cargo test) and checks them with veraPDF's PDF/UA-1 rules.
rem Needs Rust, and veraPDF installed in %USERPROFILE%\verapdf (it needs Java).
cd /d "%~dp0"
echo Writing the sample PDFs and running the tests...
cargo test --quiet
if errorlevel 1 (
  echo.
  echo The tests did not pass. Nothing was checked.
  pause
  exit /b 1
)
if not exist "%USERPROFILE%\verapdf\verapdf.bat" (
  echo.
  echo veraPDF is not in %USERPROFILE%\verapdf, so the PDF/UA check cannot run.
  pause
  exit /b 1
)
rem veraPDF finds Java through JAVACMD, or "java" on the PATH; Oracle's installer puts it in this folder.
if "%JAVACMD%"=="" if exist "C:\Program Files (x86)\Common Files\Oracle\Java\java8path\java.exe" set "JAVACMD=C:\Program Files (x86)\Common Files\Oracle\Java\java8path\java.exe"
echo.
echo Checking the samples against PDF/UA-1 with veraPDF...
call "%USERPROFILE%\verapdf\verapdf.bat" --flavour ua1 --format text "target\pdf-samples\every-kind.pdf" "target\pdf-samples\json-letter-fr.pdf"
echo.
echo PASS means the file met every PDF/UA-1 rule veraPDF can check.
pause
