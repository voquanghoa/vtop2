# Process List selection follows the Process Group, not the row index

In vtop the selection stayed on a row number. The list is re-sorted every 2 s, so the highlighted row could silently become a different program just before `dd` killed it. vtop2 keeps the selection on the same Process Group across refreshes, as long as that group still exists. This intentionally departs from the original's behaviour to prevent killing the wrong group. It changes nothing visually.
