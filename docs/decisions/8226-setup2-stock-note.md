# docs/decisions - 8226

## #8226 - Say that the stock of a multi-setup program is drawn uncut

**Decided.** The first of the two options in the issue: the picture stays
the raw stock block until #637 carries the stock on the field engine, and
CamCraft says so where the user looks.

- The playback card says "Uncut stock shown (display only)" after the
  operation and its feed. The readout line under it is full at 1366 pixels:
  words there pushed the Fixture verdict out of sight. A narrow card can cut
  the words; the line over the view stays whole.
- The line over the view, beside "The stock is hidden, ...", says it in full
  and names the stock that the operations use: "the operations of Setup2 use
  what Setup1 leaves behind". It also stands when the view has no room for
  the card. A setup on its own stock, or whose carry is refused, is not
  named.
- The stock group of the setup page says that only that page draws the
  incoming stock (#406), that the view and the simulation show the uncut
  Stock node elsewhere, and that the operations start from what the setup
  before leaves.
- Nothing is said while no uncut block is drawn: a hidden stock, the Deviate
  sheet, or a traced stock in its place.

**Why.** The status line already said "simulation shows the uncut stock",
but it is easy to miss, and its reason did not say that the operations use
the carried stock. No toolpath, stock or verdict changes.

**Dropped.** To draw the carried stock as a mesh for quarter turns (the
second option): it is a new picture on the simulation's safety ground, and
#637 is the feature for it. A new `State` field for the note: the refusal
that the state keeps already holds the text.

**Cost to change later.** Small. When #637 lands, the refusal in
`stock_view::display_inputs_of` goes away. The playback notes go with it; the
sentence on the setup page is its own line and must be removed by hand.
