---
name: pax-binaria
description: Picks up the Pax Binaria work (porting apps to every platform natively, and the ports themselves, such as Usage on Windows) on any machine or cloud session. Use it when the user says "Pick up Pax Binaria", "Pax Binaria", "Binaria", or asks to continue the porting work.
---

# Pick up Pax Binaria

1. **Find the repo, or clone it, and update it.**
   - Look in the usual places: `~/src/Labern/pax-binaria`, `~/Developer/pax-binaria`, `D:\src\Labern\pax-binaria`, or the current folder if it's the repo.
   - If it's nowhere, clone `https://github.com/Labern/pax-binaria`.
   - Then `git pull`.
2. **Read `docs/MEMORY.md`** (mission, how the ideas came about, logic, decisions, porting lessons) and **`docs/STATUS.md`** (where every port and the tool stand, what's open, what's next).
3. **Tell the user where things stand,** in a few lines:
   - what's done
   - what's waiting on them (checks, decisions, screenshots)
   - the next step, and whether it needs this machine (the Mac for the originals, the logo and the site; the Windows PC for on-screen Windows checks; anywhere for the tool, its tests and the Linux-buildable parts)
4. **Continue with the next step,** or with whatever the user names.
5. **Before finishing:**
   - Update `docs/STATUS.md`, and add any new lesson or idea to `docs/MEMORY.md`.
   - Commit and push every repo you touched.
   - Nothing should be left only on this machine.
