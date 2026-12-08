# Once chosen, the Process List selection follows its Process Group

In vtop the selection stayed on a row number. The list is re-sorted continually, so the highlighted row could silently become a different program just before `dd` killed it.

In vtop2, the selection follows its Process Group across refreshes, for as long as the group exists, once the user has chosen it: by moving the selection, by clicking, by finding a process with a letter, or by pressing the first `⌫` of `⌫⌫`. Before that, and again after a Sort Order change resets the selection to the top, the selection stays on its row as in vtop. Otherwise, at startup the selection would drift away with whichever group happened to be first while CPU figures settle.

Scrolling keeps blessed's behaviour: on each refresh the view snaps so that the selected row is visible (src/list.rs).
