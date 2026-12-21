# Site copy (drafts)

For the project's page on the company site. Branding comes later, led by the owner. Keep every claim true to what ships: see the notes under each draft.

## The owner's draft

> **Pax Binaria™**
> Native Mac and Windows apps from one codebase. Open source.
>
> **How it works:** Transpiles low-level Swift, C++, and Rust across macOS and Windows — handling the hard bits like rendering, menus, and taskbars so every app feels native. Built to port our own suite (starting with Usage), free for everyone.

Notes:
- **"Open source":** true only once the repo has a licence.
- **"One codebase":** today a port is a second codebase, kept faithful by the original's translated tests. "One codebase" becomes true as more is generated: logic, screens and the shared desktop modules.
- **Languages:** Swift → Rust works today. C++ and Rust readers, and the Swift writer, are next.
- **™:** run a trademark search first.

## Alternatives

**A. Plain promise**
> **Pax Binaria**
> *The bit is the lingua franca of computing.*
> Bring your Mac app to Windows and Linux, or your Windows app to the Mac, as a real native app, not a virtual machine.
>
> Pax Binaria reads your app, translates what can be translated, and supplies the hard platform parts ready-made: menu bar items, popovers, taskbars, sign-ins. Then it proves the port matches the original with the original's own tests. Built to port our own apps, starting with Usage. Free for everyone.

**B. Short**
> **Pax Binaria.** One app, every desktop, all native.
> It translates Swift, Rust and C++, supplies menus, popovers and taskbars ready-made, and proves each port against the original's own tests.

**C. The why first**
> Great apps shouldn't depend on which computer you own.
> **Pax Binaria** ports apps between Mac, Windows and Linux in any direction, natively, with no virtual machine and no lookalike. We built it to bring our own apps to every desktop. Now it's yours too.

## The tutorial (owner's idea, for later)

The site carries a tutorial where the visitor builds the app on the site itself. Its test is the app building itself on the other platform.

- **First worked example:** Pax Binaria building itself. Its TypeScript prototype was ported to Rust, and the port was proven by writing the same output byte for byte on Usage, Combray and Focus (`tools/parity/parity.sh`).
- **Keep it true:** every step the visitor runs should be one that `binaria` really does today.
