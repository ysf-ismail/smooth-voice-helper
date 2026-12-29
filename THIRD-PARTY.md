# What here comes from other people

The libraries, with their licences, are in `THIRD-PARTY-LICENSES.txt`. This page is about pictures.

## The orb (`crates/shell/orb/*.png`)

The seven sheets of pictures were drawn beforehand with the neural orb of **Ultron**
(https://github.com/codeWithNitish01/OpenUltron, `neuralOrb.ts` and `orbStates.ts` in `frontend/src/lib`), licence
**Apache-2.0**. Its licence and the part of its NOTICE that is about this are in `THIRD-PARTY-LICENSES.txt` and in
`tools/licences`.

Changes, December 2026: the drawing was run in a browser without a window, each state was saved as 30 small pictures,
turned grey, faded out towards the edge and made into a loop. None of its code runs in this program. Which state is
shown, and how one goes to the next, is our own (`crates/core/src/orb.rs`).

This project is not connected with Ultron or its authors.
