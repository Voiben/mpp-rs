# Push to GitHub & Build

## Prerequisites

1. GitHub account: https://github.com
2. Git installed locally ✅
3. Repo initialized locally ✅ (`git status` shows `clean`)

## Steps

### 1. Create GitHub Repo

**Option A: Web UI**
- Go: https://github.com/new
- Name: `mpp-rs`
- Description: "MS Project–like scheduler (Rust) with Excel import"
- Public/Private: **Public** (or Private if on Teams account)
- Skip templates
- Click **Create repository**

**Option B: GitHub CLI** (if installed)
```powershell
gh repo create mpp-rs --public --source=. --remote=origin --push
```

### 2. Add Remote & Push

Replace `YOUR_USERNAME`:

```powershell
cd "G:\ONEDRIVE_TRUONG.ETC1\OneDrive\Documents\BIM-MEP-Workspace\Projects\mpp-rs"

# Add remote
git remote add origin https://github.com/YOUR_USERNAME/mpp-rs.git

# Verify
git remote -v

# Push
git branch -M main
git push -u origin main
```

**Expected output:**
```
Enumerating objects: 101, done.
...
 * [new branch]      main -> main
Branch 'main' set up to track remote origin/main.
```

### 3. Watch Build on GitHub Actions

1. Go: `https://github.com/YOUR_USERNAME/mpp-rs/actions`
2. Click the workflow run (top of list)
3. Watch logs:
   - `Build release` (1-2 min)
   - `Run tests` (1-2 min)
   - `Upload artifact` (5-10 sec)

**Expected result**: ✅ Green checkmark, all steps pass.

If ❌ **Red X**: scroll down, read error, fix locally, commit + push again.

### 4. Download Binary

Once workflow completes:

1. Click the workflow run → **Artifacts** section (right sidebar).
2. Download: `mpp-rs-win64-<commit-hash>.zip` (5-10 MB).
3. Extract: `mpp-rs.exe`.

### 5. Run QA Locally

```powershell
# Extract binary to a temp dir
mkdir C:\mpp-rs-qa
cd C:\mpp-rs-qa
Expand-Archive -Path .\mpp-rs-win64-*.zip -DestinationPath .

# Install QA setup (needs blank template.mpp from MS Project)
powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -TemplatePath "D:\qa\blank.mpp"

# Run QA suite
powershell -ExecutionPolicy Bypass -File scripts\qa-smoke.ps1

# Check results (expect 18 PASS, 0 FAIL)
```

## GitHub Repo URL

Once pushed, your repo is live at:

```
https://github.com/YOUR_USERNAME/mpp-rs
```

**Visit to:**
- Browse code
- View workflow runs (Actions tab)
- Share with team
- Create releases

## Troubleshooting

### Push fails: "fatal: remote origin already exists"

```powershell
git remote remove origin
git remote add origin https://github.com/YOUR_USERNAME/mpp-rs.git
git push -u origin main
```

### Push fails: "403 Forbidden"

Check:
1. Repo exists (created on web UI).
2. Using correct username in URL.
3. If 2FA enabled: use Personal Access Token instead of password.
   ```
   git remote set-url origin https://YOUR_USERNAME:YOUR_PAT@github.com/YOUR_USERNAME/mpp-rs.git
   ```
   (Get PAT from: https://github.com/settings/tokens)

### Build fails (red X on Actions)

1. Click workflow → scroll to failed step.
2. Read error (usually linker or test issue).
3. Fix locally:
   ```powershell
   git add .
   git commit -m "fix: build issue description"
   git push
   ```
4. Workflow re-runs automatically.

### Artifact download link missing

Workflow still running. Wait 5 min, refresh page, check **Artifacts** tab on the right.

## Next: Deploy QA Results

Once QA passes (18 PASS, 0 FAIL):

1. Create a **Release** on GitHub:
   - Go: `https://github.com/YOUR_USERNAME/mpp-rs/releases`
   - Click **Create a new release**
   - Tag: `v0.1.0`
   - Title: `mpp-rs 0.1.0 — Excel Import`
   - Attach the zip + QA report
   - Publish

2. Document results:
   - Commit QA output to repo:
     ```powershell
     git add qa-out/
     git commit -m "docs: QA results for v0.1.0"
     git push
     ```

---

**Ready?** Replace `YOUR_USERNAME` above and start!
