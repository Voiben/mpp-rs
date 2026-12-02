# GitHub Actions Build Setup

## Status: Ready to Push

✅ Git repo initialized locally.  
✅ GitHub Actions workflow created (`.github/workflows/build.yml`).  
✅ 2 commits staged:
- `d9a955a` — initial: Excel import, calamine dep
- `e35bee0` — feat: add GitHub Actions build workflow

## To Deploy

1. **Create GitHub repo** (or use existing):
   ```
   https://github.com/YOUR_USERNAME/mpp-rs
   ```

2. **Add remote & push**:
   ```powershell
   git remote add origin https://github.com/YOUR_USERNAME/mpp-rs.git
   git branch -M main
   git push -u origin main
   ```

3. **Watch build**:
   - Go to: `https://github.com/YOUR_USERNAME/mpp-rs/actions`
   - Wait for workflow to complete (~3-5 min).
   - Logs show: `Build release`, `Run tests`, `Copy binary`.

4. **Download binary**:
   - Click latest workflow run → `Artifacts` → `mpp-rs-win64-...`
   - Extract `mpp-rs.exe` from zip.

## Workflow Details

**File**: `.github/workflows/build.yml`

**Triggers**:
- Push to `main` branch.
- Pull requests to `main`.

**Matrix**: `stable-x86_64-pc-windows-msvc` (MSVC toolchain, no MinGW issues).

**Steps**:
1. Checkout code.
2. Install Rust + MSVC toolchain.
3. `cargo build --release` → `target/release/mpp-rs.exe`.
4. `cargo test --lib` (no linking, units only).
5. Copy exe to `dist/`.
6. Create zip: `mpp-rs-0.1.0-win64-{sha}.zip`.
7. Upload as artifact (30-day retention).
8. (Optional) Create GitHub Release on tag `v*`.

## Post-Build: Manual QA

Once binary is ready:

```powershell
# 1. Download mpp-rs.exe from artifact
# 2. Extract to local dir
cd path/to/mpp-rs

# 3. Install QA setup (Python + template)
powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -TemplatePath "D:\qa\blank.mpp"

# 4. Run QA suite
powershell -ExecutionPolicy Bypass -File scripts\qa-smoke.ps1

# 5. Manual test M-E1 to M-E6 (Excel cases)
.\bin\mpp-rs.exe import samples\mau-tien-do.xlsx -o test.json
.\bin\mpp-rs.exe validate test.json
.\bin\mpp-rs.exe schedule test.json
```

Expected: **18 PASS, 0 FAIL** (or 16 PASS, 2 SKIP if no template/Python/Java).

## Repo URL Template

Replace `YOUR_USERNAME`:
- **HTTPS** (recommended):
  ```
  https://github.com/YOUR_USERNAME/mpp-rs.git
  ```
- **SSH** (if keys set):
  ```
  git@github.com:YOUR_USERNAME/mpp-rs.git
  ```

## Next Steps

1. Create / link GitHub repo.
2. Push code.
3. Watch Actions build.
4. Download exe + run QA.
5. Report results.
